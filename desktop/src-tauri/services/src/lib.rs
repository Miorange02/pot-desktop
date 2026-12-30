mod signed;
mod stream;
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
    custom(id) || CATALOG.get(id).is_some()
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
fn endpoint(raw: &str) -> Result<Url, String> {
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
fn language<'a>(p: &str, s: &'a str) -> &'a str {
    match (p, s) {
        ("bing", _) | ("volcengine", "zh-Hant") => s,
        ("google", "zh-Hans") => "zh-CN",
        ("baidu" | "baidu_field", "zh-Hant") => "cht",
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
        ("lingva", "zh-Hant") => "zh_HANT",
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
        let request = match p {
            "responses" => req.json(&json!({
                "model":model,"instructions":prompt,"input":text,"store":false,"stream":stream})),
            "chat" => req.json(&json!({
                "model":model,"stream":stream,"messages":[{"role":"system","content":prompt},{"role":"user","content":text}]})),
            "claude" => req
                .header("anthropic-version", "2023-06-01")
                .json(&json!({"model":model,"stream":stream,"max_tokens":4096,"system":prompt,"messages":[{"role":"user","content":text}]})),
            "gemini" => req.json(&json!({
                "system_instruction":{"parts":[{"text":prompt}]},"contents":[{"parts":[{"text":text}]}]})),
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
        "google" => client
            .get("https://translate.google.com/translate_a/single")
            .query(&[("client", "gtx"), ("dt", "t"), ("sl", from), ("tl", to), ("q", text)]),
        "ecdict" => {
            if !target.starts_with("zh") || !text.chars().any(|c| c.is_ascii_alphabetic()) {
                return Err("ECDICT 适合查询英汉单词和短语".into());
            }
            client.post("https://pot-app.com/api/dict").json(&json!({"text":text}))
        }
        "bing_dict" => client.get("https://cn.bing.com/dict/search").query(&[("q", text)]),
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
        "lingva" => {
            let mut url = endpoint(c["url"].as_str().unwrap_or("https://lingva.ml"))?;
            url.path_segments_mut().unwrap().pop_if_empty().extend(["api", "v1", from, to, &text.replace('/', "@@")]);
            client.get(url)
        }
        "yandex" => client
            .post("https://translate.yandex.net/api/v1/tr.json/translate")
            .query(&[("id", format!("{}-0-0", uuid::Uuid::new_v4().simple())), ("srv", "android".to_owned())])
            .form(&[("source_lang", from), ("target_lang", to), ("text", text)]),
        "transmart" => client.post("https://transmart.qq.com/api/imt").json(&json!({
                "header":{"fn":"auto_translation","client_key":format!("browser-pot-{}",uuid::Uuid::new_v4())},
                "type":"plain",
                "source":{"lang":from,"text_list":[text]},"target":{"lang":to}})),
        "deepl" => {
            let timestamp = (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1000000) as u64;
            let n = text.matches('i').count() as u64 + 1;
            let stamp = if n > 1 { timestamp - timestamp % n + n } else { timestamp };
            let source_lang = if from == "auto" { "auto".into() } else { from.split('-').next().unwrap().to_uppercase() };
            let id = (100000 + (uuid::Uuid::new_v4().as_u128() % 100000) as u64) * 1000;
            client.post("https://www2.deepl.com/jsonrpc").json(&json!({
                "jsonrpc":"2.0","method":"LMT_handle_texts",
                "params":{"splitting":"newlines",
                    "lang":{"source_lang_user_selected":source_lang,"target_lang":to.split('-').next().unwrap().to_uppercase()},
                    "texts":[{"text":text,"requestAlternatives":0}],"timestamp":stamp},"id":id}))
        }
        "deepl_cloud" => {
            let url = if key.ends_with(":fx") {
                "https://api-free.deepl.com/v2/translate"
            } else {
                "https://api.deepl.com/v2/translate"
            };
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
        "niutrans" => client
            .post("https://api.niutrans.com/NiuTransServer/translation")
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
    let result = match p {
        "google" => collect(&data[0], "/0", ""),
        "ecdict" => dictionary(data),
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
        "transmart" => collect(&data["auto_translation"], "", "\n"),
        "youdao" if data["basic"]["explains"].is_array() => {
            collect(&data["basic"]["explains"], "", "\n")
        }
        "lingva" => data["translation"]
            .as_str()
            .unwrap_or("")
            .replace("@@", "/"),
        _ => {
            let pointer = match p {
                "bing" => "/0/translations/0/text",
                "deepl" => "/result/texts/0/text",
                "deepl_cloud" => "/translations/0/text",
                "alibaba" => "/Data/Translated",
                "tencent" => "/Response/TargetText",
                "youdao" => "/translation/0",
                "niutrans" => "/tgt_text",
                "caiyun" => "/target/0",
                "yandex" => "/text/0",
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
    Ok(result)
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

#[cfg(test)]
mod tests;
