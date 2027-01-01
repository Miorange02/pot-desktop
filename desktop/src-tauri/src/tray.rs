use crate::{open, settings};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager,
};
struct PauseItem(MenuItem<tauri::Wry>);
pub fn update_pause(app: &AppHandle, paused: bool) {
    if let Some(item) = app.try_state::<PauseItem>() {
        let _ = item.0.set_text(if paused {
            "恢复快捷键"
        } else {
            "暂停快捷键"
        });
    }
}
pub fn setup(app: &App) -> tauri::Result<()> {
    let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
    let input = item("input", "输入翻译")?;
    let clipboard = item("clipboard", "翻译剪贴板")?;
    let text = item("extract", "文字提取")?;
    let screen = item("screen", "截图翻译")?;
    let history = item("history", "历史记录")?;
    let words = item("words", "生词本")?;
    let services = item("services", "服务设置")?;
    let diagnostics = item("diagnostics", "网络检测")?;
    let prefs = item("settings", "偏好设置")?;
    let pause = item("pause", "暂停快捷键")?;
    let quit = item("quit", "退出 pico")?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &input,
            &clipboard,
            &text,
            &screen,
            &line()?,
            &history,
            &words,
            &line()?,
            &services,
            &diagnostics,
            &prefs,
            &pause,
            &line()?,
            &quit,
        ],
    )?;
    app.manage(PauseItem(pause));
    TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("pico · 左键输入翻译，右键打开菜单")
        .show_menu_on_left_click(false)
        .menu(&menu)
        .on_tray_icon_event(|icon, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                open(icon.app_handle(), 1)
            }
        })
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "input" => open(app, 1),
            "clipboard" => open(app, 4),
            "extract" => open(app, 2),
            "screen" => open(app, 3),
            "history" => open(app, 5),
            "words" => open(app, 6),
            "settings" => open(app, 7),
            "services" => settings::page(app, "服务设置"),
            "pause" => settings::request_pause(app),
            "diagnostics" => settings::page(app, "网络检测"),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
