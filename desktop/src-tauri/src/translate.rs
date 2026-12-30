use reqwest::Client;
use serde_json::{json, Value};
use std::{collections::HashMap, time::Duration};
use tokio::sync::watch;

pub struct Services {
    pub client: Client,
    channels: HashMap<&'static str, watch::Sender<u32>>,
}

impl Services {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .user_agent("Pot/0.2")
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("HTTP client"),
            channels: ["bing", "google", "ecdict", "openai", "chatgpt", "ollama"]
                .into_iter()
                .map(|id| (id, watch::channel(0).0))
                .collect(),
        }
    }
    fn channel(&self, provider: &str) -> Result<&watch::Sender<u32>, String> {
        self.channels.get(provider).ok_or_else(|| "未知服务".into())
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

fn dictionary(data: &Value) -> String {
    let mut lines = vec![];
    if let Some(items) = data["pronunciations"].as_array() {
        for p in items {
            if let Some(s) = p["symbol"].as_str() {
                lines.push(s.to_owned());
            }
        }
    }
    if let Some(items) = data["explanations"].as_array() {
        for e in items {
            if let Some(words) = e["explains"].as_array() {
                let text = words
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("；");
                lines.push(format!("{}  {}", e["trait"].as_str().unwrap_or(""), text));
            }
        }
    }
    if lines.is_empty() {
        return data.as_str().unwrap_or_default().to_owned();
    }
    lines.join("\n")
}

#[tauri::command]
pub async fn translate(
    app: tauri::AppHandle,
    id: u32,
    provider: String,
    text: String,
    source: String,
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
    let instructions=format!("Translate from {source} to {target} (BCP 47 language tags, auto = detect language). Return only the translation.");
    let execute = async {
        let client = &state.client;
        let request = match provider.as_str() {
            "chatgpt" => return crate::account::chat(&app, &text, &instructions).await,
            "openai" => client
                .post("https://api.openai.com/v1/responses")
                .bearer_auth(crate::account::api_key()?)
                .json(
                    &json!({"model":model,"instructions":instructions,"input":text,"store":false}),
                ),
            "bing" => {
                let req = client
                    .post("https://edge.microsoft.com/translate/translatetext")
                    .query(&[("isEnterpriseClient", "false"), ("to", target.as_str())])
                    .json(&[&text]);
                if source == "auto" {
                    req
                } else {
                    req.query(&[("from", &source)])
                }
            }
            "google" => {
                fn lang(s: &str) -> &str {
                    match s {
                        "zh-Hans" => "zh-CN",
                        "zh-Hant" => "zh-TW",
                        other => other,
                    }
                }
                client
                    .get("https://translate.google.com/translate_a/single")
                    .query(&[
                        ("client", "gtx"),
                        ("dt", "t"),
                        ("sl", lang(&source)),
                        ("tl", lang(&target)),
                        ("q", text.as_str()),
                    ])
            }
            "ecdict" => {
                if target != "zh-Hans"
                    || text.len() > 120
                    || !text.chars().any(|c| c.is_ascii_alphabetic())
                {
                    return Err("ECDICT 适合查询英汉单词和短语".into());
                }
                client
                    .post("https://pot-app.com/api/dict")
                    .json(&json!({"text":text}))
            }
            "ollama" => client.post("http://127.0.0.1:11434/api/chat").json(&json!({
                "model": model, "stream": false, "messages": [
                    {"role":"system","content":instructions},{"role":"user","content":text}
                ]
            })),
            _ => return Err("未知服务".into()),
        };
        let response = request
            .send()
            .await
            .map_err(|_| "连接失败，请检查网络和服务配置")?;
        if !response.status().is_success() {
            return Err(format!("请求失败 · HTTP {}", response.status().as_u16()));
        }
        let data: Value = response.json().await.map_err(|_| "服务响应格式异常")?;
        let result = match provider.as_str() {
            "google" => data[0]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| item[0].as_str())
                .collect::<String>(),
            "openai" => data["output"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| item["content"].as_array())
                .flatten()
                .filter(|part| part["type"] == "output_text")
                .filter_map(|part| part["text"].as_str())
                .collect(),
            "ecdict" => dictionary(&data),
            "ollama" => data["message"]["content"]
                .as_str()
                .unwrap_or_default()
                .into(),
            _ => data[0]["translations"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .into(),
        };
        if result.trim().is_empty() {
            return Err("未找到结果".into());
        }
        Ok(result)
    };
    let seconds = match provider.as_str() {
        "openai" | "ollama" | "chatgpt" => 90,
        _ => 8,
    };
    tokio::select! {
        _=current.changed()=>Err("已取消".into()),
        result=tokio::time::timeout(Duration::from_secs(seconds),execute)=>result.map_err(|_|"请求超时，请重试")?,
    }
}
