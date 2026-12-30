// Sign the exact payload transmitted to each provider. Keys stay in the native process.
use base64::{engine::general_purpose::STANDARD, Engine};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use time::{macros::format_description, OffsetDateTime};

fn sha(s: &str) -> String {
    hex(&Sha256::digest(s))
}
fn signature(key: &str, components: &[&str]) -> String {
    let mut data = key.as_bytes().to_vec();
    for part in components {
        let mut mac = Hmac::<Sha256>::new_from_slice(&data).expect("HMAC key");
        mac.update(part.as_bytes());
        data = mac.finalize().into_bytes().to_vec();
    }
    data.iter().map(|v| format!("{v:02x}")).collect()
}
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn truncate(text: &str) -> String {
    let units: Vec<_> = text.encode_utf16().collect();
    if units.len() <= 20 {
        return text.to_owned();
    }
    format!(
        "{}{}{}",
        String::from_utf16_lossy(&units[..10]),
        units.len(),
        String::from_utf16_lossy(&units[units.len() - 10..])
    )
}
pub(super) fn build(
    client: &Client,
    p: &str,
    c: &Value,
    key: &str,
    text: &str,
    from: &str,
    to: &str,
) -> Result<RequestBuilder, String> {
    let app = c["app"].as_str().unwrap_or("").trim();
    if app.is_empty() {
        return Err("缺少应用 ID".into());
    }
    let salt = uuid::Uuid::new_v4().simple().to_string();
    let now = OffsetDateTime::now_utc();
    let ts = now.unix_timestamp().to_string();
    let date = now.date().to_string();
    let iso = now
        .format(format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]Z"
        ))
        .unwrap();
    let request = match p {
        "baidu" | "baidu_field" => {
            let field = if p == "baidu_field" {
                c["domain"].as_str().unwrap_or("it")
            } else {
                ""
            };
            let action = if field.is_empty() {
                "translate"
            } else {
                "fieldtranslate"
            };
            let sign = hex(&md5::Md5::digest(format!("{app}{text}{salt}{field}{key}")));
            let req = client.post(format!(
                "https://fanyi-api.baidu.com/api/trans/vip/{action}"
            ));
            let mut fields = vec![
                ("q", text),
                ("from", from),
                ("to", to),
                ("appid", app),
                ("salt", &salt),
                ("sign", &sign),
            ];
            if !field.is_empty() {
                fields.push(("domain", field));
            }
            req.form(&fields)
        }
        "youdao" => {
            let input = truncate(text);
            let sign = sha(&format!("{app}{input}{salt}{ts}{key}"));
            client.post("https://openapi.youdao.com/api").form(&[
                ("q", text),
                ("from", from),
                ("to", to),
                ("appKey", app),
                ("salt", &salt),
                ("sign", &sign),
                ("signType", "v3"),
                ("curtime", &ts),
            ])
        }
        "alibaba" => {
            let form = [
                ("AccessKeyId", app),
                ("Action", "TranslateGeneral"),
                ("Format", "JSON"),
                ("FormatType", "text"),
                ("Scene", "general"),
                ("SignatureMethod", "HMAC-SHA1"),
                ("SignatureNonce", &salt),
                ("SignatureVersion", "1.0"),
                ("SourceLanguage", from),
                ("SourceText", text),
                ("TargetLanguage", to),
                ("Timestamp", &iso),
                ("Version", "2018-10-12"),
            ];
            let params = form
                .iter()
                .map(|(k, v)| format!("{k}={}", encode(v)))
                .collect::<Vec<_>>()
                .join("&");
            let mut mac =
                Hmac::<sha1::Sha1>::new_from_slice(format!("{key}&").as_bytes()).expect("HMAC key");
            mac.update(format!("POST&%2F&{}", encode(&params)).as_bytes());
            let sign = encode(&STANDARD.encode(mac.finalize().into_bytes()));
            client
                .post("https://mt.cn-hangzhou.aliyuncs.com/")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(format!("{params}&Signature={sign}"))
        }
        "tencent" => {
            let host = "tmt.tencentcloudapi.com";
            let body =
                json!({"SourceText":text,"Source":from,"Target":to,"ProjectId":0}).to_string();
            let headers = "content-type;host";
            let canonical = format!(
                "POST\n/\n\ncontent-type:application/json\nhost:{host}\n\n{headers}\n{}",
                sha(&body)
            );
            let scope = format!("{date}/tmt/tc3_request");
            let string = format!("TC3-HMAC-SHA256\n{ts}\n{scope}\n{}", sha(&canonical));
            let sig = signature(
                &format!("TC3{key}"),
                &[&date, "tmt", "tc3_request", &string],
            );
            client
                .post(format!("https://{host}/"))
                .header("content-type", "application/json")
                .header("X-TC-Action", "TextTranslate")
                .header("X-TC-Region", "ap-beijing")
                .header("X-TC-Version", "2018-03-21")
                .header("X-TC-Timestamp", ts)
                .header("Authorization", format!("TC3-HMAC-SHA256 Credential={app}/{scope}, SignedHeaders={headers}, Signature={sig}"))
                .body(body)
        }
        "volcengine" => {
            let host = "open.volcengineapi.com";
            let query = "Action=TranslateText&Version=2020-06-01";
            let mut payload = json!({"TargetLanguage":to,"TextList":[text]});
            if from != "auto" {
                payload["SourceLanguage"] = json!(from);
            }
            let body = payload.to_string();
            let hash = sha(&body);
            let stamp = iso.replace(['-', ':'], "");
            let day = &stamp[..8];
            let headers = "content-type;host;x-content-sha256;x-date";
            let canonical = format!("POST\n/\n{query}\ncontent-type:application/json\nhost:{host}\nx-content-sha256:{hash}\nx-date:{stamp}\n\n{headers}\n{hash}");
            let scope = format!("{day}/cn-north-1/translate/request");
            let string = format!("HMAC-SHA256\n{stamp}\n{scope}\n{}", sha(&canonical));
            let sig = signature(key, &[day, "cn-north-1", "translate", "request", &string]);
            client
                .post(format!("https://{host}/?{query}"))
                .header("content-type", "application/json")
                .header("X-Date", stamp)
                .header("X-Content-Sha256", hash)
                .header("Authorization", format!("HMAC-SHA256 Credential={app}/{scope}, SignedHeaders={headers}, Signature={sig}"))
                .body(body)
        }
        _ => return Err("未知签名类型".into()),
    };
    Ok(request)
}
fn hex(data: &[u8]) -> String {
    data.iter().map(|v| format!("{v:02x}")).collect()
}
