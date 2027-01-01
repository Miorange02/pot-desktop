use super::*;
use std::io::Write;
fn bundle(kind: &str, code: &str) -> Bundle {
    let meta = json!({"display":"demo","plugin_type":kind,"language":{"auto":"detect","zh_cn":"zh","en":"eng"},"needs":[{"key":"requestPath","display":"host"}]});
    let mut pack = zip::ZipWriter::new(Cursor::new(vec![]));
    pack.start_file("info.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    pack.write_all(meta.to_string().as_bytes()).unwrap();
    pack.start_file("main.js", zip::write::SimpleFileOptions::default())
        .unwrap();
    pack.write_all(code.as_bytes()).unwrap();
    Bundle::open(&pack.finish().unwrap().into_inner()).unwrap()
}
#[test]
fn read_and_execute_legacy_api() {
    let p = bundle(
        "translate",
        r#"async function translate(text,from,to,{config,utils}) {
        const res=await utils.tauriFetch(config.requestPath+"/words",{method:"POST",body:utils.http.Body.json({from,to,text})});
        return res.data.translated;
    }"#,
    );
    let args = p.arguments("Hi", "auto", "zh-Hans").unwrap();
    assert!(p.arguments("hi", "auto", "ko").is_err());
    let v = p
        .execute(
            args,
            json!({"requestPath":"https://example.org"}),
            "en",
            |req| {
                assert_eq!(req[0], "https://example.org/words");
                assert_eq!(
                    req[1]["body"]["payload"],
                    json!({"from":"detect","to":"zh","text":"Hi"})
                );
                Ok(json!({"ok":true,"data":{"translated":"你好"}}))
            },
            || false,
        )
        .unwrap();
    assert_eq!(text(&v).unwrap(), "你好");
}
#[test]
fn ocr_audio_and_collection() {
    let p = bundle(
        "recognize",
        "async function recognize(data,lang,opts){return lang+' '+data}",
    );
    let args = p.arguments("image", "zh-CN", "").unwrap();
    let out = p
        .execute(args, json!({}), "en", |_| unreachable!(), || false)
        .unwrap();
    assert_eq!(text(&out).unwrap(), "zh image");
    let p = bundle("tts", "function tts(){return new Uint8Array([20, 100, 4])}");
    let out = p
        .execute(
            p.arguments("Test", "en-GB", "").unwrap(),
            json!({}),
            "en",
            |_| unreachable!(),
            || false,
        )
        .unwrap();
    assert_eq!(audio(&out).unwrap(), [20, 100, 4]);
    assert_eq!(audio(&json!("FGQE")).unwrap(), [20, 100, 4]);
    let p = bundle(
        "collection",
        "async function collection(word,meaning){return word+meaning}",
    );
    assert_eq!(
        p.execute(
            p.arguments("Word", "", "字").unwrap(),
            json!({}),
            "en",
            |_| unreachable!(),
            || false
        )
        .unwrap(),
        "Word字"
    );
}
#[test]
fn isolated_context_validation_and_interrupts() {
    assert!(Bundle::open(b"not a plugin").is_err());
    assert!(!valid_id("plugin-../file"));
    let p=bundle("translate","function translate(){return [typeof window, typeof document,typeof fetch,typeof process,typeof require,typeof __TAURI_INTERNALS__]}");
    assert_eq!(
        p.execute(vec![], json!({}), "en", |_| unreachable!(), || false)
            .unwrap(),
        json!([
            "undefined",
            "undefined",
            "undefined",
            "undefined",
            "undefined",
            "undefined"
        ])
    );
    let p = bundle("translate", "function translate(){while(true){}}");
    let now = Instant::now();
    assert!(p
        .execute(
            vec![],
            json!({}),
            "en",
            |_| unreachable!(),
            move || now.elapsed() > Duration::from_millis(60)
        )
        .is_err());
    assert!(now.elapsed() < Duration::from_secs(2));
}
