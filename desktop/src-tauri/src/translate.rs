use pico_services::transport::Query;
use reqwest::Client;
use serde_json::Value;
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tauri::ipc::Channel;
use tokio::sync::watch;
pub struct Services {
    // No HTTP client, system proxy or TLS setup on startup or for local lookup.
    client: Mutex<Option<(String, Client)>>,
    channels: Mutex<HashMap<String, watch::Sender<u32>>>,
}
impl Services {
    pub fn new() -> Self {
        Self {
            client: Mutex::default(),
            channels: Mutex::default(),
        }
    }
    pub fn network(&self, setting: &str) -> Result<Client, String> {
        if setting == "offline" {
            return Err("仅离线模式已开启".into());
        }
        let mut cached = self.client.lock().unwrap();
        if let Some((active, client)) = cached.as_ref() {
            if active == setting {
                return Ok(client.clone());
            }
        }
        let client = pico_services::transport::client(setting)?;
        *cached = Some((setting.to_owned(), client.clone()));
        Ok(client)
    }
}
#[tauri::command]
pub fn validate_network(setting: String, state: tauri::State<'_, Services>) -> Result<(), String> {
    if setting != "offline" {
        state.network(&setting)?;
    }
    Ok(())
}
#[tauri::command]
pub fn begin_query(
    id: u32,
    provider: String,
    state: tauri::State<'_, Services>,
) -> Result<(), String> {
    if !pico_services::valid(&provider) {
        return Err("未知服务".into());
    }
    state
        .channels
        .lock()
        .unwrap()
        .entry(provider)
        .or_insert_with(|| watch::channel(0).0)
        .send_replace(id);
    Ok(())
}

async fn run(
    state: &Services,
    request: Query<'_>,
    progress: Option<&Channel<String>>,
) -> Result<String, String> {
    let Query {
        id,
        config: c,
        text,
        source,
        target,
        ..
    } = request;
    if pico_services::plugin::valid_id(id) {
        let result = crate::plugins::call(state, "translate", id, c, text, source, target).await?;
        return pico_services::plugin::text(&result);
    }
    if id == "local" {
        return pico_services::local::lookup(text).map(|entry| entry.to_string());
    }
    let client = state.network(c["network"].as_str().unwrap_or("system"))?;
    pico_services::transport::query(&client, request, |delta| {
        if let Some(channel) = progress {
            channel.send(delta.to_owned()).map_err(|_| "窗口已关闭")?;
        }
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn test_service(
    window: tauri::WebviewWindow,
    provider: String,
    config: Value,
    key: String,
    sentence: Option<bool>,
    state: tauri::State<'_, Services>,
) -> Result<String, String> {
    if window.label() != "settings" || !pico_services::valid(&provider) {
        return Err("请在设置中测试".into());
    }
    let secret = if pico_services::plugin::valid_id(&provider) {
        String::new()
    } else if key.trim().is_empty() {
        crate::account::get(&provider, &config)?
    } else {
        key.trim().to_owned()
    };
    tokio::time::timeout(
        Duration::from_secs(if pico_services::free(&provider) {
            10
        } else {
            25
        }),
        run(
            &state,
            Query {
                id: &provider,
                config: &config,
                key: &secret,
                text: if sentence == Some(true) {
                    "Reading is a pleasure."
                } else {
                    "hello"
                },
                source: "auto",
                target: "zh-Hans",
            },
            None,
        ),
    )
    .await
    .map_err(|_| "测试超时")?
}
#[tauri::command]
// Keep the Tauri IPC payload flat for compatibility with the reader.
#[allow(clippy::too_many_arguments)]
pub async fn translate(
    id: u32,
    provider: String,
    text: String,
    source: String,
    target: String,
    progress: Channel<String>,
    config: Value,
    state: tauri::State<'_, Services>,
) -> Result<String, String> {
    let mut current = state
        .channels
        .lock()
        .unwrap()
        .get(&provider)
        .ok_or("未知服务")?
        .subscribe();
    if *current.borrow_and_update() != id {
        return Err("已取消".into());
    }
    let key = if pico_services::plugin::valid_id(&provider) {
        String::new()
    } else {
        crate::account::get(&provider, &config)?
    };
    let seconds = if pico_services::free(&provider) {
        10
    } else {
        60
    };
    let request = Query {
        id: &provider,
        config: &config,
        key: &key,
        text: &text,
        source: &source,
        target: &target,
    };
    tokio::select! {
        _=current.changed()=>Err("已取消".into()),
        result=tokio::time::timeout(Duration::from_secs(seconds),run(&state,request,Some(&progress)))=>result.map_err(|_|"请求超时，请重试")?,
    }
}
