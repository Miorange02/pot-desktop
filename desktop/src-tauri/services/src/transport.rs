// The desktop app, service diagnostics and the CLI probe all use the same HTTP path.
use crate::{build, local, parse, TranslationStream};
use reqwest::{Client, StatusCode, Url};
use serde_json::Value;
use std::{error::Error, time::Duration};

pub fn client(proxy: &str) -> Result<Client, String> {
    let mut builder = Client::builder()
        .user_agent("pico/0.9")
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(7))
        .read_timeout(Duration::from_secs(25))
        .pool_idle_timeout(Duration::from_secs(40));
    match proxy {
        "" | "system" => {}
        "direct" => builder = builder.no_proxy(),
        _ => {
            let url = Url::parse(proxy).map_err(|_| "请填写完整代理地址")?;
            if !matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h")
                || url.host_str().is_none()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
                || !matches!(url.path(), "" | "/")
            {
                return Err("代理地址仅支持 HTTP、HTTPS 或 SOCKS5 的主机与端口".into());
            }
            let proxy = reqwest::Proxy::all(proxy)
                .map_err(|_| "代理格式错误")?
                .no_proxy(reqwest::NoProxy::from_string("localhost,127.0.0.1,::1"));
            builder = builder.proxy(proxy);
        }
    }
    builder.build().map_err(|_| "无法初始化网络服务".into())
}

