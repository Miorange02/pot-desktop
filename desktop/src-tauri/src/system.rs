use crate::translate::Services;
use semver::Version;
use serde_json::{json, Value};
use tauri::WebviewWindow;

#[cfg(windows)]
fn startup_setting(enabled: Option<bool>) -> std::io::Result<bool> {
    use winreg::{enums::*, RegKey};
    let run = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let command = format!(r#""{}" --autostart"#, std::env::current_exe()?.display());
    let key = match enabled {
        Some(_) => run.create_subkey(path)?.0,
        None => match run.open_subkey(path) {
            Ok(key) => key,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        },
    };
    let active = match key.get_value::<String, _>("pico") {
        Ok(value) => value.eq_ignore_ascii_case(&command),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e),
    };
    match enabled {
        Some(true) => key.set_value("pico", &command)?,
        Some(false) if active => key.delete_value("pico")?,
        _ => {}
    }
    Ok(enabled.unwrap_or(active))
}

#[tauri::command]
pub fn startup(window: WebviewWindow, enabled: Option<bool>) -> Result<bool, String> {
    if window.label() != "settings" {
        return Err("仅可在设置窗口操作".into());
    }
    #[cfg(windows)]
    return startup_setting(enabled).map_err(|_| "无法访问当前用户的启动项".into());
    #[cfg(not(windows))]
    Err("当前仅支持 Windows".into())
}

// Repository IDs survive a GitHub rename. Only read public release metadata.
const LATEST: &str = "https://api.github.com/repositories/1517749500/releases/latest";
fn version_info(tag: &str, current: &str) -> Result<Value, String> {
    let latest =
        Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| "发布版本号格式异常")?;
    let current = Version::parse(current).map_err(|_| "当前版本号格式异常")?;
    Ok(
        json!({"version": latest.to_string(), "newer": latest.pre.is_empty() && latest.cmp_precedence(&current).is_gt()}),
    )
}

#[tauri::command]
pub async fn check_update(
    window: WebviewWindow,
    network: String,
    state: tauri::State<'_, Services>,
) -> Result<Value, String> {
    if window.label() != "settings" {
        return Err("无效窗口".into());
    }
    let response = state
        .network(&network)?
        .get(LATEST)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "无法连接 GitHub，请检查网络或代理")?;
    match response.status().as_u16() {
        404 => return Err("GitHub 暂无可用的正式发布版".into()),
        403 | 429 => return Err("GitHub 限制访问，请稍后再试".into()),
        200 => {}
        code => return Err(format!("GitHub 返回 HTTP {code}")),
    }
    let data: Value = response.json().await.map_err(|_| "GitHub 返回格式异常")?;
    version_info(
        data["tag_name"].as_str().ok_or("缺少版本号")?,
        env!("CARGO_PKG_VERSION"),
    )
}

#[tauri::command]
pub fn open_releases(window: WebviewWindow) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("无效窗口".into());
    }
    #[cfg(windows)]
    {
        use windows::{
            core::{w, PCWSTR},
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                w!("https://github.com/Miorange02/pot-desktop/releases"),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if result.0 as isize > 32 {
            return Ok(());
        }
    }
    Err("无法打开默认浏览器".into())
}

#[test]
fn compare_releases() {
    for (tag, update) in [
        ("v0.10.0", true),
        ("0.9.7", false),
        ("0.9.6", false),
        ("v1.0.0-beta.1", false),
    ] {
        assert_eq!(version_info(tag, "0.9.7").unwrap()["newer"], update);
    }
    assert!(version_info("latest", "0.9.7").is_err());
}
