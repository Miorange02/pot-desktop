// Read two named ZIP members directly. No archive entry is ever extracted on disk.
use base64::{engine::general_purpose::STANDARD, Engine};
use rquickjs::{Context, Function, Promise, Runtime};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    cell::{Cell, RefCell},
    io::{Cursor, Read},
    rc::Rc,
    time::{Duration, Instant},
};
use zip::ZipArchive;
pub const MAX_BUNDLE: usize = 1024 * 1024;
pub struct Bundle {
    pub manifest: Value,
    pub digest: String,
    source: String,
}
pub fn valid_id(id: &str) -> bool {
    id.strip_prefix("plugin-")
        .is_some_and(|x| x.len() == 32 && x.bytes().all(|c| c.is_ascii_hexdigit()))
}
fn read(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str, max: u64) -> Result<String, String> {
    let file = archive
        .by_name(name)
        .map_err(|_| format!("插件缺少 {name}"))?;
    if file.size() > max || !file.is_file() {
        return Err(format!("插件 {name} 过大或无效"));
    }
    let mut data = String::new();
    file.take(max + 1)
        .read_to_string(&mut data)
        .map_err(|_| format!("无法读取 {name}"))?;
    if data.len() as u64 > max {
        return Err("插件内容过大".into());
    }
    Ok(data.trim_start_matches('\u{feff}').to_owned())
}
impl Bundle {
    pub fn open(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BUNDLE {
            return Err("轻量插件包限 1 MB".into());
        }
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| "无效的 .potext 压缩包")?;
        if zip.len() > 100 {
            return Err("只支持小型脚本插件".into());
        }
        let raw = read(&mut zip, "info.json", 64 * 1024)?;
        let info: Value = serde_json::from_str(&raw).map_err(|_| "插件 info.json 无效")?;
        let source = read(&mut zip, "main.js", 512 * 1024)?;
        let digest = STANDARD.encode(Sha256::digest(bytes));
        Self::checked(info, source, digest)
    }
    fn checked(info: Value, source: String, digest: String) -> Result<Self, String> {
        let kind = info["plugin_type"].as_str().ok_or("缺少插件类型")?;
        if !matches!(kind, "translate" | "tts" | "recognize" | "collection") {
            return Err("不支持的插件类型".into());
        }
        let title = info["display"].as_str().unwrap_or("").trim();
        if title.is_empty() || title.chars().count() > 80 {
            return Err("插件名称无效".into());
        }
        if kind != "collection" && !info["language"].is_object() {
            return Err("缺少插件语种".into());
        }
        let mut fields = vec![];
        if let Some(needs) = info["needs"].as_array() {
            if needs.len() > 32 {
                return Err("插件设置过多".into());
            }
            for field in needs {
                let key = field["key"].as_str().unwrap_or("");
                if key.is_empty()
                    || key.len() > 100
                    || matches!(key, "__proto__" | "constructor" | "prototype")
                    || fields.iter().any(|f: &Value| f["key"] == key)
                {
                    return Err("插件配置项无效".into());
                }
                let name = field["display"].as_str().unwrap_or(key);
                let options = field["options"].as_object();
                if options.is_some_and(|v| v.values().any(|v| !v.is_string())) {
                    return Err("插件选项无效".into());
                }
                fields.push(json!({"key":key,"display":name,"options":options}));
            }
        }
        let manifest = json!({"name":title,"kind":kind,"needs":fields,"language":info["language"]});
        Ok(Self {
            manifest,
            digest,
            source,
        })
    }
    pub fn kind(&self) -> &str {
        self.manifest["kind"].as_str().unwrap()
    }
    pub fn arguments(&self, original: &str, from: &str, to: &str) -> Result<Vec<String>, String> {
        let resolve = |code: &str| -> Result<String, String> {
            let map = &self.manifest["language"];
            let alias = match code {
                "zh-Hans" | "zh-CN" | "zh-SG" => "zh_cn",
                "zh-Hant" | "zh-TW" | "zh-HK" => "zh_tw",
                "pt" | "pt-PT" => "pt_pt",
                "pt-BR" => "pt_br",
                _ => code,
            };
            [alias, code, code.split('-').next().unwrap_or(code)]
                .iter()
                .find_map(|tag| map[*tag].as_str())
                .map(str::to_owned)
                .ok_or_else(|| format!("插件不支持 {code}，请手动选择语言"))
        };
        Ok(match self.kind() {
            "translate" => vec![original.into(), resolve(from)?, resolve(to)?],
            "collection" => vec![original.into(), to.into()],
            _ => vec![original.into(), resolve(from)?],
        })
    }
    pub fn execute(
        &self,
        args: Vec<String>,
        config: Value,
        guess: &str,
        request: impl Fn(Value) -> Result<Value, String> + 'static,
        cancelled: impl Fn() -> bool + 'static,
    ) -> Result<Value, String> {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(12);
        let expired = Rc::new(move || Instant::now() > deadline || cancelled());
        let abort = expired.clone();
        let rt = Runtime::new().map_err(|_| "无法初始化插件")?;
        rt.set_memory_limit(if self.kind() == "recognize" { 96 } else { 32 } * 1024 * 1024);
        rt.set_max_stack_size(384 * 1024);
        rt.set_interrupt_handler(Some(Box::new(move || abort())));
        let ctx = Context::full(&rt).map_err(|_| "无法创建插件运行环境")?;
        let input = json!({"args":args,"config":config,"guess":guess}).to_string();
        let code = format!(
            "{}\n{}\n;__call({})",
            include_str!("compat.js"),
            self.source,
            self.kind()
        );
        let hash = STANDARD.encode(Sha256::digest(self.source.replace("\r\n", "\n").as_bytes()));
        let corrected = Rc::new(RefCell::new(None));
        let parsed = corrected.clone();
        let failure = Rc::new(RefCell::new(None));
        let cause = failure.clone();
        let http_count = Cell::new(0);
        let check = expired.clone();
        let result = ctx.with(|ctx| -> rquickjs::Result<String> {
            ctx.globals().set("__input", input)?;
            let fetch = Function::new(ctx.clone(), move |s: String| -> String {
                http_count.set(http_count.get() + 1);
                let reply = if http_count.get() > 4 || s.len() > 12 * 1024 * 1024 || check() {
                    Err("插件请求过多、过大或已取消".into())
                } else if let Ok(v) = serde_json::from_str(&s) {
                    request(v)
                } else {
                    Err("插件请求无效".into())
                };
                match reply {
                    Ok(v) => {
                        *parsed.borrow_mut() = compat::response(&hash, &v);
                        v.to_string()
                    }
                    Err(e) => {
                        *cause.borrow_mut() = Some(e);
                        r#"{"failed":true}"#.to_owned()
                    }
                }
            })?;
            ctx.globals().set("__request", fetch)?;
            let promise: Promise = ctx.eval(code)?;
            promise.finish::<String>()
        });
        if expired() {
            return Err("插件超时或已取消".into());
        }
        if let Some(e) = failure.take() {
            return Err(e);
        }
        if let Some(v) = corrected.take() {
            return Ok(v);
        }
        let text = result.map_err(|_| "插件运行失败，请检查配置和兼容性")?;
        if text.len()
            > if self.kind() == "tts" {
                10 * 1024 * 1024
            } else {
                1024 * 1024
            }
        {
            return Err("插件输出过大".into());
        }
        serde_json::from_str(&text).map_err(|_| "插件未返回有效结果".into())
    }
}
pub fn text(result: &Value) -> Result<String, String> {
    let mut s = super::dictionary(result);
    if let Some(sentences) = result["sentence"].as_array() {
        for example in sentences.iter().take(30) {
            for field in ["source", "target"] {
                if let Some(v) = example[field].as_str() {
                    if !s.is_empty() {
                        s.push('\n')
                    }
                    s.push_str(v)
                }
            }
        }
    }
    if s.trim().is_empty() || matches!(s.trim(), "undefined" | "null") {
        return Err("插件没有返回文本".into());
    }
    Ok(s)
}
pub fn audio(v: &Value) -> Result<Vec<u8>, String> {
    let bytes = if let Some(raw) = v.as_str() {
        let data = raw.split_once(";base64,").map(|p| p.1).unwrap_or(raw);
        STANDARD.decode(data).map_err(|_| "插件没有返回有效音频")?
    } else if let Some(parts) = v.as_array() {
        parts
            .iter()
            .map(|n| {
                n.as_u64()
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or("音频字节无效")
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        return Err("发音插件需要返回音频字节或 Base64".into());
    };
    if bytes.is_empty() {
        return Err("音频内容为空".into());
    }
    Ok(bytes)
}
mod compat;
pub mod http;
#[cfg(test)]
mod tests;
