use tauri::{AppHandle, Manager, WebviewWindow};

#[cfg(windows)]
fn disable_transitions(overlay: &WebviewWindow) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};

    let Ok(hwnd) = overlay.hwnd() else { return };
    let disabled = windows::core::BOOL(1);
    // SAFETY: DWM copies the BOOL during this call. This affects only our hidden
    // overlay. Unsupported compositors must not prevent the user from capturing.
    unsafe {
        let _ = DwmSetWindowAttribute(
            windows::Win32::Foundation::HWND(hwnd.0),
            DWMWA_TRANSITIONS_FORCEDISABLED,
            std::ptr::from_ref(&disabled).cast(),
            std::mem::size_of_val(&disabled) as u32,
        );
    }
}

// Serialize only the cold launch. The window itself is destroyed after OCR.
#[cfg(windows)]
static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
#[cfg(windows)]
static READY: std::sync::Mutex<Option<(u32, tokio::sync::oneshot::Sender<()>)>> =
    std::sync::Mutex::new(None);

#[tauri::command]
pub fn capture_ready(window: WebviewWindow, ticket: u32) {
    #[cfg(windows)]
    if window.label() == "capture" {
        signal_ready(ticket);
    }
    #[cfg(not(windows))]
    let _ = (window, ticket);
}

#[cfg(windows)]
fn signal_ready(ticket: u32) {
    let mut slot = READY.lock().unwrap();
    if let Some((_, send)) = slot.take_if(|(id, _)| *id == ticket) {
        let _ = send.send(());
    }
}

#[cfg(all(test, windows))]
#[test]
fn only_the_current_overlay_can_signal_ready_once() {
    use tokio::sync::oneshot::{channel, error::TryRecvError};
    let (send, mut ready) = channel();
    *READY.lock().unwrap() = Some((42, send));
    signal_ready(41);
    assert_eq!(ready.try_recv(), Err(TryRecvError::Empty));
    signal_ready(42);
    assert_eq!(ready.try_recv(), Ok(()));
    signal_ready(42);
    assert!(READY.lock().unwrap().is_none());
}

#[cfg(windows)]
fn focus_overlay(overlay: &WebviewWindow) -> tauri::Result<()> {
    overlay.set_focus()?;
    // A cold WebView2 can miss its first visibility/position notification.
    // Dispatch on its owning UI thread, without waiting for mouse input.
    let _ = overlay.with_webview(|view| unsafe {
        let controller = view.controller();
        let _ = controller.SetIsVisible(true);
        let _ = controller.NotifyParentWindowPositionChanged();
    });
    Ok(())
}

#[cfg(windows)]
pub async fn show(app: AppHandle, translate: bool) -> tauri::Result<()> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let Ok(_launch) = STARTING.try_lock() else {
        return Ok(());
    };
    if let Some(window) = app.get_webview_window("capture") {
        if window.is_visible()? {
            focus_overlay(&window)?;
        }
        return Ok(());
    }
    let cursor = app.cursor_position()?;
    let screen = app
        .monitor_from_point(cursor.x, cursor.y)?
        .or(app.primary_monitor()?)
        .ok_or(tauri::Error::WindowNotFound)?;
    let mode = if translate { "translate" } else { "text" };
    // One physical rectangle covers the entire virtual desktop, including monitors
    // with negative origins. Limit very large desktops to the active monitor.
    let (sx, sy) = (screen.position().x, screen.position().y);
    let (sw, sh) = (screen.size().width as i32, screen.size().height as i32);
    let active = (sx, sy, sx + sw, sy + sh);
    let (mut left, mut top, mut right, mut bottom) = active;
    let displays = app.available_monitors()?;
    for display in &displays {
        let pos = display.position();
        left = left.min(pos.x);
        top = top.min(pos.y);
        right = right.max(pos.x + display.size().width as i32);
        bottom = bottom.max(pos.y + display.size().height as i32);
    }
    if right - left > 16000 || bottom - top > 16000 {
        (left, top, right, bottom) = active;
    }
    // The first display owns the initial hint. Use physical offsets from the virtual
    // desktop origin so the single WebView can apply its own scale consistently.
    let mut url = format!(
        "capture.html?mode={mode}&display={},{},{sw},{sh}",
        sx - left,
        sy - top
    );
    for display in displays {
        let pos = display.position();
        let size = display.size();
        if (pos.x, pos.y) != (sx, sy)
            && pos.x >= left
            && pos.y >= top
            && pos.x + size.width as i32 <= right
            && pos.y + size.height as i32 <= bottom
        {
            url.push_str(&format!(
                "&display={},{},{},{}",
                pos.x - left,
                pos.y - top,
                size.width,
                size.height
            ));
        }
    }
    let ticket = super::next(&app);
    url.push_str(&format!("&ticket={ticket}"));
    let (send, ready) = tokio::sync::oneshot::channel();
    *READY.lock().unwrap() = Some((ticket, send));
    let result = async {
        let overlay = WebviewWindowBuilder::new(&app, "capture", WebviewUrl::App(url.into()))
            .data_directory(crate::data_dir().join("WebView"))
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .decorations(false)
            .visible(false)
            .resizable(false)
            .shadow(false)
            .build()?;
        disable_transitions(&overlay);
        let result = async {
            overlay.set_position(tauri::PhysicalPosition::new(left, top))?;
            overlay.set_size(tauri::PhysicalSize::new(
                (right - left) as u32,
                (bottom - top) as u32,
            ))?;
            // Don't put a transparent input interceptor in front of the user's app.
            // JS signals after layout, without rAF (throttled in hidden WebViews).
            let mounted = tokio::time::timeout(std::time::Duration::from_secs(5), ready).await;
            if app
                .state::<super::Inbox>()
                .generation
                .load(std::sync::atomic::Ordering::SeqCst)
                != ticket
            {
                let _ = overlay.destroy();
                return Ok(());
            }
            if !matches!(mounted, Ok(Ok(()))) {
                return Err(tauri::Error::WindowNotFound);
            }
            overlay.show()?;
            focus_overlay(&overlay)
        }
        .await;
        if result.is_err() {
            let _ = overlay.destroy();
        }
        result
    }
    .await;
    READY.lock().unwrap().take();
    result
}

