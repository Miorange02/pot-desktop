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
fn binding(id: &str, c: &Value) -> Value {
    if pot_services::custom(id) {
        json!([c["url"], c["protocol"]])
    } else {
        Value::Null
    }
}
pub fn get(id: &str, c: &Value) -> Result<String, String> {
    if pot_services::free(id) || (pot_services::custom(id) && c["hasKey"] != true) {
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
    if window.label() != "settings" || !pot_services::valid(id) {
        return Err("请在服务设置中操作".into());
    }
    let target = name(id);
    if action == "delete" {
        if vault::get(&target).is_ok() {
            vault::delete(&target)?;
        }
        return Ok(());
    }
    if action != "save" {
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
    pot_services::build(
        &state.client,
        id,
        &config,
        effective,
        "hello",
        "auto",
        "zh-Hans",
    )?
    .build()
    .map_err(|_| "请检查接口配置")?;
    if !secret.is_empty() && !pot_services::free(id) {
        if !secret.bytes().all(|c| c.is_ascii_graphic()) {
            return Err("API Key 格式错误".into());
        }
        let blob = json!({"binding":binding(id,&config),"key":secret}).to_string();
        if blob.len() > 2560 {
            return Err("凭据过长".into());
        }
        vault::put(&target, &blob)?;
    } else if pot_services::custom(id) && config["hasKey"] != true && vault::get(&target).is_ok() {
        vault::delete(&target)?;
    }
    Ok(())
}
