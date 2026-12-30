use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::watch;

pub struct Services {
    pub client: Client,
    pub bing: watch::Sender<u32>,
    pub ollama: watch::Sender<u32>,
}

impl Services {
    fn channel(&self, provider: &str) -> Result<&watch::Sender<u32>, String> {
        match provider {
            "bing" => Ok(&self.bing),
            "ollama" => Ok(&self.ollama),
            _ => Err("未知服务".into()),
        }
    }
}

#[tauri::command]
pub fn begin_query(
    id: u32,
    provider: String,
    state: tauri::State<'_, Services>,
) -> Result<(), String> {
    state.channel(&provider)?.send_replace(id);
    Ok(())
}

// The renderer can only select a built-in provider, never supply an arbitrary URL.
#[tauri::command]
pub async fn translate(
    id: u32,
    provider: String,
    text: String,
    target: String,
    model: String,
    state: tauri::State<'_, Services>,
) -> Result<String, String> {
    let mut current = state.channel(&provider)?.subscribe();
    if *current.borrow_and_update() != id {
        return Err("已取消".into());
    }
    if text.trim().is_empty() || text.encode_utf16().count() > 16000 {
        return Err("请选取 1 到 16000 个字符".into());
    }
    let (request, pointer) = match provider.as_str() {
        "bing" => (
            state.client.post("https://edge.microsoft.com/translate/translatetext")
                .query(&[("isEnterpriseClient", "false"), ("to", target.as_str())])
                .timeout(Duration::from_secs(8))
                .json(&[text]),
            "/0/translations/0/text"
        ),
        "ollama" => (
            state.client.post("http://127.0.0.1:11434/api/chat")
                .timeout(Duration::from_secs(60))
                .json(&json!({
                    "model": model, "stream": false, "messages": [
                        {"role":"system", "content":format!("Translate the user's text into {target}. Return only the translation.")},
                        {"role":"user", "content":text}
                    ]
                })),
            "/message/content"
        ),
        _ => return Err("未知服务".into()),
    };
    let execute = async {
        let response = request.send().await.map_err(|e| {
            if e.is_timeout() {
                "请求超时，请重试"
            } else if provider == "ollama" {
                "无法连接本机 Ollama，请检查服务是否已启动"
            } else {
                "无法连接 Bing，请检查网络"
            }
        })?;
        if !response.status().is_success() {
            return Err(format!(
                "服务暂时不可用 · HTTP {}",
                response.status().as_u16()
            ));
        }
        let data: Value = response.json().await.map_err(|_| "服务响应格式异常")?;
        data.pointer(pointer)
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| "服务未返回译文".to_owned())
    };
    tokio::select! {
        _ = current.changed() => Err("已取消".into()),
        result = execute => result,
    }
}
