// Local smoke test for unmodified Pot .potext templates. All HTTP replies are fixtures.
use pico_services::plugin::{text, Bundle};
use serde_json::json;
fn main() {
    for file in std::env::args().skip(1) {
        let bundle = Bundle::open(&std::fs::read(&file).unwrap()).unwrap();
        let sample = if bundle.kind() == "recognize" {
            "AQID"
        } else {
            "hello"
        };
        let args = bundle.arguments(sample, "auto", "zh-Hans").unwrap();
        let response=bundle.execute(args,json!({"requestPath":"https://demo.example","apikey":"placeholder","engine":"1"}),"en",|v|{
            println!("HTTP fixture for {} {}",v[1]["method"], v[0]);
            Ok(json!({"ok":true,"data":{"translation":"你好","results":[{"text":"hello","translations":[[{"text":"你好"}]]}],"ParsedResults":[{"ParsedText":"你好"}],"result":{"ParsedResults":[{"ParsedText":"你好"}]}}}))
        },||false);
        let result = response.and_then(|v| text(&v));
        println!("{}: {:?}", bundle.manifest["name"], result);
        assert!(result.unwrap().contains("你好"));
    }
}
