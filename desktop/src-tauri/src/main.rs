#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod account;
mod capture;
mod selection;
mod settings;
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

#[derive(Default)]
struct Inbox {
    generation: AtomicU32,
    pending: Mutex<Option<serde_json::Value>>,
}

#[tauri::command]
fn take_selection(state: tauri::State<'_, Inbox>) -> Option<serde_json::Value> {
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

fn next(app: &AppHandle) -> u32 {
    app.state::<Inbox>()
        .generation
        .fetch_add(1, Ordering::SeqCst)
        + 1
}
fn open(app: &AppHandle, index: usize) {
    let app = app.clone();
    if index >= 2 {
        #[cfg(windows)]
        tauri::async_runtime::spawn(async move {
            let _ = capture::show(app, index == 3);
        });
        return;
    }
    let input = index == 1;
    let generation = next(&app);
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
        deliver(
            app,
            generation,
            serde_json::json!({"text":text,"translate":!input}),
        );
    });
}

fn deliver(app: AppHandle, generation: u32, text: serde_json::Value) {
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
            .data_directory(data_dir().join("WebView"))
            .title("Pot")
            .disable_drag_drop_handler()
            .inner_size(374., 500.)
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
            Err(e) => eprintln!("Cannot create Pot window: {e}"),
        }
    }
}

fn data_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .expect("Pot location")
        .with_file_name("PotData")
}
fn profile_id() -> &'static str {
    static PROFILE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PROFILE.get_or_init(|| {
        let file = data_dir().join("profile.id");
        if let Ok(id) = std::fs::read_to_string(&file) {
            if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return id;
            }
        }
        let id = pot_services::new_id();
        std::fs::write(file, &id).expect("请将 Pot 解压至可写目录");
        id
    })
}
fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tauri::async_runtime::spawn(settings::open_settings(app.clone()));
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(Inbox::default())
        .manage(translate::Services::new())
        .invoke_handler(tauri::generate_handler![
            take_selection,
            capture::capture,
            settings::open_settings,
            settings::hotkeys,
            settings::set_hotkey,
            settings::export_data,
            settings::restore_hotkeys,
            account::account,
            translate::test_service,
            translate::begin_query,
            translate::translate
        ])
        .setup(|app| {
            std::fs::create_dir_all(data_dir())?;
            profile_id();
            settings::setup(app.handle());
            let flag = data_dir().join("setup-0.3");
            if !flag.exists() {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if settings::open_settings(handle).await.is_ok() {
                        if let Some(parent) = flag.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(flag, "");
                    }
                });
            }
            let settings_item = MenuItem::with_id(app, "settings", "偏好设置", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出 Pot", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&settings_item, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Pot · 偏好设置")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "quit" => app.exit(0),
                    "settings" => {
                        tauri::async_runtime::spawn(settings::open_settings(app.clone()));
                    }
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Pot startup");
    app.run(|_, event| {
        if let tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
