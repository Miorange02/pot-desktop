use super::*;
const ID: &str = "custom-0dec6d76-3f67-41e7-a9db-5913836f6951";

#[test]
fn every_preset_builds_a_request_without_leaking_the_secret_in_its_url() {
    let client = Client::new();
    let list = CATALOG.as_object().unwrap();
    assert_eq!(list.len(), 26);
    for (id, spec) in list {
        if id == "local" {
            continue;
        }
        let cfg = json!({"app":"example","domain":"it"});
        let key = if free(id) { "" } else { "test-secret" };
        let req = build(&client, id, &cfg, key, "hello", "auto", "zh-Hans")
            .unwrap_or_else(|e| panic!("{id}: {e}"))
            .build()
            .unwrap();
        assert_eq!(req.url().scheme(), "https", "{id}");
        assert!(!req.url().as_str().contains("test-secret"), "{id}");
        assert!(!req.url().as_str().contains("{model}"));
        if !free(id) {
            assert!(
                build(&client, id, &cfg, "", "hello", "auto", "zh-Hans").is_err(),
                "{id}"
            );
        }
        if spec["group"] == "词典" {
            assert!(build(&client, id, &cfg, key, &"x".repeat(101), "auto", "zh-Hans").is_err());
        }
    }
}

#[test]
fn parses_every_json_response() {
    for id in CATALOG.as_object().unwrap().keys() {
        let cfg = json!({});
        let fixture = match protocol(id, &cfg) {
            "local" | "bing_dict" | "cambridge_dict" => continue, // tested independently
            "bing" => json!([{"translations":[{"text":"你好"}]}]),
            "google" => json!([[["你"], ["好"]]]),
            "deepl_cloud" => json!({"translations":[{"text":"你好"}]}),
            "responses" => json!({"output":[{"content":[{"type":"output_text","text":"你好"}]}]}),
            "chat" => json!({"choices":[{"message":{"content":"你好"}}]}),
            "gemini" => json!({"candidates":[{"content":{"parts":[{"text":"你好"}]}}]}),
            "claude" => json!({"content":[{"type":"text","text":"你好"}]}),
            "baidu" | "baidu_field" => json!({"trans_result":[{"dst":"你好"}]}),
            "alibaba" => json!({"Data":{"Translated":"你好"}}),
            "volcengine" => json!({"TranslationList":[{"Translation":"你好"}]}),
            "tencent" => json!({"Response":{"TargetText":"你好"}}),
            "youdao" => json!({"translation":["你好"]}),
            "yandex" => json!({"text":["你好"]}),
            "niutrans" => json!({"tgt_text":"你好"}),
            "caiyun" => json!({"target":["你好"]}),
            other => panic!("missing fixture {other}"),
        };
        assert_eq!(parse(id, &cfg, &fixture).unwrap().trim(), "你好", "{id}");
        assert!(
            parse(id, &cfg, &json!({"error":"bad key"})).is_err(),
            "{id}"
        );
    }
}

