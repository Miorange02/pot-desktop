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
        .data_directory(crate::data_dir().join("WebView"))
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
    let saved = std::fs::read(crate::data_dir().join("hotkeys.json"))
        .ok()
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
    let dir = crate::data_dir();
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

#[tauri::command]
pub async fn export_data(
    window: tauri::WebviewWindow,
    kind: String,
    content: String,
) -> Result<String, String> {
    use std::{
        fs,
        io::Write,
        time::{SystemTime, UNIX_EPOCH},
    };
    if window.label() != "settings" {
        return Err("请从偏好设置导出".into());
    }
    let (stem, ext) = match kind.as_str() {
        "settings" => ("Pot-Settings", "json"),
        "csv" => ("Pot-Words", "csv"),
        "anki" => ("Pot-Anki", "txt"),
        _ => return Err("不支持的导出格式".into()),
    };
    let dir = crate::data_dir().with_file_name("PotExports");
    fs::create_dir_all(&dir).map_err(|_| "无法创建 PotExports 导出目录")?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = dir.join(format!("{stem}-{stamp}.{ext}"));
    let mut file = fs::File::create_new(&path).map_err(|_| "无法创建导出文件，请检查目录权限")?;
    if file
        .write_all(content.as_bytes())
        .and_then(|_| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = fs::remove_file(path);
        return Err("写入失败，请检查磁盘剩余空间".into());
    }
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn restore_hotkeys(
    window: tauri::WebviewWindow,
    app: AppHandle,
    next: [String; 4],
    state: tauri::State<'_, Hotkeys>,
) -> Result<(), String> {
    if window.label() != "settings"
        || next
            .iter()
            .enumerate()
            .any(|(i, k)| !k.contains('+') || k.len() > 60 || next[..i].contains(k))
    {
        return Err("备份中的快捷键无效或重复".into());
    }
    let mut active = state.0.lock().unwrap();
    let previous = active.clone();
    if next == previous {
        return Ok(());
    }
    let changed: Vec<_> = (0..4).filter(|&i| previous[i] != next[i]).collect();
    // Release changed bindings together so a backup can swap two existing hotkeys.
    let mut released = Vec::new();
    let mut registered = Vec::new();
    let result = (|| {
        for &i in &changed {
            if !previous[i].is_empty() {
                app.global_shortcut()
                    .unregister(previous[i].as_str())
                    .map_err(|_| "无法解除原快捷键")?;
                released.push(i);
            }
        }
        for &i in &changed {
            if !register(&app, &next[i], i) {
                return Err("快捷键冲突，无法导入");
            }
            registered.push(i);
        }
        std::fs::write(
            crate::data_dir().join("hotkeys.json"),
            serde_json::to_vec(&next).unwrap(),
        )
        .map_err(|_| "无法保存快捷键")
    })();
    if let Err(error) = result {
        for i in registered {
            let _ = app.global_shortcut().unregister(next[i].as_str());
        }
        for i in released {
            if !register(&app, &previous[i], i) {
                active[i].clear();
            }
        }
        return Err(error.into());
    }
    *active = next;
    Ok(())
}
