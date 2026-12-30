// Read the active control before creating or focusing our own window.
// No clipboard reads, synthetic keystrokes or polling.
#[cfg(windows)]
pub fn selected_text() -> String {
    use windows::Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        },
        UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId,
        },
    };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    fn read() -> windows::core::Result<String> {
        // SAFETY: COM is initialized on this worker. Drop the interfaces before
        // the apartment and don't pass them between threads.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let _apartment = Apartment;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let element = automation.GetFocusedElement()?;
            if element.CurrentIsPassword()?.as_bool() {
                return Ok(String::new());
            }
            let pattern: IUIAutomationTextPattern =
                element.GetCurrentPatternAs(UIA_TextPatternId)?;
            let ranges = pattern.GetSelection()?;
            if ranges.Length()? != 1 {
                return Ok(String::new());
            }
            let value = ranges.GetElement(0)?.GetText(16001)?.to_string();
            if value.encode_utf16().count() > 16000 || value.trim().is_empty() {
                return Ok(String::new());
            }
            Ok(value)
        }
    }
    read().unwrap_or_default()
}

#[cfg(not(windows))]
pub fn selected_text() -> String {
    String::new()
}