#[test]
fn custom_json_interpolates_strings_without_changing_structure() {
    let cfg = json!({"protocol":"json","url":"http://127.0.0.1:4000/translate","auth":"x-api-key","pointer":"/data/0/translation","body":r#"{"messages":[{"text":"{text}"}],"target":"{target}"}"#});
    let text = "hello \"world\" \n{target}";
    let req = build(&Client::new(), ID, &cfg, "dummy", text, "auto", "zh-Hans")
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(req.headers()["x-api-key"], "dummy");
    let data: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
    assert_eq!(data, json!({"messages":[{"text":text}],"target":"zh-Hans"}));
    assert_eq!(
        parse(ID, &cfg, &json!({"data":[{"translation":"ok"}]})).unwrap(),
        "ok"
    );
}
#[test]
fn rejects_untrusted_urls_and_cannot_redirect_builtin_keys() {
    let client = Client::new();
    for url in [
        "http://remote.test",
        "https://example.org?key=abc",
        "https://a:b@host.test",
        "file:///notes",
    ] {
        let cfg = json!({"protocol":"chat","url":url,"model":"demo"});
        assert!(build(&client, ID, &cfg, "dummy", "test", "en", "fr").is_err());
        let req = build(&client, "openai", &cfg, "dummy", "test", "en", "fr")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(req.url().host_str(), Some("api.openai.com"));
    }
}
#[test]
fn yandex_uses_saladict_form_and_automatic_direction() {
    let r = build(
        &Client::new(),
        "yandex",
        &Value::Null,
        "",
        "a & b",
        "auto",
        "zh-Hant",
    )
    .unwrap()
    .build()
    .unwrap();
    assert!(r.url().as_str().ends_with("-0-0&srv=android"));
    assert_eq!(
        r.body().unwrap().as_bytes().unwrap(),
        b"source_lang=&target_lang=zh&text=a+%26+b"
    );
    assert_eq!(language("niutrans", "zh-Hant"), "cht");
}
#[test]
fn language_and_size_rules() {
    assert_eq!(language("baidu", "ja"), "jp");
    assert_eq!(language("google", "zh-Hant"), "zh-TW");
    assert_eq!(language("youdao", "zh-Hans"), "zh-CHS");
    let client = Client::new();
    for text in [" ".to_owned(), "🦀".repeat(8001)] {
        assert!(build(&client, "bing", &Value::Null, "", &text, "auto", "en").is_err())
    }
}
#[test]
fn google_accepts_both_response_dialects_and_escapes_long_text() {
    let client = Client::new();
    let cfg = json!({});
    let req = build(&client, "google", &cfg, "", "a & b?", "auto", "zh-Hans")
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(req.url().host_str(), Some("translate.googleapis.com"));
    assert!(req
        .url()
        .query_pairs()
        .any(|(k, v)| k == "client" && v == "at"));
    assert!(req
        .url()
        .query_pairs()
        .any(|(k, v)| k == "q" && v == "a & b?"));
    let req = build(
        &client,
        "google",
        &json!({"site":"web"}),
        "",
        &"语".repeat(1800),
        "zh-Hans",
        "en",
    )
    .unwrap()
    .build()
    .unwrap();
    assert_eq!(req.url().host_str(), Some("translate.google.com"));
    assert_eq!(req.method(), "POST");
    assert!(!req.url().query_pairs().any(|(k, _)| k == "q"));
    assert_eq!(
        parse(
            "google",
            &cfg,
            &json!({"sentences":[{"trans":"你好，"},{"trans":"世界。"},{"src_translit":"hello"}]})
        )
        .unwrap(),
        "你好，世界。"
    );
    assert!(parse("google", &cfg, &json!({"error":{"code":429}})).is_err());
}

#[test]
fn optional_temperature_and_service_sites() {
    let client = Client::new();
    let req = |p: &str, c: &Value| {
        build(&client, p, c, "test", "hello", "auto", "zh-Hans")
            .and_then(|r| r.build().map_err(|e| e.to_string()))
    };
    for id in ["openai", "openai_cloud", "claude_cloud", "geminipro"] {
        for c in [json!({}), json!({"temperature":0.2})] {
            let request = req(id, &c).unwrap();
            let data: Value =
                serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
            let got = if id == "geminipro" {
                &data["generationConfig"]["temperature"]
            } else {
                &data["temperature"]
            };
            assert_eq!(got, &c["temperature"], "{id}");
        }
    }
    assert!(req("claude_cloud", &json!({"temperature":1.5})).is_err());
    assert_eq!(
        req("google", &json!({})).unwrap().url().host_str(),
        Some("translate.googleapis.com")
    );
    assert_eq!(
        req("google", &json!({"site":"web"}))
            .unwrap()
            .url()
            .host_str(),
        Some("translate.google.com")
    );
    assert_eq!(
        req("bing_dict", &json!({"site":"global"}))
            .unwrap()
            .url()
            .host_str(),
        Some("www.bing.com")
    );
    let q = "hello\n世界 ? + ".repeat(200);
    let r = build(&client, "google", &json!({}), "", &q, "auto", "zh-Hans")
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(r.method(), reqwest::Method::POST);
    assert!(r
        .url()
        .query_pairs()
        .any(|(k, v)| k == "client" && v == "at"));
    assert!(r.url().query().unwrap().contains("tl=zh-CN"));
    assert!(std::str::from_utf8(r.body().unwrap().as_bytes().unwrap())
        .unwrap()
        .contains("hello%0A"));
    assert_eq!(
        parse(
            "google",
            &json!({}),
            &json!({"sentences":[{"trans":"你"},{"trans":"好"}]})
        )
        .unwrap(),
        "你好"
    );
}

#[test]
fn deepl_api_official_and_custom_targets() {
    for (url, key, expected) in [
        ("", "test:fx", "https://api-free.deepl.com/v2/translate"),
        ("", "test", "https://api.deepl.com/v2/translate"),
        (
            "https://gateway.example",
            "test:fx",
            "https://gateway.example/v2/translate",
        ),
        (
            "https://gateway.example/v2/",
            "test",
            "https://gateway.example/v2/translate",
        ),
        (
            "https://gateway.example/proxy/v2/translate",
            "test",
            "https://gateway.example/proxy/v2/translate",
        ),
    ] {
        assert_eq!(
            deepl_endpoint(&json!({"url":url}), key).unwrap().as_str(),
            expected
        );
    }
    for url in [
        "http://remote.test",
        "https://test.example/?secret=1",
        "https://a:b@host.test",
        "file:///a",
        "https://gateway.example/#frag",
    ] {
        assert!(deepl_endpoint(&json!({"url":url}), "test").is_err());
    }
}
