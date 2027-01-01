// Windows sends the click to our hidden owner window. Use the cursor coordinates
// directly, including when Explorer cannot report the location of a collapsed icon.
use crate::{open, settings};
use std::cell::RefCell;
use tauri::{App, AppHandle};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NOTIFYICONDATAW, NOTIFY_ICON_MESSAGE,
            },
            WindowsAndMessaging::*,
        },
    },
};
const CLICK: u32 = WM_APP + 71;
const RETRY: usize = 1;
#[derive(Clone)]
struct Tray {
    app: AppHandle,
    hwnd: HWND,
    icon: HICON,
    restart: u32,
}
thread_local! {
    static CURRENT:RefCell<Option<Tray>>=const {RefCell::new(None)};
}
fn current() -> Option<Tray> {
    CURRENT.with_borrow(Clone::clone)
}
impl Tray {
    fn notify(&self, action: NOTIFY_ICON_MESSAGE) -> bool {
        let (_, paused) = settings::menu_keys(&self.app);
        let tip = if paused {
            concat!(
                "pico ",
                env!("CARGO_PKG_VERSION"),
                " · 已暂停快捷键，右键恢复"
            )
        } else {
            concat!(
                "pico ",
                env!("CARGO_PKG_VERSION"),
                " · 左键输入翻译，右键打开菜单"
            )
        };
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: CLICK,
            hIcon: self.icon,
            ..Default::default()
        };
        for (at, v) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *at = v
        }
        // SAFETY: the owner and its shared resource icon live on this UI thread.
        unsafe { Shell_NotifyIconW(action, &data).as_bool() }
    }
    fn show(&self) {
        // Explorer may still be starting. Stop the timer as soon as the icon exists.
        unsafe {
            if self.notify(NIM_ADD) || self.notify(NIM_MODIFY) {
                let _ = KillTimer(Some(self.hwnd), RETRY);
            } else {
                SetTimer(Some(self.hwnd), RETRY, 3000, None);
            }
        }
    }
    fn menu(&self) -> windows::core::Result<i32> {
        struct Menu(HMENU);
        impl Drop for Menu {
            fn drop(&mut self) {
                unsafe {
                    let _ = DestroyMenu(self.0);
                }
            }
        }
        let (keys, paused) = settings::menu_keys(&self.app);
        let labels = [
            (1, "输入翻译"),
            (4, "翻译剪贴板"),
            (2, "文字提取"),
            (3, "截图翻译"),
            (0, ""),
            (5, "历史记录"),
            (6, "生词本"),
            (0, ""),
            (8, "服务设置"),
            (9, "网络检测"),
            (7, concat!("偏好设置 · pico ", env!("CARGO_PKG_VERSION"))),
            (
                10,
                if paused {
                    "恢复快捷键"
                } else {
                    "暂停快捷键"
                },
            ),
            (0, ""),
            (11, "退出 pico"),
        ];
        // SAFETY: TrackPopupMenu runs synchronously. The HMENU is destroyed on
        // all return paths. No RefCell borrow is held while the modal loop runs.
        unsafe {
            let menu = Menu(CreatePopupMenu()?);
            for (id, label) in labels {
                if id == 0 {
                    AppendMenuW(menu.0, MF_SEPARATOR, 0, None)?;
                    continue;
                }
                let mut title = label.to_owned();
                let binding = match id {
                    1..=7 => keys.get(id),
                    10 => keys.get(settings::PAUSE),
                    _ => None,
                };
                if let Some(key) = binding.filter(|k| !k.is_empty()) {
                    title.push('\t');
                    title.push_str(&key.replace("Super+", "Win+"));
                }
                AppendMenuW(menu.0, MF_STRING, id, &HSTRING::from(title))?;
            }
            let mut point = POINT::default();
            GetCursorPos(&mut point)?;
            let _ = SetForegroundWindow(self.hwnd);
            let command = TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                point.x,
                point.y,
                None,
                self.hwnd,
                None,
            );
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            Ok(command.0)
        }
    }
    fn choose(&self, id: i32) {
        match id {
            1..=7 => open(&self.app, id as usize),
            8 => settings::page(&self.app, "服务设置"),
            9 => settings::page(&self.app, "网络检测"),
            10 => settings::request_pause(&self.app),
            11 => self.app.exit(0),
            _ => {}
        }
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(tray) = current() {
        match msg {
            CLICK => {
                match l.0 as u32 {
                    WM_LBUTTONUP => open(&tray.app, 1),
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        if let Ok(id) = tray.menu() {
                            tray.choose(id)
                        }
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_TIMER if w.0 == RETRY => tray.show(),
            WM_DESTROY => {
                tray.notify(NIM_DELETE);
                CURRENT.with_borrow_mut(|s| *s = None);
            }
            id if id == tray.restart && id != 0 => tray.show(),
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}
pub fn setup(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    // SAFETY: registered once, within Tauri's UI message loop. Resource 32512 is
    // the shared icon generated by tauri-build. Never show the owner as a window.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = w!("pico.Reader.Tray");
        let wc = WNDCLASSW {
            hInstance: instance,
            lpszClassName: class,
            lpfnWndProc: Some(window_proc),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(windows::core::Error::from_win32().into());
        }
        let icon = LoadIconW(Some(instance), PCWSTR(32512usize as _))?;
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("pico"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        let tray = Tray {
            hwnd,
            icon,
            app: app.handle().clone(),
            restart: RegisterWindowMessageW(w!("TaskbarCreated")),
        };
        CURRENT.with_borrow_mut(|s| *s = Some(tray.clone()));
        tray.show();
    }
    Ok(())
}
pub fn update_pause(app: &AppHandle, _paused: bool) {
    let _ = app.run_on_main_thread(|| {
        if let Some(t) = current() {
            t.notify(NIM_MODIFY);
        }
    });
}
pub fn shutdown() {
    if let Some(tray) = current() {
        unsafe {
            let _ = DestroyWindow(tray.hwnd);
        }
    }
}