pub fn network_error(error: reqwest::Error) -> String {
    let mut cause = error.source();
    let mut detail = String::new();
    while let Some(err) = cause {
        detail.push_str(&err.to_string().to_lowercase());
        cause = err.source()
    }
    let reason = if error.is_timeout() {
        "连接超时，请检查网络或代理"
    } else if detail.contains("tunnel") || detail.contains("proxy") {
        "代理未能连接此站点，请检查代理及放行规则"
    } else if detail.contains("certificate") || detail.contains("tls") {
        "证书验证失败，请检查系统时间和网络"
    } else if detail.contains("dns") || detail.contains("resolve") {
        "无法解析服务域名"
    } else if error.is_connect() {
        "无法连接服务，请检查网络或代理"
    } else {
        "网络响应中断，请重试"
    };
    reason.into()
}
pub fn status_error(status: StatusCode) -> String {
    let msg = match status.as_u16() {
        400 | 422 => "请求参数不受支持，请检查语种和模型",
        401 => "密钥无效或已过期",
        403 => "站点或代理拒绝访问",
        404 => "未找到词条或接口地址已变更",
        407 => "代理需要身份验证",
        413 | 414 => "原文过长，请缩短选区",
        429 => "请求过于频繁或额度不足，稍后再试",
        500..=599 => "服务暂时不可用",
        300..=399 => "服务要求跳转，请检查站点设置",
        _ => "请求失败",
    };
    format!("{msg} · HTTP {}", status.as_u16())
}
fn redirect(id: &str, previous: &Url, location: &str) -> Option<Url> {
    let next = previous.join(location).ok()?;
    if next.scheme() != "https"
        || !next.username().is_empty()
        || next.password().is_some()
        || next.port().is_some()
    {
        return None;
    }
    let host = next.host_str()?;
    match id {
        "bing_dict"
            if matches!(host, "www.bing.com" | "cn.bing.com")
                && next.path().starts_with("/dict/") =>
        {
            Some(next)
        }
        "cambridge_dict" if host == "dictionary.cambridge.org" => Some(next),
        _ => None,
    }
}
/// The six text fields have distinct roles. Keep them named at every call site.
pub struct Query<'a> {
    pub id: &'a str,
    pub config: &'a Value,
    pub key: &'a str,
    pub text: &'a str,
    pub source: &'a str,
    pub target: &'a str,
}
pub async fn query(
    client: &Client,
    request: Query<'_>,
    mut progress: impl FnMut(&str) -> Result<(), String>,
) -> Result<String, String> {
    let Query {
        id,
        config: c,
        key,
        text,
        source,
        target,
    } = request;
    if id == "local" {
        return local::lookup(text).map(|v| v.to_string());
    }
    let req = build(client, id, c, key, text, source, target)?;
    let html = matches!(id, "cambridge_dict" | "bing_dict");
    let req = if html {
        req.header("accept", "text/html,application/xhtml+xml")
    } else {
        req
    };
    let mut response = req.send().await.map_err(network_error)?;
    for _ in 0..3 {
        if !response.status().is_redirection() {
            break;
        }
        let url = response
            .headers()
            .get("location")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| redirect(id, response.url(), s))
            .ok_or_else(|| status_error(response.status()))?;
        let request = client.get(url);
        response = request.send().await.map_err(network_error)?;
    }
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|t| t.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let streaming = content_type.starts_with("text/event-stream");
    let mut stream = TranslationStream::default();
    let mut total = 0;
    let mut bytes = vec![];
    while let Some(part) = response.chunk().await.map_err(network_error)? {
        total += part.len();
        if total > 2 * 1024 * 1024 {
            return Err("服务响应过大".into());
        }
        if streaming {
            let delta = stream.push(&part)?;
            if !delta.is_empty() {
                progress(delta)?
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
        return String::from_utf8(bytes).map_err(|_| "词典网页编码异常".into());
    }
    decode_json(id, c, &bytes)
}

fn decode_json(id: &str, c: &Value, bytes: &[u8]) -> Result<String, String> {
    // Some translation APIs label JSON as text/html. Inspect the body instead.
    let body = bytes.trim_ascii();
    let body = body
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(body)
        .trim_ascii();
    if body.starts_with(b"<") {
        return Err("服务返回网页或验证页，未取得译文".into());
    }
    let data = serde_json::from_slice(body).map_err(|_| "服务未返回可解析的 JSON")?;
    parse(id, c, &data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_objects_and_arrays_are_classified_by_body() {
        for (id, body) in [
            ("baidu", r#"{"trans_result":[{"dst":"你好"}]}"#),
            ("youdao", r#"{"translation":["你好"]}"#),
            ("bing", r#"[{"translations":[{"text":"你好"}]}]"#),
        ] {
            let padded = format!(" \u{feff}\r\n {body} \t");
            assert_eq!(
                decode_json(id, &Value::Null, padded.as_bytes()).unwrap(),
                "你好"
            );
        }
        for body in ["", "   ", "private", "{bad", "[bad", "error <html>"] {
            let error = decode_json("niutrans", &Value::Null, body.as_bytes()).unwrap_err();
            assert!(error.contains("JSON") && !error.contains("网页"));
        }
        assert!(
            decode_json("bing", &Value::Null, b"\xef\xbb\xbf \n<!DOCTYPE html>")
                .unwrap_err()
                .contains("网页")
        );
    }

    #[test]
    fn niutrans_checks_body_and_never_displays_raw_failures() {
        let read = |data: &str| decode_json("niutrans", &Value::Null, data.as_bytes());
        assert_eq!(read(r#"{"tgt_text":"你好"}"#).unwrap(), "你好");
        for code in ["123", r#""123""#] {
            let err =
                read(&format!(r#"{{"error_code":{code},"error_msg":"private"}}"#)).unwrap_err();
            assert!(err.contains("123") && !err.contains("private"));
        }
        assert!(read("<html>private</html>").unwrap_err().contains("网页"));
    }
    #[test]
    fn only_follow_dictionary_redirects_to_expected_hosts() {
        let u = Url::parse("https://cn.bing.com/dict/search?q=hello").unwrap();
        assert!(redirect("bing_dict", &u, "https://www.bing.com/dict/search?q=hello").is_some());
        for link in [
            "https://evil.example/dict/",
            "http://cn.bing.com/dict/",
            "/login",
            "//cn.bing.com:444/dict/",
        ] {
            assert!(redirect("bing_dict", &u, link).is_none());
        }
        assert!(redirect("openai", &u, "/dict/search").is_none());
    }
    #[test]
    fn proxy_validation() {
        for s in [
            "system",
            "direct",
            "http://127.0.0.1:7890",
            "socks5h://localhost:1080",
        ] {
            assert!(client(s).is_ok(), "{s}")
        }
        for s in [
            "file:///tmp/test",
            "http://a:b@localhost:7890",
            "https://example.org/test",
        ] {
            assert!(client(s).is_err())
        }
    }
}
