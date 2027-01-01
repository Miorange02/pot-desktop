// Live network check. Only the fixed samples below are sent, never user settings or credentials.
use pico_services::transport::{query, Query};
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;
async fn probe(client: &Client, id: &str, text: &str, site: &str) -> Result<String, String> {
    let cfg = json!({"site":site});
    let result = tokio::time::timeout(
        Duration::from_secs(12),
        query(
            client,
            Query {
                id,
                config: &cfg,
                key: "",
                text,
                source: "auto",
                target: "zh-Hans",
            },
            |_| Ok(()),
        ),
    )
    .await
    .map_err(|_| "timeout")??;
    if id.ends_with("_dict") {
        let marker = if id == "bing_dict" {
            "qdef"
        } else {
            "def-block"
        };
        return if result.contains(marker) {
            Ok("dictionary marker present; check rendered result".into())
        } else {
            Err("no dictionary entries".into())
        };
    }
    let result = if id == "local" {
        serde_json::from_str::<Value>(&result).unwrap()["meaning"]
            .as_str()
            .unwrap()
            .to_owned()
    } else {
        result
    };
    if !result
        .chars()
        .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
    {
        return Err("missing Chinese translation".into());
    }
    Ok(result.chars().take(72).collect())
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let all_sites = std::env::args().any(|arg| arg == "--all-sites");
    let client = pico_services::transport::client("system").unwrap();
    let catalog: Value = serde_json::from_str(include_str!("../catalog.json")).unwrap();
    let mut jobs = tokio::task::JoinSet::new();
    for (id, item) in catalog.as_object().unwrap() {
        if !pico_services::free(id) {
            continue;
        }
        let id = id.clone();
        let dict = item["group"] == "词典";
        let client = client.clone();
        jobs.spawn(async move {
            let mut failures = 0;
            let sites: &[(&str, &str)] = match (id.as_str(), all_sites) {
                ("bing_dict", true) => &[("", "cn.bing.com"), ("global", "www.bing.com")],
                ("google", true) => &[
                    ("", "translate.googleapis.com"),
                    ("web", "translate.google.com"),
                ],
                _ => &[("", "default")],
            };
            for &(site, host) in sites {
                for sample in ["hello", "Reading is a pleasure."] {
                    let result = probe(&client, &id, sample, site).await;
                    println!("{id} | {host} | {sample} | {result:?}");
                    if result.is_err() {
                        failures += 1
                    }
                    if dict {
                        break;
                    }
                }
            }
            failures
        });
    }
    let mut failed = 0;
    while let Some(n) = jobs.join_next().await {
        failed += n.unwrap()
    }
    if failed > 0 {
        eprintln!("{failed} checks did not yield a result");
        std::process::exit(1)
    }
}
