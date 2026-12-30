use tauri::{AppHandle, Manager, WebviewWindow};

#[cfg(windows)]
pub fn show(app: AppHandle, translate: bool) -> tauri::Result<()> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    if app.get_webview_window("capture").is_some() {
        return Ok(());
    }
    let cursor = app.cursor_position()?;
    let Some(screen) = app.monitor_from_point(cursor.x, cursor.y)? else {
        return Ok(());
    };
    let mode = if translate { "translate" } else { "text" };
    let overlay = WebviewWindowBuilder::new(
        &app,
        "capture",
        WebviewUrl::App(format!("index.html?mode={mode}").into()),
    )
    .data_directory(crate::data_dir().join("WebView"))
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .decorations(false)
    .visible(false)
    .resizable(false)
    .shadow(false)
    .build()?;
    overlay.set_position(*screen.position())?;
    overlay.set_size(*screen.size())?;
    overlay.show()?;
    overlay.set_focus()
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
    for pixel in buffer.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Ok(buffer)
}

#[cfg(windows)]
fn recognize(x: i32, y: i32, w: i32, h: i32) -> Result<String, String> {
    use windows::{
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
        Storage::Streams::DataWriter,
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    };
    struct Runtime;
    impl Drop for Runtime {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    let data = pixels(x, y, w, h)?;
    fn run(data: &[u8], w: i32, h: i32) -> windows::core::Result<String> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        let _runtime = Runtime;
        let writer = DataWriter::new()?;
        writer.WriteBytes(data)?;
        let image = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            w,
            h,
        )?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        Ok(engine
            .RecognizeAsync(&image)?
            .get()?
            .Text()?
            .to_string_lossy())
    }
    let text = run(&data, w, h).map_err(|_| "识别失败，请检查 Windows OCR 语言包或缩小选区")?;
    if text.trim().is_empty() {
        Err("没有识别到文字，请重新框选".into())
    } else {
        Ok(text)
    }
}

#[tauri::command]
pub async fn capture(window: WebviewWindow, rect: [u32; 4]) -> Result<(), String> {
    if window.label() != "capture" {
        return Err("无效的截图窗口".into());
    }
    #[cfg(windows)]
    {
        let app = window.app_handle().clone();
        let translate = window.url().map_err(|_| "无法获取模式")?.query() == Some("mode=translate");
        let origin = window.inner_position().map_err(|_| "无法获取屏幕位置")?;
        let size = window.inner_size().map_err(|_| "无法获取屏幕大小")?;
        let [x, y, w, h] = rect;
        if w < 3
            || h < 3
            || w > 10000
            || h > 10000
            || w * h > 20000000
            || x.saturating_add(w) > size.width
            || y.saturating_add(h) > size.height
        {
            return Err("请重新选择较小的有效区域".into());
        }
        let generation = super::next(&app);
        window.hide().map_err(|_| "无法隐藏截图窗口")?;
        tokio::time::sleep(std::time::Duration::from_millis(90)).await;
        let result = tauri::async_runtime::spawn_blocking(move || {
            recognize(origin.x + x as i32, origin.y + y as i32, w as i32, h as i32)
        })
        .await
        .map_err(|_| "截图进程异常".to_owned())
        .and_then(|t| t);
        let _ = window.destroy();
        let payload = match result {
            Ok(text) => serde_json::json!({"text":text,"translate":translate}),
            Err(error) => serde_json::json!({"text":"","error":error}),
        };
        super::deliver(app, generation, payload);
    }
    Ok(())
}