#[tauri::command]
pub async fn recapture(window: WebviewWindow, translate: bool) -> Result<(), String> {
    if window.label() != "reader" {
        return Err("无效的文字提取窗口".into());
    }
    #[cfg(windows)]
    return show(window.app_handle().clone(), translate)
        .await
        .map_err(|_| "无法启动框选，请重试".into());
    #[cfg(not(windows))]
    Err("当前系统暂不支持框选".into())
}

#[cfg(windows)]
fn pixels(x: i32, y: i32, w: i32, h: i32) -> Result<Vec<u8>, String> {
    use windows::Win32::Graphics::Gdi::*;
    let mut buffer = vec![0u8; w as usize * h as usize * 4];
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    // SAFETY: capture() bounds the rectangle. Always restore the old selection
    // before reading the 32-bit DIB and releasing both DCs and the bitmap.
    let ok = unsafe {
        let source = GetDC(None);
        if source.is_invalid() {
            return Err("无法读取屏幕".into());
        }
        let dc = CreateCompatibleDC(Some(source));
        let bitmap = CreateCompatibleBitmap(source, w, h);
        let ok = if dc.is_invalid() || bitmap.is_invalid() {
            false
        } else {
            let old = SelectObject(dc, bitmap.into());
            let copied = BitBlt(dc, 0, 0, w, h, Some(source), x, y, SRCCOPY).is_ok();
            SelectObject(dc, old);
            copied
                && GetDIBits(
                    dc,
                    bitmap,
                    0,
                    h as u32,
                    Some(buffer.as_mut_ptr().cast()),
                    &mut info,
                    DIB_RGB_COLORS,
                ) == h
        };
        if !bitmap.is_invalid() {
            let _ = DeleteObject(bitmap.into());
        }
        if !dc.is_invalid() {
            let _ = DeleteDC(dc);
        }
        ReleaseDC(None, source);
        ok
    };
    if !ok {
        return Err("截图失败".into());
    }
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Ok(buffer)
}

#[cfg(windows)]
fn recognize(data: Vec<u8>, w: i32, h: i32, language: &str) -> Result<String, String> {
    use windows::{
        Globalization::Language,
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
        Storage::Streams::DataWriter,
    };
    crate::media::winrt(|| {
        let limit = OcrEngine::MaxImageDimension()?;
        if w as u32 > limit || h as u32 > limit {
            return Ok(Err(format!(
                "Windows OCR 单边上限为 {limit} 像素，请缩小选区"
            )));
        }
        let engine = if language.is_empty() || language == "auto" {
            OcrEngine::TryCreateFromUserProfileLanguages()
        } else {
            let selected = Language::CreateLanguage(&language.into())?;
            OcrEngine::TryCreateFromLanguage(&selected)
        };
        let Ok(engine) = engine else {
            return Ok(Err(
                "Windows 缺少相应 OCR 语言包。请在系统语言设置安装，或切换识别语言".into(),
            ));
        };
        let writer = DataWriter::new()?;
        writer.WriteBytes(&data)?;
        drop(data);
        let image = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            w,
            h,
        )?;
        let result = engine.RecognizeAsync(&image)?.get()?;
        let mut lines = Vec::new();
        for line in result.Lines()? {
            lines.push(line.Text()?.to_string_lossy());
        }
        let text = lines.join("\n");
        if text.trim().is_empty() {
            return Ok(Err("没有识别到文字，请重试或更换识别语言".into()));
        }
        Ok(Ok(text))
    })
    .map_err(|_| "Windows 文字提取失败，请检查 OCR 语言包或缩小选区")?
}

