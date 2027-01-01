use crate::{endpoint, transport::network_error};
use reqwest::{Client, RequestBuilder, Url};
use serde_json::{json, Value};
use std::time::Duration;

pub fn origin(s: &str) -> Result<String, String> {
    if s.is_empty() {
        return Ok(String::new());
    }
    let url = endpoint(s)?;
    if url.path() != "/" {
        return Err("请填写允许访问的站点根地址，不含路径".into());
    }
    Ok(url.origin().ascii_serialization())
}
fn build(client: &Client, allowed: &str, payload: &Value) -> Result<RequestBuilder, String> {
    let url = Url::parse(payload[0].as_str().unwrap_or("")).map_err(|_| "插件请求地址无效")?;
    if allowed.is_empty()
        || url.origin().ascii_serialization() != origin(allowed)?
        || url.password().is_some()
        || !url.username().is_empty()
        || url.fragment().is_some()
    {
        return Err("该站点未授权，请核对插件设置中的允许站点".into());
    }
    let opts = &payload[1];
    let mut req = match opts["method"]
        .as_str()
        .unwrap_or("GET")
        .to_ascii_uppercase()
        .as_str()
    {
        "GET" => client.get(url),
        "POST" => client.post(url),
        _ => return Err("仅允许插件使用 GET 或 POST".into()),
    }
    .timeout(Duration::from_secs(8));
    if let Some(query) = opts["query"].as_object() {
        req = req.query(query)
    }
    if let Some(headers) = opts["headers"].as_object().or(opts["header"].as_object()) {
        for (k, v) in headers {
            if matches!(
                k.to_ascii_lowercase().as_str(),
                "host"
                    | "content-length"
                    | "cookie"
                    | "transfer-encoding"
                    | "proxy-authorization"
                    | "connection"
                    | "upgrade"
            ) {
                return Err("不支持插件指定此请求头".into());
            }
            if let Some(s) = v.as_str() {
                req = req.header(k.as_str(), s)
            }
        }
    }
    let body = &opts["body"];
    if !body.is_null() {
        req = match body["type"].as_str().unwrap_or("") {
            "Json" | "JSON" => req.json(&body["payload"]),
            "Form" => req.form(&body["payload"]),
            "Text" => req.body(body["payload"].as_str().unwrap_or("").to_owned()),
            "Bytes" => req.body(super::audio(&body["payload"])?),
            _ if body.is_string() => req.body(body.as_str().unwrap().to_owned()),
            _ => return Err("插件请求体格式不支持".into()),
        }
    }
    Ok(req)
}
pub async fn fetch(client: &Client, allowed: &str, payload: Value) -> Result<Value, String> {
    let mut response = build(client, allowed, &payload)?
        .send()
        .await
        .map_err(network_error)?;
    let status = response.status();
    if status.is_redirection() {
        return Err("插件不能跟随网页跳转".into());
    }
    let kind = payload[1]["responseType"].as_u64().unwrap_or(1);
    let mut bytes = Vec::new();
    while let Some(part) = response.chunk().await.map_err(network_error)? {
        if bytes.len() + part.len() > 1024 * 1024 {
            return Err("插件响应超过 1 MB".into());
        }
        bytes.extend_from_slice(&part)
    }
    let data = match kind {
        3 => json!(bytes),
        2 => json!(String::from_utf8_lossy(&bytes)),
        _ => serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes))),
    };
    Ok(json!({"ok":status.is_success(),"status":status.as_u16(),"data":data,"headers":{}}))
}

#[test]
fn origin_is_checked_before_sending() {
    let client = Client::new();
    for candidate in [
        "https://outside.example",
        "http://example.org/x",
        "https://example.org:3000",
        "https://example.org@outside.example",
        "https://example.org.evil/",
    ] {
        assert!(build(&client, "https://example.org", &json!([candidate, {}])).is_err());
    }
    assert!(origin("http://example.org").is_err());
    assert!(origin("https://example.org/endpoint").is_err());
    assert!(build(&client, "", &json!(["https://example.org", {}])).is_err());
    let req=build(&client,"https://example.org",&json!(["https://example.org/api",{"query":{"word":"hi + 世界"},"method":"POST","body":{"type":"Form","payload":{"test":"ok"}}}])).unwrap().build().unwrap();
    assert_eq!(req.url().query_pairs().next().unwrap().1, "hi + 世界");
    assert_eq!(req.body().unwrap().as_bytes().unwrap(), b"test=ok");
}
