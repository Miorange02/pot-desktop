// Windows adaptation of pot-app/Selection 1.2.0 (Pylogmon, GPL-3.0-only).
// Pot and Saladict desktop both use this order: UI Automation, then one copy.
// Changes: password and focus guards, bounded reads and wait for clipboard change.
#[cfg(windows)]
pub use native::selected_text;

#[cfg(windows)]
mod native {
    use arboard::Clipboard;
    use enigo::{
        Direction::{Click, Press, Release},
        Enigo, Key, Keyboard, Settings,
    };
    use std::time::{Duration, Instant};
    use windows::Win32::{
        Foundation::HWND,
        System::{
            Com::{CoCreateInstance, CoInitialize, CoUninitialize, CLSCTX_INPROC_SERVER},
            DataExchange::{
                CloseClipboard, CountClipboardFormats, GetClipboardSequenceNumber, OpenClipboard,
            },
        },
        UI::{
            Accessibility::{
                CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId,
            },
            WindowsAndMessaging::{GetClassNameW, GetForegroundWindow},
        },
    };

    pub fn selected_text() -> String {
        let window = unsafe { GetForegroundWindow() };
        if window.is_invalid() {
            return String::new();
        }
        let initialized = unsafe { CoInitialize(None) }.is_ok();
        let selected = get_text_by_automation();
        if initialized {
            unsafe { CoUninitialize() };
        }
        // Some("") means protected or oversized. Never copy in those cases.
        let text = selected
            .or_else(|| get_text_by_clipboard(window))
            .unwrap_or_default();
        if unsafe { GetForegroundWindow() } != window || text.encode_utf16().count() > 16000 {
            return String::new();
        }
        text.trim().to_owned()
    }

    fn get_text_by_automation() -> Option<String> {
        unsafe {
            let auto: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let element = auto.GetFocusedElement().ok()?;
            if element.CurrentIsPassword().is_ok_and(|v| v.as_bool()) {
                return Some(String::new());
            }
            let pattern: IUIAutomationTextPattern =
                element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
            let ranges = pattern.GetSelection().ok()?;
            let mut text = String::new();
            let mut remaining = 16000;
            for i in 0..ranges.Length().ok()? {
                let part = ranges.GetElement(i).ok()?.GetText(remaining + 1).ok()?;
                if part.len() > remaining as usize {
                    return Some(String::new());
                }
                remaining -= part.len() as i32;
                text.push_str(&part.to_string());
            }
            (!text.trim().is_empty()).then_some(text)
        }
    }

    fn get_text_by_clipboard(window: HWND) -> Option<String> {
        let mut class = [0u16; 80];
        let n = unsafe { GetClassNameW(window, &mut class) } as usize;
        if matches!(
            String::from_utf16_lossy(&class[..n]).as_str(),
            "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS"
        ) {
            return None;
        }
        let mut clipboard = Clipboard::new().ok()?;
        let old_text = clipboard.get_text().ok();
        let old_image = if old_text.is_none() {
            clipboard.get_image().ok()
        } else {
            None
        };
        if old_text.is_none() && old_image.is_none() && unsafe { CountClipboardFormats() } > 0 {
            return None;
        }
        let sequence = || unsafe { GetClipboardSequenceNumber() };
        let before = sequence();
        let mut keys = Enigo::new(&Settings::default()).ok()?;
        if unsafe { GetForegroundWindow() } != window {
            return None;
        }
        for key in [Key::Alt, Key::Shift, Key::Control, Key::Meta, Key::C] {
            keys.key(key, Release).ok()?;
        }
        keys.key(Key::Control, Press).ok()?;
        let copied = keys.key(Key::C, Click);
        keys.key(Key::Control, Release).ok()?;
        copied.ok()?;

        let deadline = Instant::now() + Duration::from_millis(650);
        // EmptyClipboard can advance the sequence before SetClipboardData.
        // The writer releases its lock only after publishing the formats.
        let changed = loop {
            if Instant::now() >= deadline || unsafe { GetForegroundWindow() } != window {
                return None;
            }
            if sequence() != before && unsafe { OpenClipboard(None) }.is_ok() {
                let published = sequence();
                unsafe {
                    let _ = CloseClipboard();
                }
                break published;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let text = clipboard.get_text().ok();
        if sequence() != changed {
            return None;
        }
        match (old_text, old_image) {
            (Some(text), _) => {
                let _ = clipboard.set_text(text);
            }
            (_, Some(image)) => {
                let _ = clipboard.set_image(image);
            }
            (None, None) => {
                let _ = clipboard.clear();
            }
        }
        text
    }
}

#[cfg(not(windows))]
pub fn selected_text() -> String {
    String::new()
}

// Separate, explicit clipboard command.
#[cfg(windows)]
pub fn clipboard() -> Result<String, String> {
    use windows::Win32::{
        Foundation::HGLOBAL,
        System::{
            DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
    };
    struct Clipboard;
    impl Drop for Clipboard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }
    unsafe {
        OpenClipboard(None).map_err(|_| "剪贴板正忙，请重试")?;
        let _guard = Clipboard;
        let handle = HGLOBAL(
            GetClipboardData(13)
                .map_err(|_| "剪贴板没有可翻译的文本")?
                .0,
        );
        let count = (GlobalSize(handle) / 2).min(16001);
        let ptr = GlobalLock(handle) as *const u16;
        if ptr.is_null() {
            return Err("无法读取剪贴板".into());
        }
        let words = std::slice::from_raw_parts(ptr, count);
        let end = words.iter().position(|&n| n == 0).unwrap_or(count);
        let text = String::from_utf16_lossy(&words[..end]);
        let _ = GlobalUnlock(handle);
        if end > 16000 {
            return Err("剪贴板超过 16000 个字符".into());
        }
        if text.trim().is_empty() {
            return Err("剪贴板没有可翻译的文本".into());
        }
        Ok(text)
    }
}
#[cfg(not(windows))]
pub fn clipboard() -> Result<String, String> {
    Err("此平台暂不支持剪贴板翻译".into())
}
