use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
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
        .title("pico · 偏好设置")
        .inner_size(900., 650.)
        .min_inner_size(740., 500.)
        .center()
        .decorations(false)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Default)]
pub struct Navigation(Mutex<Option<String>>);

pub fn page(app: &AppHandle, name: &str) {
    let app = app.clone();
    *app.state::<Navigation>().0.lock().unwrap() = Some(name.to_owned());
    tauri::async_runtime::spawn(async move {
        if open_settings(app.clone()).await.is_ok() {
            let _ = app.emit_to("settings", "settings-page", ());
        }
    });
}
#[tauri::command]
pub fn open_ocr_settings(app: AppHandle) {
    page(&app, "文字提取");
}
#[tauri::command]
pub fn open_diagnostics(app: AppHandle) {
    page(&app, "网络检测");
}
#[tauri::command]
pub fn take_page(state: tauri::State<'_, Navigation>) -> Option<String> {
    state.0.lock().unwrap().take()
}

pub const PAUSE: usize = 8;
const COUNT: usize = PAUSE + 1;
type Keys = [String; COUNT];
#[derive(Default, Clone)]
struct Bindings {
    keys: Keys,
    active: [bool; COUNT],
    paused: bool,
}
#[derive(Default)]
pub struct Hotkeys {
    current: Mutex<Bindings>,
    changing: tokio::sync::Mutex<()>,
}
fn register(app: &AppHandle, key: &str, index: usize) -> bool {
    // A global Ctrl+C would intercept the copy requested by selection translation.
    !key.is_empty()
        && !key.eq_ignore_ascii_case("Ctrl+C")
        && !key.eq_ignore_ascii_case("Control+C")
        && app
            .global_shortcut()
            .on_shortcut(key, move |app, _, event| {
                if event.state != ShortcutState::Pressed {
                    return;
                }
                if index == PAUSE {
                    request_pause(app);
                } else if !app.state::<Hotkeys>().current.lock().unwrap().paused {
                    super::open(app, index)
                }
            })
            .is_ok()
}
fn unregister(app: &AppHandle, key: &str) -> bool {
    app.global_shortcut().unregister(key).is_ok()
}

pub fn setup(app: &AppHandle) {
    app.manage(Navigation::default());
    app.manage(Hotkeys::default());
    let mut keys: Keys = Default::default();
    for (i, key) in ["Alt+Q", "Alt+W", "Alt+E", "Alt+R"].into_iter().enumerate() {
        keys[i] = key.into()
    }
    if let Some(old) = std::fs::read(crate::data_dir().join("hotkeys.json"))
        .ok()
        .and_then(|raw| serde_json::from_slice::<Vec<String>>(&raw).ok())
        .filter(|v| matches!(v.len(), 4 | 8 | COUNT))
    {
        for (i, key) in old.into_iter().enumerate() {
            keys[i] = key
        }
    }
    let active = std::array::from_fn(|i| register(app, &keys[i], i));
    *app.state::<Hotkeys>().current.lock().unwrap() = Bindings {
        keys,
        active,
        paused: false,
    };
}

#[tauri::command]
pub fn hotkeys(state: tauri::State<'_, Hotkeys>) -> Keys {
    state.current.lock().unwrap().keys.clone()
}
#[tauri::command]
pub fn shortcut_status(state: tauri::State<'_, Hotkeys>) -> serde_json::Value {
    let current = state.current.lock().unwrap();
    serde_json::json!({"paused":current.paused,"active":current.active})
}

