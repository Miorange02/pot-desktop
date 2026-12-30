use reqwest::Client;
use serde_json::Value;
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tauri::ipc::Channel;
use tokio::sync::watch;
pub struct Services {
    pub client: Client,
    channels: Mutex<HashMap<String, watch::Sender<u32>>>,
}
impl Services {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .user_agent("Pot/0.3")
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("HTTP client"),
            channels: Mutex::default(),
        }
    }
}
#[tauri::command]
pub fn begin_query(
    id: u32,
    provider: String,
    state: tauri::State<'_, Services>,
) -> Result<(), String> {
    if !pot_services::valid(&provider) {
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
    client: &Client,
    id: &str,
    c: &Value,
    key: &str,
    text: &str,
    source: &str,
    target: &str,
    progress: Option<&Channel<String>>,
) -> Result<String, String> {
    let req = pot_services::build(client, id, c, key, text, source, target)?;
    let mut response = req
        .send()
        .await
        .map_err(|_| "连接失败，请检查网络和服务配置")?;
    let html = matches!(id, "cambridge_dict" | "bing_dict");
    // Dictionary sites sometimes canonicalize the spelling or locale.
    if html && response.status().is_redirection() {
        let link = response
            .headers()
            .get("location")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| response.url().join(s).ok())
            .filter(|u| u.origin() == response.url().origin())
            .ok_or("词典重定向异常")?;
        response = client.get(link).send().await.map_err(|_| "无法打开词典")?;
    }
    if !response.status().is_success() {
        return Err(format!("请求失败 · HTTP {}", response.status().as_u16()));
    }
    let streaming = response
        .headers()
        .get("content-type")
        .and_then(|t| t.to_str().ok())
        .is_some_and(|v| v.starts_with("text/event-stream"));
    let mut stream = pot_services::TranslationStream::default();
    let mut total = 0;
    let mut bytes = vec![];
    while let Some(part) = response.chunk().await.map_err(|_| "服务响应异常")? {
        total += part.len();
        if total > 2 * 1024 * 1024 {
            return Err("服务响应过大".into());
        }
        if streaming {
            let delta = stream.push(&part)?;
            if let Some(channel) = progress.filter(|_| !delta.is_empty()) {
                channel.send(delta.to_owned()).map_err(|_| "窗口已关闭")?;
            }
            if stream.done() {
                break;
            }
        } else {
            bytes.extend_from_slice(&part)
        }
    }
    if streaming {
        return stream.finish();
    }
    if html {
        return String::from_utf8(bytes).map_err(|_| "词典编码异常".into());
    }
    let data = serde_json::from_slice(&bytes).map_err(|_| "服务未返回 JSON")?;
    pot_services::parse(id, c, &data)
}

#[tauri::command]
pub async fn test_service(
    window: tauri::WebviewWindow,
    provider: String,
    config: Value,
    key: String,
    state: tauri::State<'_, Services>,
) -> Result<String, String> {
    if window.label() != "settings" || !pot_services::valid(&provider) {
        return Err("请在设置中测试".into());
    }
    let secret = if key.trim().is_empty() {
        crate::account::get(&provider, &config)?
    } else {
        key.trim().to_owned()
    };
    tokio::time::timeout(
        Duration::from_secs(25),
        run(
            &state.client,
            &provider,
            &config,
            &secret,
            "hello",
            "auto",
            "zh-Hans",
            None,
        ),
    )
    .await
    .map_err(|_| "测试超时")?
}
#[tauri::command]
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
    let key = crate::account::get(&provider, &config)?;
    let seconds = if pot_services::free(&provider) {
        10
    } else {
        60
    };
    tokio::select! {
        _=current.changed()=>Err("已取消".into()),
        result=tokio::time::timeout(Duration::from_secs(seconds),run(&state.client,&provider,&config,&key,&text,&source,&target,Some(&progress)))=>result.map_err(|_|"请求超时，请重试")?,
    }
}
