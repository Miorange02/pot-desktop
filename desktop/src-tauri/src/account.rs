use serde_json::{json, Value};
#[cfg(windows)]
mod vault {
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::Security::Credentials::*,
    };
    pub fn get(name: &[u16]) -> Result<String, String> {
        let mut ptr = std::ptr::null_mut();
        // CredReadW allocates the entire credential, including the blob.
        unsafe {
            CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &mut ptr)
                .map_err(|_| "请先在服务设置中保存 API Key")?;
            let key = if (*ptr).CredentialBlob.is_null() {
                Vec::new()
            } else {
                std::slice::from_raw_parts(
                    (*ptr).CredentialBlob,
                    (*ptr).CredentialBlobSize as usize,
                )
                .to_vec()
            };
            CredFree(ptr.cast());
            String::from_utf8(key).map_err(|_| "无法读取密钥".into())
        }
    }
    pub fn put(name: &[u16], key: &str) -> Result<(), String> {
        let mut name: Vec<u16> = name.to_vec();
        let mut bytes = key.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // Pointers refer to the owned buffers above for the duration of the call.
        unsafe { CredWriteW(&cred, 0) }.map_err(|_| "无法写入 Windows 凭据管理器".into())
    }
    pub fn delete(name: &[u16]) -> Result<(), String> {
        unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) }
            .map_err(|_| "无法删除 API Key".into())
    }
}
#[cfg(not(windows))]
mod vault {
    pub fn get(name: &[u16]) -> Result<String, String> {
        Err("当前版本仅支持 Windows 凭据库".into())
    }
    pub fn put(name: &[u16], _: &str) -> Result<(), String> {
        get(name).map(drop)
    }
    pub fn delete(name: &[u16]) -> Result<(), String> {
        get(name).map(drop)
    }
}

fn name(id: &str) -> Vec<u16> {
    format!("Pot.Reader.{}.{id}\0", crate::profile_id())
        .encode_utf16()
        .collect()
}
fn configurable(id: &str) -> bool {
    pico_services::custom(id)
        || pico_services::plugin::valid_id(id)
        || matches!(id, "vision" | "speech")
}
fn binding(id: &str, c: &Value) -> Value {
    if id == "deepl_cloud" {
        // Existing credentials are bound to the automatic official endpoint (null).
        match c["url"]
            .as_str()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            Some(url) => json!(["deepl_cloud", url]),
            None => Value::Null,
        }
    } else if pico_services::plugin::valid_id(id) {
        json!([c["url"], c["digest"]])
    } else if configurable(id) {
        json!([c["url"], c["protocol"]])
    } else {
        Value::Null
    }
}
pub fn get(id: &str, c: &Value) -> Result<String, String> {
    if pico_services::free(id) || (configurable(id) && c["hasKey"] != true) {
        return Ok(String::new());
    }
    let raw = vault::get(&name(id))?;
    let value: Value = serde_json::from_str(&raw).map_err(|_| "无法读取密钥")?;
    if value["binding"] != binding(id, c) {
        return Err("接口已更改，请重新输入密钥".into());
    }
    Ok(value["key"].as_str().unwrap_or("").to_owned())
}

#[tauri::command]
pub fn account(
    window: tauri::WebviewWindow,
    action: String,
    provider: String,
    config: Value,
    key: Option<String>,
    state: tauri::State<'_, crate::translate::Services>,
) -> Result<(), String> {
    let id = provider.as_str();
    if window.label() != "settings" || !(pico_services::valid(id) || configurable(id)) {
        return Err("请在服务设置中操作".into());
    }
    if id == "local" {
        return Ok(());
    }
    let target = name(id);
    if action == "delete" {
        if pico_services::plugin::valid_id(id) {
            crate::plugins::remove(id)?;
        }
        if vault::get(&target).is_ok() {
            vault::delete(&target)?;
        }
        return Ok(());
    }
    if action != "save" || pico_services::plugin::valid_id(id) {
        return Err("未知操作".into());
    }
    let secret = key.as_deref().unwrap_or("").trim();
    let saved;
    let effective = if secret.is_empty() {
        saved = get(id, &config)?;
        &saved
    } else {
        secret
    };
    if matches!(id, "vision" | "speech") {
        crate::media::remote_endpoint(&config)?;
    } else {
        pico_services::build(
            &state.network("system")?,
            id,
            &config,
            effective,
            "hello",
            "auto",
            "zh-Hans",
        )?
        .build()
        .map_err(|_| "请检查接口配置")?;
    }
    if !secret.is_empty() && !pico_services::free(id) {
        if !secret.bytes().all(|c| c.is_ascii_graphic()) {
            return Err("API Key 格式错误".into());
        }
        let blob = json!({"binding":binding(id,&config),"key":secret}).to_string();
        if blob.len() > 2560 {
            return Err("凭据过长".into());
        }
        vault::put(&target, &blob)?;
    } else if configurable(id) && config["hasKey"] != true && vault::get(&target).is_ok() {
        vault::delete(&target)?;
    }
    Ok(())
}

pub fn extension_values(id: &str, c: &Value, values: &Value) -> Result<(), String> {
    let target = name(id);
    if c["hasKey"] != true {
        if vault::get(&target).is_ok() {
            vault::delete(&target)?
        }
        return Ok(());
    }
    let items = values.as_object().ok_or("插件配置无效")?;
    if items.is_empty() {
        return get(id, c).map(drop);
    }
    if items.values().any(|v| !v.is_string()) {
        return Err("插件字段须为文本".into());
    }
    let raw = json!({"binding":binding(id,c),"key":values.to_string()}).to_string();
    if raw.len() > 2560 {
        return Err("插件参数过长".into());
    }
    vault::put(&target, &raw)
}

#[test]
fn deepl_key_binding_preserves_legacy_official_keys_and_separates_other_origins() {
    let bind = |url: &str| binding("deepl_cloud", &json!({"url":url}));
    assert_eq!(bind(""), Value::Null);
    assert_eq!(binding("deepl_cloud", &json!({})), Value::Null);
    assert_ne!(bind("https://gateway.example"), Value::Null);
    assert_ne!(
        bind("https://gateway.example"),
        bind("https://other.example")
    );
}
