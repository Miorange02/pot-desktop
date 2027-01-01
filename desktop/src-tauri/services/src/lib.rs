pub mod local;
pub mod plugin;
mod signed;
mod stream;
pub mod transport;
use reqwest::{Client, RequestBuilder, Url};
use serde_json::{json, Value};
use std::sync::LazyLock;
pub use stream::TranslationStream;
static CATALOG: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../catalog.json")).unwrap());

pub fn custom(id: &str) -> bool {
    id.strip_prefix("custom-")
        .is_some_and(|v| v.len() == 36 && uuid::Uuid::parse_str(v).is_ok())
}
pub fn valid(id: &str) -> bool {
    custom(id) || plugin::valid_id(id) || CATALOG.get(id).is_some()
}
pub fn free(id: &str) -> bool {
    CATALOG[id]["free"] == true
}
fn protocol<'a>(id: &'a str, c: &'a Value) -> &'a str {
    if custom(id) {
        c["protocol"].as_str().unwrap_or("")
    } else {
        CATALOG[id]["protocol"].as_str().unwrap_or(id)
    }
}
pub fn endpoint(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "请输入完整接口地址")?;
    if !(url.scheme() == "https"
        || (url.scheme() == "http"
            && matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"))))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("仅允许 HTTPS 或本机 HTTP，地址中不能含账号、参数或片段".into());
    }
    Ok(url)
}
// Accept an origin, a /v2 base, or the full path of a compatible gateway.
fn deepl_endpoint(config: &Value, key: &str) -> Result<Url, String> {
    let raw = config["url"].as_str().unwrap_or("").trim();
    if raw.is_empty() {
        return endpoint(if key.ends_with(":fx") {
            "https://api-free.deepl.com/v2/translate"
        } else {
            "https://api.deepl.com/v2/translate"
        });
    }
    let mut url = endpoint(raw)?;
    match url.path() {
        "/" | "/v2" | "/v2/" => url.set_path("/v2/translate"),
        _ => {}
    }
    Ok(url)
}

fn language<'a>(p: &str, s: &'a str) -> &'a str {
    match (p, s) {
        ("bing", _) | ("volcengine", "zh-Hant") => s,
        ("google", "zh-Hans") => "zh-CN",
        ("yandex", "auto") => "",
        ("baidu" | "baidu_field" | "niutrans", "zh-Hant") => "cht",
        ("youdao", "zh-Hans") => "zh-CHS",
        ("youdao", "zh-Hant") => "zh-CHT",
        ("baidu" | "baidu_field" | "youdao", _) => match s {
            "zh-Hans" => "zh",
            "ja" => "jp",
            "ko" => "kor",
            "fr" => "fra",
            "es" => "spa",
            "vi" => "vie",
            "ms" => "may",
            "uk" => "ukr",
            _ => s,
        },
        ("caiyun" | "yandex", "zh-Hant") => "zh",
        (_, "zh-Hans") => "zh",
        (_, "zh-Hant") => "zh-TW",
        _ => s,
    }
}
fn render(v: &mut Value, from: &str, to: &str, text: &str, model: &str) {
    match v {
        Value::String(s) => {
            *s = s
                .replace("{source}", from)
                .replace("{target}", to)
                .replace("{model}", model)
                .replace("{text}", text)
        }
        Value::Array(a) => {
            for x in a {
                render(x, from, to, text, model)
            }
        }
        Value::Object(o) => {
            for x in o.values_mut() {
                render(x, from, to, text, model)
            }
        }
        _ => (),
    }
}

