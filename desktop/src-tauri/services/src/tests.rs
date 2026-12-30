use super::*;
const ID: &str = "custom-0dec6d76-3f67-41e7-a9db-5913836f6951";

#[test]
fn every_preset_builds_a_request_without_leaking_the_secret_in_its_url() {
    let client = Client::new();
    let list = CATALOG.as_object().unwrap();
    assert_eq!(list.len(), 29);
    for (id, spec) in list {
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
            "bing_dict" | "cambridge_dict" => continue, // HTML is extracted in the WebView
            "bing" => json!([{"translations":[{"text":"你好"}]}]),
            "google" => json!([[["你"], ["好"]]]),
            "deepl" => json!({"result":{"texts":[{"text":"你好"}]}}),
            "deepl_cloud" => json!({"translations":[{"text":"你好"}]}),
            "transmart" => json!({"auto_translation":["你好"]}),
            "yandex" => json!({"text":["你好"]}),
            "lingva" => json!({"translation":"你好"}),
            "ecdict" => json!({"explanations":[{"explains":["你好"]}]}),
            "responses" => json!({"output":[{"content":[{"type":"output_text","text":"你好"}]}]}),
            "chat" => json!({"choices":[{"message":{"content":"你好"}}]}),
            "gemini" => json!({"candidates":[{"content":{"parts":[{"text":"你好"}]}}]}),
            "claude" => json!({"content":[{"type":"text","text":"你好"}]}),
            "baidu" | "baidu_field" => json!({"trans_result":[{"dst":"你好"}]}),
            "alibaba" => json!({"Data":{"Translated":"你好"}}),
            "volcengine" => json!({"TranslationList":[{"Translation":"你好"}]}),
            "tencent" => json!({"Response":{"TargetText":"你好"}}),
            "youdao" => json!({"translation":["你好"]}),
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
fn language_and_size_rules() {
    assert_eq!(language("baidu", "ja"), "jp");
    assert_eq!(language("google", "zh-Hant"), "zh-TW");
    assert_eq!(language("youdao", "zh-Hans"), "zh-CHS");
    let client = Client::new();
    for text in [" ".to_owned(), "🦀".repeat(8001)] {
        assert!(build(&client, "bing", &Value::Null, "", &text, "auto", "en").is_err())
    }
}
