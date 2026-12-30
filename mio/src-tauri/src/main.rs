#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod selection;
mod translate;

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Mutex,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Default)]
struct Inbox {
    generation: AtomicU32,
    pending: Mutex<Option<String>>,
}

#[tauri::command]
fn take_selection(state: tauri::State<'_, Inbox>) -> Option<String> {
    state.pending.lock().ok()?.take()
}

fn position(window: &WebviewWindow) -> tauri::Result<()> {
    let p = window.cursor_position()?;
    if let Some(monitor) = window.monitor_from_point(p.x, p.y)? {
        let area = monitor.work_area();
        let size = window.outer_size()?;
        let axis = |at: f64, start: i32, length: u32, extent: u32| {
            let end = start + length.saturating_sub(extent) as i32;
            let at = at as i32;
            if at + 16 <= end {
                (at + 16).max(start)
            } else {
                (at - extent as i32 - 12).clamp(start, end)
            }
        };
        window.set_position(PhysicalPosition::new(
            axis(p.x, area.position.x, area.size.width, size.width),
            axis(p.y, area.position.y, area.size.height, size.height),
        ))?;
    }
    Ok(())
}

fn open(app: &AppHandle, input: bool) {
    let app = app.clone();
    let generation = app
        .state::<Inbox>()
        .generation
        .fetch_add(1, Ordering::SeqCst)
        + 1;
    tauri::async_runtime::spawn(async move {
        let text = if input {
            String::new()
        } else {
            let job = tauri::async_runtime::spawn_blocking(selection::selected_text);
            tokio::time::timeout(std::time::Duration::from_millis(800), job)
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default()
        };
        let state = app.state::<Inbox>();
        if state.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        if let Ok(mut slot) = state.pending.lock() {
            *slot = Some(text);
        }
        // A cold window consumes the inbox when mounted. On a warm window
        // notify only after writing it, so a selection is never translated twice.
        if let Some(window) = app.get_webview_window("reader") {
            if !window.is_visible().unwrap_or(false) {
                let _ = position(&window);
            }
            let _ = window.emit("selection-ready", ());
        } else {
            match WebviewWindowBuilder::new(&app, "reader", WebviewUrl::default())
                .title("Mio")
                .inner_size(430., 386.)
                .min_inner_size(340., 250.)
                .decorations(false)
                .skip_taskbar(true)
                .visible(false)
                .focused(false)
                .build()
            {
                Ok(window) => {
                    let _ = position(&window);
                }
                Err(e) => eprintln!("Cannot create Mio window: {e}"),
            }
        }
    });
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(Inbox::default())
        .manage(translate::Services {
            client: reqwest::Client::builder()
                .user_agent("Mio/0.1")
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("HTTP client"),
            bing: tokio::sync::watch::channel(0).0,
            ollama: tokio::sync::watch::channel(0).0,
        })
        .invoke_handler(tauri::generate_handler![
            take_selection,
            translate::begin_query,
            translate::translate
        ])
        .setup(|app| {
            let mut items = Vec::new();
            for (shortcut, label, input) in
                [("Alt+Q", "划词翻译", false), ("Alt+W", "输入翻译", true)]
            {
                let registered = app
                    .global_shortcut()
                    .on_shortcut(shortcut, move |app, _, event| {
                        if event.state == ShortcutState::Pressed {
                            open(app, input);
                        }
                    })
                    .is_ok();
                let status = if registered { "" } else { "（注册失败）" };
                items.push(MenuItem::new(
                    app,
                    format!("{label}    {shortcut}{status}"),
                    false,
                    None::<&str>,
                )?);
            }
            let quit = MenuItem::with_id(app, "quit", "退出 Mio", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&items[0], &items[1], &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Mio · Alt+Q 划词 · Alt+W 输入")
                .menu(&menu)
                .on_menu_event(|app, event| {
                    if event.id.as_ref() == "quit" {
                        app.exit(0);
                    }
                })
                .build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Mio startup");
    app.run(|_, event| {
        if let tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
