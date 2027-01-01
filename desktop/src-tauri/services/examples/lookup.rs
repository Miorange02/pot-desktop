// Optional local dictionary fixtures for the WebView UI tests. No HTTP client.
fn main() {
    let mut entries = serde_json::Map::new();
    for word in std::env::args().skip(1) {
        if let Ok(value) = pico_services::local::lookup(&word) {
            entries.insert(word, value);
        }
    }
    println!("{}", serde_json::Value::Object(entries));
}
