#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod account;
mod capture;
mod media;
mod plugins;
mod selection;
mod settings;
mod system;
mod translate;
#[cfg(not(windows))]
mod tray;
#[cfg(windows)]
#[path = "tray_windows.rs"]
mod tray;

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Mutex,
};
use tauri::{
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
    let inbox = app.state::<Inbox>();
    // A new hotkey also invalidates selections waiting for a cold WebView.
    let mut pending = inbox.pending.lock().unwrap();
    *pending = None;
    inbox
        .generation
        .fetch_add(1, Ordering::SeqCst)
        .wrapping_add(1)
}
fn open(app: &AppHandle, index: usize) {
    let app = app.clone();
    if index >= 5 {
        settings::page(
            &app,
            match index {
                5 => "历史记录",
                6 => "生词本",
                _ => "常规设置",
            },
        );
        return;
    }
    if index == 4 {
        let generation = next(&app);
        tauri::async_runtime::spawn(async move {
            let data = tauri::async_runtime::spawn_blocking(selection::clipboard)
                .await
                .unwrap_or_else(|_| Err("剪贴板读取失败".into()));
            let payload = match data {
                Ok(text) => serde_json::json!({"text":text,"translate":true}),
                Err(error) => serde_json::json!({"text":"","translate":false,"error":error}),
            };
            deliver(app, generation, payload);
        });
        return;
    }
    if index >= 2 {
        #[cfg(windows)]
        tauri::async_runtime::spawn(async move {
            if capture::show(app.clone(), index == 3).await.is_err() {
                let generation = next(&app);
                deliver(
                    app,
                    generation,
                    serde_json::json!({"text":"","captured":true,"translate":index == 3,"error":"无法启动截图窗口，请重试"}),
                );
            }
        });
        return;
    }
    let input = index == 1;
    let generation = next(&app);
    tauri::async_runtime::spawn(async move {
        let text = if input {
            String::new()
        } else {
            // Serialize calls so two quick hotkeys cannot overwrite each other's
            // clipboard snapshot. Skip superseded requests before doing any work.
            static READING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
            let _guard = READING.lock().await;
            if app.state::<Inbox>().generation.load(Ordering::SeqCst) != generation {
                return;
            }
            tauri::async_runtime::spawn_blocking(selection::selected_text)
                .await
                .unwrap_or_default()
        };
        let payload = if !input && text.is_empty() {
            serde_json::json!({"text":"","translate":false,"error":"未读到选区，可粘贴文字或框选翻译","offerCapture":true})
        } else {
            serde_json::json!({"text":text,"translate":!input})
        };
        deliver(app, generation, payload);
    });
}

fn deliver(app: AppHandle, generation: u32, text: serde_json::Value) {
    let state = app.state::<Inbox>();
    {
        let mut slot = state.pending.lock().unwrap();
        if state.generation.load(Ordering::SeqCst) != generation {
            return;
        }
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
            .title("pico")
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
            Err(e) => eprintln!("Cannot create pico window: {e}"),
        }
    }
}

fn data_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .expect("pico location")
        .with_file_name("picoData")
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
        let id = pico_services::new_id();
        std::fs::write(file, &id).expect("请将 pico 解压至可写目录");
        id
    })
}
fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|a| a == "--autostart") {
                return;
            }
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                // Don't cover an active crop or discard the current translation.
                for label in ["capture", "settings", "reader"] {
                    if let Some(win) = app.get_webview_window(label) {
                        if win.is_visible().unwrap_or(false) {
                            let _ = win.unminimize();
                            if win.set_focus().is_ok() {
                                return;
                            }
                        }
                    }
                }
                let _ = settings::open_settings(app).await;
            });
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(Inbox::default())
        .manage(translate::Services::new())
        .invoke_handler(tauri::generate_handler![
            take_selection,
            system::startup,
            system::check_update,
            system::open_releases,
            capture::capture_ready,
            capture::capture,
            capture::recapture,
            media::media_options,
            media::synthesize,
            plugins::inspect_extension,
            plugins::save_extension,
            plugins::collect_word,
            settings::open_settings,
            settings::open_ocr_settings,
            settings::open_diagnostics,
            settings::take_page,
            settings::shortcut_status,
            settings::hotkeys,
            settings::set_hotkey,
            settings::export_data,
            settings::restore_hotkeys,
            account::account,
            translate::test_service,
            translate::validate_network,
            translate::begin_query,
            translate::translate
        ])
        .setup(|app| {
            std::fs::create_dir_all(data_dir())?;
            profile_id();
            settings::setup(app.handle());
            let flag = data_dir().join("setup-0.3");
            if !flag.exists() && !std::env::args_os().any(|a| a == "--autostart") {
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
            tray::setup(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("pico startup");
    app.run(|_, event| {
        #[cfg(windows)]
        if matches!(event, tauri::RunEvent::Exit) {
            tray::shutdown();
        }
        if let tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
