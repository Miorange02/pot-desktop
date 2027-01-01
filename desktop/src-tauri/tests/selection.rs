#![cfg(windows)]
// Run only on an isolated Wine desktop. This uses a real edit control,
// hotkey dispatch, keyboard input and the clipboard inside that desktop.
#[path = "../src/selection.rs"]
mod selection;
use selection::{clipboard, selected_text};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}
use windows::{
    core::w,
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::*,
    },
};

#[test]
#[ignore = "requires an isolated Wine desktop with POT_SELECTION_TEST=1"]
fn hotkey_to_selection() {
    assert_eq!(std::env::var("POT_SELECTION_TEST").as_deref(), Ok("1"));
    unsafe {
        let edit = CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            w!("old Hello 世界"),
            WS_VISIBLE | WS_POPUP,
            40,
            40,
            350,
            60,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = SetForegroundWindow(edit);
        let _ = SetFocus(Some(edit));
        RegisterHotKey(None, 1, MOD_ALT | MOD_NOREPEAT, VK_Q.0 as u32).unwrap();
        let select = |a, b| {
            SendMessageW(edit, 0x00b1, Some(WPARAM(a)), Some(LPARAM(b)));
        };
        select(0, 3);
        SendMessageW(edit, WM_COPY, None, None);
        assert_eq!(clipboard().unwrap(), "old");
        for (i, (a, b, want)) in [
            (4, 9, Some("Hello")),
            (4, 9, Some("Hello")),
            (10, 12, Some("世界")),
            (4, 4, None),
            (0, 3, Some("old")),
        ]
        .into_iter()
        .cycle()
        .take(35)
        .enumerate()
        {
            select(a, b);
            let down = KEYBD_EVENT_FLAGS(0);
            let keys = [
                key(VK_MENU, down),
                key(VK_Q, down),
                key(VK_Q, KEYEVENTF_KEYUP),
            ];
            assert_eq!(SendInput(&keys, size_of::<INPUT>() as i32), 3);
            let mut job = None;
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_HOTKEY {
                        assert!(job.is_none());
                        job = Some(std::thread::spawn(selected_text));
                        sleep(Duration::from_millis([0, 25, 60, 5, 120, 350, 500][i / 5]));
                        assert_eq!(
                            SendInput(&[key(VK_MENU, KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32),
                            1
                        );
                    } else {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if job.as_ref().is_some_and(|j| j.is_finished()) {
                    break;
                }
                assert!(Instant::now() < deadline, "hotkey dispatch timed out");
                sleep(Duration::from_millis(2));
            }
            let result = job.unwrap().join().unwrap();

            assert_eq!(result, want.unwrap_or_default());
            assert_eq!(clipboard().unwrap(), "old");
        }
        UnregisterHotKey(None, 1).unwrap();
        DestroyWindow(edit).unwrap();
    }
}