#[cfg(windows)]
fn encode_image(mut data: Vec<u8>, w: i32, h: i32) -> Result<String, String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    for px in data.as_chunks_mut::<4>().0 {
        px.swap(0, 2)
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    encoder
        .write_header()
        .map_err(|_| "无法生成图片")?
        .write_image_data(&data)
        .map_err(|_| "转换图片失败")?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("在线提取图片超过 8 MB，请缩小选区".into());
    }
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

// Fractional DPI can round the CSS viewport up by one physical pixel.
// Clip only that rounding error. Reject stale rectangles after a display change.
#[cfg(windows)]
fn bounded_region([x, y, w, h]: [u32; 4], width: u32, height: u32) -> Option<[u32; 4]> {
    let remaining_w = width.checked_sub(x)?;
    let remaining_h = height.checked_sub(y)?;
    if w.saturating_sub(remaining_w) > 1 || h.saturating_sub(remaining_h) > 1 {
        return None;
    }
    let w = w.min(remaining_w);
    let h = h.min(remaining_h);
    (w >= 3 && h >= 3 && w <= 10000 && h <= 10000 && w * h <= 20_000_000).then_some([x, y, w, h])
}

#[cfg(all(test, windows))]
#[test]
fn bounds_physical_pixels_when_the_webview_rounds_up() {
    assert_eq!(
        bounded_region([100, 70, 701, 531], 800, 600),
        Some([100, 70, 700, 530])
    );
    assert_eq!(bounded_region([100, 70, 702, 531], 800, 600), None);
    assert_eq!(bounded_region([798, 0, 3, 20], 800, 600), None);
    assert_eq!(bounded_region([u32::MAX, 0, 30, 20], 800, 600), None);
    assert_eq!(bounded_region([0, 0, 5000, 4001], 6000, 6000), None);
}

#[tauri::command]
pub async fn capture(
    window: WebviewWindow,
    rect: [u32; 4],
    language: Option<String>,
    vision: Option<serde_json::Value>,
) -> Result<(), String> {
    if window.label() != "capture" {
        return Err("无效的截图窗口".into());
    }
    #[cfg(windows)]
    {
        let app = window.app_handle().clone();
        let translate = window
            .url()
            .map_err(|_| "无法获取模式")?
            .query_pairs()
            .any(|(k, v)| k == "mode" && v == "translate");
        let origin = window.inner_position().map_err(|_| "无法获取屏幕位置")?;
        let size = window.inner_size().map_err(|_| "无法获取屏幕大小")?;
        let [x, y, w, h] =
            bounded_region(rect, size.width, size.height).ok_or("请重新选择较小的有效区域")?;
        let generation = super::next(&app);
        window.hide().map_err(|_| "无法隐藏截图窗口")?;
        let remote = vision.is_some();
        // Wait for the compositor to remove the tint before copying screen pixels.
        let result = tauri::async_runtime::spawn_blocking(move || {
            if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
                std::thread::sleep(std::time::Duration::from_millis(80))
            }
            let data = pixels(origin.x + x as i32, origin.y + y as i32, w as i32, h as i32)?;
            if remote {
                encode_image(data, w as i32, h as i32)
            } else {
                recognize(
                    data,
                    w as i32,
                    h as i32,
                    language.as_deref().unwrap_or("auto"),
                )
            }
        })
        .await
        .map_err(|_| "文字提取任务异常".to_string())
        .and_then(|v| v);
        let _ = window.destroy();
        let result = match (result, vision) {
            (Ok(image), Some(config)) => {
                if app
                    .state::<super::Inbox>()
                    .generation
                    .load(std::sync::atomic::Ordering::SeqCst)
                    != generation
                {
                    return Ok(());
                }
                crate::media::vision(&app.state::<crate::translate::Services>(), &config, image)
                    .await
            }
            (value, _) => value,
        };
        let payload = match result {
            Ok(text) => serde_json::json!({"text":text,"translate":translate,"captured":true}),
            Err(error) => {
                serde_json::json!({"text":"","error":error,"captured":true,"translate":translate})
            }
        };
        super::deliver(app, generation, payload);
    }
    Ok(())
}

#[cfg(all(test, windows))]
#[test]
fn converts_windows_bgra_pixels_to_lossless_rgba_png() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let data = encode_image(vec![0, 0, 255, 255, 255, 0, 0, 255], 2, 1).unwrap();
    let png = STANDARD
        .decode(data.strip_prefix("data:image/png;base64,").unwrap())
        .unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut buf = [0; 8];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (2, 1));
    assert_eq!(buf, [255, 0, 0, 255, 0, 0, 255, 255]);
}
