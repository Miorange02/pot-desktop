// Two published templates construct a valid HTTP request but read a loop index as a
// result object. Parse that same successful response for just those script revisions.
// A different script never receives this workaround.
use serde_json::Value;
pub fn response(source_hash: &str, response: &Value) -> Option<Value> {
    if response["ok"] != true {
        return None;
    }
    let data = &response["data"];
    let mut entries = Vec::new();
    match source_hash {
        // pot-app-recognize-plugin-template 4a95bc4
        "vfY9SI1mME1G2g65UOJWwXq+C8eW5zFo1KqPlpGXmw4=" => {
            let data = data.get("result").unwrap_or(data);
            if data["IsErroredOnProcessing"] == true {
                return None;
            }
            for result in data["ParsedResults"].as_array()? {
                if let Some(s) = result["ParsedText"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                {
                    entries.push(s.to_owned());
                }
            }
        }
        // pot-app-translate-plugin-tatoeba 0864ca6
        "Y+uK8e0sN5f7bdC0uwWL/1tQGbPaemsAy/wgmvMTeCk=" => {
            for result in data["results"].as_array()?.iter().take(20) {
                let Some(source) = result["text"].as_str() else {
                    continue;
                };
                let translated = result["translations"]
                    .as_array()?
                    .iter()
                    .flat_map(|g| {
                        g.as_array()
                            .map_or(std::slice::from_ref(g), |a| a.as_slice())
                    })
                    .filter_map(|v| v["text"].as_str())
                    .take(2)
                    .collect::<Vec<_>>();
                if !translated.is_empty() {
                    entries.push(format!("{source}\n{}", translated.join("\n")))
                }
            }
        }
        _ => {}
    }
    (!entries.is_empty()).then(|| Value::String(entries.join("\n")))
}
