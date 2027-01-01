// Exercise the same HTTP code path as the Windows reader without external credentials.
use flate2::{write::GzEncoder, Compression};
use pico_services::transport::{client, query, Query};
use serde_json::json;
use std::io::Write;
mod support;
const ID: &str = "custom-0dec6d76-3f67-41e7-a9db-5913836f6951";
fn serve_once(
    status: &'static str,
    media: &'static str,
    body: &str,
    gzip: bool,
) -> (String, std::thread::JoinHandle<String>) {
    let data = if gzip {
        let mut writer = GzEncoder::new(Vec::new(), Compression::fast());
        writer.write_all(body.as_bytes()).unwrap();
        writer.finish().unwrap()
    } else {
        body.as_bytes().to_vec()
    };
    support::serve_bytes(status, media, data, gzip)
}
#[tokio::test]
async fn json_and_stream_through_real_http() {
    let client = client("system").unwrap();
    for stream in [false, true] {
        let (media, body) = if stream {
            (
                "text/event-stream",
                "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\ndata: [DONE]\n\n",
            )
        } else {
            (
                "application/json",
                r#"{"choices":[{"message":{"content":"你好"}}]}"#,
            )
        };
        let (url, h) = serve_once("200 OK", media, body, true);
        let cfg = json!({"model":"test","protocol":"chat","stream":stream,"url":url});
        let mut reply = String::new();
        let output = query(
            &client,
            Query {
                id: ID,
                config: &cfg,
                key: "dummy",
                text: "hello",
                source: "en",
                target: "zh-Hans",
            },
            |s| {
                reply.push_str(s);
                Ok(())
            },
        )
        .await
        .unwrap();
        assert_eq!(output, "你好");
        assert_eq!(reply, if stream { "你好" } else { "" });
        let request = h.join().unwrap();
        assert!(request.contains("POST /test HTTP/1.1"));
        assert!(request.contains("hello"));
    }
}
#[tokio::test]
async fn errors_reject_verification_pages_truncated_streams_and_oversize() {
    let client = client("system").unwrap();
    let large = " ".repeat(2097153);
    for (status, media, body) in [
        ("403 Forbidden", "application/json", "private"),
        ("429 Too Many Requests", "text/html", "private"),
        ("200 OK", "text/html", "<title>private</title>"),
        ("200 OK", "application/json", "{\"unrelated\":\"private\"}"),
        (
            "200 OK",
            "text/event-stream",
            "data: {\"choices\":[{\"delta\":{\"content\":\"private\"}}]}\n\n",
        ),
        ("200 OK", "application/json", &large),
    ] {
        let (url, h) = serve_once(status, media, body, true);
        let err = query(
            &client,
            Query {
                id: ID,
                config: &json!({"model":"test","protocol":"chat","url":url}),
                key: "dummy",
                text: "hello",
                source: "auto",
                target: "zh-Hans",
            },
            |_| Ok(()),
        )
        .await
        .unwrap_err();
        assert!(!err.contains("private") && !err.contains("dummy"));
        h.join().unwrap();
    }
}

#[tokio::test]
async fn deepl_gateway_receives_native_auth_and_json() {
    let client = client("direct").unwrap();
    let (url, server) = serve_once(
        "200 OK",
        "application/json",
        r#"{"translations":[{"text":"你好"}]}"#,
        false,
    );
    let result = query(
        &client,
        Query {
            id: "deepl_cloud",
            config: &json!({"url":url}),
            key: "fixture:fx",
            source: "auto",
            target: "zh-Hans",
            text: "hello",
        },
        |_| Ok(()),
    )
    .await
    .unwrap();
    let request = server.join().unwrap();
    let (headers, body) = request.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("POST /test HTTP/1.1"));
    assert!(headers
        .to_lowercase()
        .contains("authorization: deepl-auth-key fixture:fx"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body).unwrap(),
        json!({"text":["hello"],"target_lang":"ZH-HANS"})
    );
    assert_eq!(result, "你好");
}

#[tokio::test]
async fn misleading_content_type_does_not_decide_whether_a_body_is_html() {
    let client = client("direct").unwrap();
    for (media, body, expected) in [
        (
            "text/html; charset=utf-8",
            " \n{\"result\":\"你好\"}",
            "你好",
        ),
        ("text/html", " [\"你好\"]", "你好"),
        ("application/json", " \n<html>private</html>", "网页"),
        ("text/html", "invalid", "JSON"),
    ] {
        let (url, server) = serve_once("200 OK", media, body, false);
        let pointer = if body.trim().starts_with('[') {
            "/0"
        } else {
            "/result"
        };
        let config =
            json!({"url":url,"protocol":"json","pointer":pointer,"body":r#"{"text":"{text}"}"#});
        let result = query(
            &client,
            Query {
                id: ID,
                config: &config,
                key: "",
                text: "hello",
                source: "auto",
                target: "zh-Hans",
            },
            |_| Ok(()),
        )
        .await;
        server.join().unwrap();
        if expected == "你好" {
            assert_eq!(result.unwrap(), expected)
        } else {
            assert!(result.unwrap_err().contains(expected))
        }
    }
}