pub fn build(
    client: &Client,
    id: &str,
    c: &Value,
    key: &str,
    text: &str,
    source: &str,
    target: &str,
) -> Result<RequestBuilder, String> {
    if !valid(id) {
        return Err("未知服务".into());
    }
    if text.trim().is_empty() || text.encode_utf16().count() > 16000 {
        return Err("请选取 1 到 16000 个字符".into());
    }
    if !free(id) && !custom(id) && key.is_empty() {
        return Err("请在服务设置中填写密钥".into());
    }
    let p = protocol(id, c);
    let from = language(p, source);
    let to = language(p, target);
    let spec = &CATALOG[id];
    if spec["group"] == "词典"
        && (text.chars().count() > 100 || text.split_whitespace().count() > 8)
    {
        return Err("请选取单词或短语".into());
    }
    if custom(id) || spec["group"] == "AI" {
        let model = c["model"]
            .as_str()
            .or(spec["model"].as_str())
            .unwrap_or("")
            .trim();
        let raw = if custom(id) { &c["url"] } else { &spec["url"] }
            .as_str()
            .unwrap_or("");
        if !matches!(p, "json" | "deeplx") && model.is_empty() {
            return Err("请填写模型名".into());
        }
        if raw.contains("{model}")
            && !model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        {
            return Err("模型名不合法".into());
        }
        let url = endpoint(&raw.replace("{model}", model))?;
        if raw.contains("{model}")
            && url.origin() != endpoint(&raw.replace("{model}", "example"))?.origin()
        {
            return Err("模型名只能用于接口路径".into());
        }
        const DEFAULT_PROMPT: &str = "Translate from {source} to {target} (BCP 47, auto = detect). Return only the translation.";
        let prompt = c["prompt"]
            .as_str()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or(DEFAULT_PROMPT)
            .replace("{source}", source)
            .replace("{target}", target);
        let mut req = client.post(url);
        if !key.is_empty() {
            req = match p {
                "claude" => req.header("x-api-key", key),
                "gemini" => req.header("x-goog-api-key", key),
                "json" if c["auth"] == "x-api-key" => req.header("x-api-key", key),
                _ => req.bearer_auth(key),
            }
        }
        let stream = c["stream"] == true;
        let with_temperature = |mut body: Value| -> Result<Value, String> {
            if let Some(t) = c["temperature"].as_f64() {
                let max = if p == "claude" { 1.0 } else { 2.0 };
                if !(0.0..=max).contains(&t) {
                    return Err(format!("温度须在 0 到 {max} 之间"));
                }
                if p == "gemini" {
                    body["generationConfig"] = json!({"temperature":t});
                } else {
                    body["temperature"] = json!(t);
                }
            }
            Ok(body)
        };
        let request = match p {
            "responses" => req.json(&with_temperature(json!({
                "model":model,"instructions":prompt,"input":text,"store":false,"stream":stream}))?),
            "chat" => req.json(&with_temperature(json!({
                "model":model,"stream":stream,"messages":[{"role":"system","content":prompt},{"role":"user","content":text}]}))?),
            "claude" => req
                .header("anthropic-version", "2023-06-01")
                .json(&with_temperature(json!({"model":model,"stream":stream,"max_tokens":4096,"system":prompt,"messages":[{"role":"user","content":text}]}))?),
            "gemini" => req.json(&with_temperature(json!({
                "system_instruction":{"parts":[{"text":prompt}]},"contents":[{"parts":[{"text":text}]}]}))?),
            "deeplx" => req.json(&json!({
                "source_lang":from,"target_lang":to.to_uppercase(),"text":text})),
            "json" => {
                let template = c["body"].as_str().unwrap_or("");
                let mut body: Value = serde_json::from_str(template).map_err(|_| "请求体不是有效 JSON")?;
                if !template.contains("{text}") || !c["pointer"].as_str().unwrap_or("").starts_with('/') {
                    return Err("需要 {text} 和以 / 开头的结果路径".into());
                }
                render(&mut body, source, target, text, model);
                req.json(&body)
            }
            _ => return Err("未知接口协议".into()),
        };
        return Ok(request);
    }
    let request = match p {
        "bing" => {
            let req = client
                .post("https://edge.microsoft.com/translate/translatetext")
                .query(&[("isEnterpriseClient", "false"), ("to", to)])
                .json(&[text]);
            if from == "auto" {
                req
            } else {
                req.query(&[("from", from)])
            }
        }
        "google" => {
            let url=if c["site"]=="web"{"https://translate.google.com/translate_a/single"}else{"https://translate.googleapis.com/translate_a/single"};
            let params=[("client","at"),("sl",from),("tl",to),("hl",to),("dt","t"),("ie","UTF-8"),("oe","UTF-8"),("dj","1")];
            if text.len()>1800{
                client.post(url).query(&params).form(&[("q",text)])
            }else{
                client.get(url).query(&params).query(&[("q",text)])
            }
        }
        "bing_dict" => {
            let url=if c["site"]=="global"{"https://www.bing.com/dict/search"}else{"https://cn.bing.com/dict/search"};
            client.get(url).header("accept-language","zh-CN,zh;q=0.9,en;q=0.8").query(&[("q",text),("mkt","zh-CN"),("setlang","zh-cn")])
        },
        "cambridge_dict" => {
            if !matches!(source, "en" | "auto") || !text.chars().any(|v| v.is_ascii_alphabetic()) {
                return Err("剑桥词典仅支持英文词条".into());
            }
            let lang = match target {
                "zh-Hans" => "english-chinese-simplified",
                "zh-Hant" => "english-chinese-traditional",
                "en" => "english",
                _ => return Err("剑桥词典请选择中文或英文目标".into()),
            };
            let mut url = endpoint("https://dictionary.cambridge.org/dictionary")?;
            url.path_segments_mut().unwrap().push(lang).push(&text.trim().to_lowercase().replace(' ', "-"));
            client.get(url)
        }
        "deepl_cloud" => {
            let url = deepl_endpoint(c, key)?;
            let lang = match target {
                "zh-Hans" => "ZH-HANS",
                "zh-Hant" => "ZH-HANT",
                "pt" => "PT-PT",
                _ => to,
            };
            let mut data = json!({"text":[text],"target_lang":lang.to_uppercase()});
            if from != "auto" {
                data["source_lang"] = json!(from.split('-').next().unwrap().to_uppercase())
            }
            client.post(url).header("Authorization", format!("DeepL-Auth-Key {key}")).json(&data)
        }
        // Saladict 92b00b4: an empty source_lang selects automatic detection.
        "yandex" => client
            .post("https://translate.yandex.net/api/v1/tr.json/translate")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36")
            .query(&[("id", format!("{}-0-0", uuid::Uuid::new_v4().simple())), ("srv", "android".to_owned())])
            .form(&[("source_lang",from),("target_lang",to),("text",text)]),
        "niutrans" => client
            .post("https://api.niutrans.com/NiuTransServer/translation")
            .header("Accept", "application/json")
            .json(&json!({"from":from,"to":to,"apikey":key,"src_text":text})),
        "caiyun" => client
            .post("https://api.interpreter.caiyunai.com/v1/translator")
            .header("x-authorization", format!("token {key}"))
            .json(&json!({
                "source":[text],"trans_type":format!("{from}2{to}"),"detect":from=="auto","request_id":uuid::Uuid::new_v4().to_string()})),
        _ => signed::build(client, p, c, key, text, from, to)?,
    };
    Ok(request)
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
fn collect(data: &Value, pointer: &str, sep: &str) -> String {
    data.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.pointer(pointer)?.as_str())
        .collect::<Vec<_>>()
        .join(sep)
}
pub fn parse(id: &str, c: &Value, data: &Value) -> Result<String, String> {
    let p = protocol(id, c);
    if p == "niutrans"
        && data["tgt_text"]
            .as_str()
            .is_none_or(|s| s.trim().is_empty())
    {
        let code = &data["error_code"];
        let number = code
            .as_str()
            .unwrap_or("")
            .parse::<u64>()
            .ok()
            .or_else(|| code.as_u64());
        return Err(match number {
            Some(n) => format!("小牛翻译返回错误码 {n}，请核对密钥、额度和语种"),
            None => "小牛翻译未返回译文，请检查密钥和服务状态".into(),
        });
    }
    let result = match p {
        "google" if data["sentences"].is_array() => collect(&data["sentences"], "/trans", ""),
        "google" => collect(&data[0], "/0", ""),
        "responses" => data["output"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| collect(&v["content"], "/text", ""))
            .collect(),
        "claude" => collect(&data["content"], "/text", ""),
        "gemini" => collect(&data["candidates"][0]["content"]["parts"], "/text", ""),
        "baidu" | "baidu_field" => collect(&data["trans_result"], "/dst", "\n"),
        "volcengine" => collect(&data["TranslationList"], "/Translation", "\n"),
        "youdao" if data["basic"]["explains"].is_array() => {
            collect(&data["basic"]["explains"], "", "\n")
        }
        _ => {
            let pointer = match p {
                "bing" => "/0/translations/0/text",
                "deepl_cloud" => "/translations/0/text",
                "alibaba" => "/Data/Translated",
                "tencent" => "/Response/TargetText",
                "youdao" => "/translation/0",
                "yandex" => "/text/0",
                "niutrans" => "/tgt_text",
                "caiyun" => "/target/0",
                "chat" => "/choices/0/message/content",
                "deeplx" => "/data",
                "json" => c["pointer"].as_str().unwrap_or(""),
                _ => return Err("未知结果格式".into()),
            };
            data.pointer(pointer)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        }
    };
    if result.trim().is_empty() {
        return Err("未找到译文，请检查语种、模型、密钥或结果路径".into());
    }
    if matches!(p, "chat" | "responses" | "claude" | "gemini") {
        // Several compatible endpoints put private reasoning in a separate field, others use a leading tag.
        if let Some(content) = result.trim_start().strip_prefix("<think>") {
            return content
                .split_once("</think>")
                .map(|(_, s)| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "未收到最终译文".into());
        }
    }
    Ok(result)
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

#[cfg(test)]
mod tests;
