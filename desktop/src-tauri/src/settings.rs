use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[tauri::command]
pub async fn open_settings(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.unminimize();
        win.show().map_err(|_| "无法显示设置")?;
        return win.set_focus().map_err(|_| "无法聚焦设置".into());
    }
    WebviewWindowBuilder::new(&app, "settings", WebviewUrl::default())
        .title("Pot · 偏好设置")
        .inner_size(900., 650.)
        .min_inner_size(740., 500.)
        .center()
        .decorations(false)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Default)]
pub struct Hotkeys(Mutex<[String; 4]>);

fn register(app: &AppHandle, key: &str, index: usize) -> bool {
    app.global_shortcut()
        .on_shortcut(key, move |app, _, event| {
            if event.state == ShortcutState::Pressed {
                super::open(app, index);
            }
        })
        .is_ok()
}

pub fn setup(app: &AppHandle) {
    let saved = app
        .path()
        .app_config_dir()
        .ok()
        .and_then(|p| std::fs::read(p.join("hotkeys.json")).ok())
        .and_then(|data| serde_json::from_slice::<[String; 4]>(&data).ok())
        .unwrap_or_else(|| {
            [
                "Alt+Q".into(),
                "Alt+W".into(),
                "Alt+E".into(),
                "Alt+R".into(),
            ]
        });
    let mut active: [String; 4] = Default::default();
    for (i, key) in saved.into_iter().enumerate() {
        if register(app, &key, i) {
            active[i] = key
        }
    }
    app.manage(Hotkeys(Mutex::new(active)));
}

#[tauri::command]
pub fn hotkeys(state: tauri::State<'_, Hotkeys>) -> [String; 4] {
    state.0.lock().unwrap().clone()
}

#[tauri::command]
pub async fn set_hotkey(
    app: AppHandle,
    index: usize,
    key: String,
    state: tauri::State<'_, Hotkeys>,
) -> Result<(), String> {
    if index > 3 || !key.contains('+') || key.len() > 60 {
        return Err("无效的组合键".into());
    }
    let previous = hotkeys(state.clone());
    if previous[index] == key {
        return Ok(());
    }
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "无法获取配置目录")?;
    std::fs::create_dir_all(&dir).map_err(|_| "无法创建配置目录")?;
    if !register(&app, &key, index) {
        return Err("快捷键冲突或不受支持，原设置已保留".into());
    }
    let mut next = previous.clone();
    next[index] = key.clone();
    if std::fs::write(dir.join("hotkeys.json"), serde_json::to_vec(&next).unwrap()).is_err() {
        let _ = app.global_shortcut().unregister(key.as_str());
        return Err("保存失败".into());
    }
    if !previous[index].is_empty() {
        let _ = app.global_shortcut().unregister(previous[index].as_str());
    }
    *state.0.lock().unwrap() = next;
    Ok(())
}