// Serialize edits without ever holding the snapshot lock across a main-thread call.
fn replace(app: &AppHandle, state: &Hotkeys, next: Keys) -> Result<(), String> {
    if next
        .iter()
        .enumerate()
        .any(|(i, k)| !k.is_empty() && (!k.contains('+') || k.len() > 60 || next[..i].contains(k)))
    {
        return Err("无效或重复的组合键".into());
    }
    let mut old = state.current.lock().unwrap().clone();
    if old.paused {
        return Err("请先从托盘菜单恢复快捷键".into());
    }
    let changed: Vec<_> = (0..COUNT).filter(|&i| old.keys[i] != next[i]).collect();
    let mut released = Vec::new();
    let mut registered = Vec::new();
    let result = (|| {
        for &i in &changed {
            if old.active[i] {
                if !unregister(app, &old.keys[i]) {
                    return Err("无法解除原快捷键");
                }
                released.push(i);
            }
        }
        for &i in &changed {
            if next[i].is_empty() {
                continue;
            }
            if !register(app, &next[i], i) {
                return Err("快捷键冲突或不受支持，请更换组合键");
            }
            registered.push(i)
        }
        let dir = crate::data_dir();
        std::fs::write(dir.join("hotkeys.tmp"), serde_json::to_vec(&next).unwrap())
            .and_then(|_| std::fs::rename(dir.join("hotkeys.tmp"), dir.join("hotkeys.json")))
            .map_err(|_| "无法保存快捷键")
    })();
    if let Err(error) = result {
        for i in registered {
            unregister(app, &next[i]);
        }
        for i in released {
            old.active[i] = register(app, &old.keys[i], i);
        }
        *state.current.lock().unwrap() = old;
        return Err(error.into());
    }
    for i in changed {
        old.active[i] = !next[i].is_empty()
    }
    old.keys = next;
    *state.current.lock().unwrap() = old;
    Ok(())
}

#[tauri::command]
pub async fn set_hotkey(
    app: AppHandle,
    index: usize,
    key: String,
    state: tauri::State<'_, Hotkeys>,
) -> Result<(), String> {
    if index >= COUNT {
        return Err("无效的快捷键位置".into());
    }
    let _lock = state.changing.lock().await;
    let mut next = hotkeys(state.clone());
    // A previously occupied registration may be retried without changing the key.
    if !key.is_empty() && key == next[index] {
        let before = state.current.lock().unwrap().clone();
        if before.paused {
            return Err("请先从托盘菜单恢复快捷键".into());
        }
        if before.active[index] {
            return Ok(());
        }
        if !register(&app, &key, index) {
            return Err("快捷键仍被占用，请更换组合键".into());
        }
        state.current.lock().unwrap().active[index] = true;
        return Ok(());
    }
    next[index] = key;
    replace(&app, &state, next)
}
#[tauri::command]
pub async fn restore_hotkeys(
    window: tauri::WebviewWindow,
    app: AppHandle,
    next: Vec<String>,
    state: tauri::State<'_, Hotkeys>,
) -> Result<(), String> {
    if window.label() != "settings" || !matches!(next.len(), 4 | 8 | COUNT) {
        return Err("无效的快捷键配置".into());
    }
    let _lock = state.changing.lock().await;
    let mut keys = hotkeys(state.clone());
    keys[..next.len()].clone_from_slice(&next);
    replace(&app, &state, keys)
}

#[cfg(windows)]
pub fn menu_keys(app: &AppHandle) -> (Keys, bool) {
    let state = app.state::<Hotkeys>();
    let keys = state.current.lock().unwrap();
    (
        std::array::from_fn(|i| {
            if keys.active[i] && (!keys.paused || i == PAUSE) {
                keys.keys[i].clone()
            } else {
                String::new()
            }
        }),
        keys.paused,
    )
}

pub fn request_pause(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let paused = toggle_pause(app.clone()).await;
        crate::tray::update_pause(&app, paused);
    });
}

async fn toggle_pause(app: AppHandle) -> bool {
    let state = app.state::<Hotkeys>();
    let _lock = state.changing.lock().await;
    let mut current = state.current.lock().unwrap().clone();
    let paused = !current.paused;
    if paused {
        state.current.lock().unwrap().paused = true
    }
    for (i, key) in current.keys.iter().enumerate() {
        if paused && i != PAUSE && current.active[i] {
            current.active[i] = !unregister(&app, key)
        }
        if !paused && !current.active[i] {
            current.active[i] = register(&app, key, i)
        }
    }
    let conflict = !paused && (0..COUNT).any(|i| !current.keys[i].is_empty() && !current.active[i]);
    current.paused = paused;
    *state.current.lock().unwrap() = current;
    let _ = app.emit_to("settings", "shortcut-status", ());
    if conflict {
        page(&app, "快捷键设置")
    }
    paused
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
        "settings" => ("pico-Settings", "json"),
        "csv" => ("pico-Words", "csv"),
        "anki" => ("pico-Anki", "txt"),
        _ => return Err("不支持的导出格式".into()),
    };
    let dir = crate::data_dir().with_file_name("picoExports");
    fs::create_dir_all(&dir).map_err(|_| "无法创建 picoExports 导出目录")?;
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
