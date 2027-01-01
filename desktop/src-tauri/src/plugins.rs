use crate::{account, translate::Services};
use base64::{engine::general_purpose::STANDARD, Engine};
use pico_services::plugin::{self, Bundle};
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf, time::Duration};
use tokio::sync::{watch, Semaphore};

fn path(id: &str) -> Result<PathBuf, String> {
    if !plugin::valid_id(id) {
        return Err("无效的插件编号".into());
    }
    Ok(crate::data_dir()
        .join("Plugins")
        .join(format!("{id}.potext")))
}
fn decode(archive: &str) -> Result<Vec<u8>, String> {
    if archive.len() > 1400000 {
        return Err("轻量插件包不能超过 1 MB".into());
    }
    STANDARD
        .decode(archive)
        .map_err(|_| "插件包读取失败".into())
}
fn load(id: &str, config: &Value) -> Result<Bundle, String> {
    let file = path(id)?;
    if !fs::symlink_metadata(&file)
        .is_ok_and(|m| m.is_file() && m.len() <= plugin::MAX_BUNDLE as u64)
    {
        return Err("插件文件缺失或过大，请重新导入".into());
    }
    let bytes = fs::read(file).map_err(|_| "无法读取插件")?;
    let bundle = Bundle::open(&bytes)?;
    if bundle.digest != config["digest"].as_str().unwrap_or("") {
        return Err("插件包已更改，请重新导入插件".into());
    }
    Ok(bundle)
}
pub fn remove(id: &str) -> Result<(), String> {
    if let Err(e) = fs::remove_file(path(id)?) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err("无法删除插件文件".into());
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn inspect_extension(
    window: tauri::WebviewWindow,
    archive: String,
) -> Result<Value, String> {
    if window.label() != "settings" {
        return Err("请从服务设置中导入插件".into());
    }
    let bundle = Bundle::open(&decode(&archive)?)?;
    Ok(
        json!({"id":format!("plugin-{}",pico_services::new_id()),"manifest":bundle.manifest,"digest":bundle.digest}),
    )
}
#[tauri::command]
pub async fn save_extension(
    window: tauri::WebviewWindow,
    provider: String,
    archive: Option<String>,
    config: Value,
    values: Value,
) -> Result<(), String> {
    if window.label() != "settings" {
        return Err("请从服务设置中修改插件".into());
    }
    let file = path(&provider)?;
    plugin::http::origin(config["url"].as_str().unwrap_or(""))?;
    let new = archive.is_some();
    if let Some(data) = archive {
        let bytes = decode(&data)?;
        let bundle = Bundle::open(&bytes)?;
        if bundle.digest != config["digest"].as_str().unwrap_or("") {
            return Err("插件校验不通过".into());
        }
        fs::create_dir_all(file.parent().unwrap()).map_err(|_| "无法创建插件目录")?;
        let mut dest = fs::File::create_new(&file).map_err(|_| "无法保存插件，请重新导入")?;
        if dest.write_all(&bytes).is_err() {
            drop(dest);
            let _ = remove(&provider);
            return Err("插件写入失败".into());
        }
    } else {
        load(&provider, &config)?;
    }
    if let Err(e) = account::extension_values(&provider, &config, &values) {
        if new {
            let _ = remove(&provider);
        }
        return Err(e);
    }
    Ok(())
}
// Each job gets a disposable QuickJS context. Releasing the outer request signals
// both the JS interrupt handler and any in-flight HTTP future.
static WORKERS: Semaphore = Semaphore::const_new(2);
pub async fn call(
    state: &Services,
    kind: &str,
    id: &str,
    c: &Value,
    original: &str,
    from: &str,
    to: &str,
) -> Result<Value, String> {
    let client = state.network(c["network"].as_str().unwrap_or("system"))?;
    let permitted = plugin::http::origin(c["url"].as_str().unwrap_or(""))?;
    let slot = WORKERS.acquire().await.map_err(|_| "插件繁忙")?;
    let bundle = load(id, c)?;
    if bundle.kind() != kind {
        return Err("插件类别不匹配".into());
    }
    let args = bundle.arguments(original, from, to)?;
    let values = account::get(id, c)?;
    let settings = if values.is_empty() {
        json!({})
    } else {
        serde_json::from_str(&values).map_err(|_| "请重新设置插件参数")?
    };
    let guess = if from != "auto" {
        from.to_owned()
    } else if original
        .chars()
        .take(256)
        .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
    {
        "zh_cn".to_owned()
    } else {
        "en".to_owned()
    };
    let (alive, rx) = watch::channel(());
    let cancelled = rx.clone();
    let handle = tokio::runtime::Handle::current();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _slot = slot;
        bundle.execute(
            args,
            settings,
            &guess,
            move |payload| {
                let mut pending = rx.clone();
                handle.block_on(async {
                    tokio::select! {
                        biased;
                        _=pending.changed()=>Err("插件已取消".into()),
                        result=plugin::http::fetch(&client,&permitted,payload)=>result,
                    }
                })
            },
            move || cancelled.has_changed().is_err(),
        )
    });
    let output = tokio::time::timeout(Duration::from_secs(13), result)
        .await
        .map_err(|_| "插件请求超时")?
        .map_err(|_| "插件任务中断")?;
    drop(alive);
    output
}
#[tauri::command]
pub async fn collect_word(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, Services>,
    provider: String,
    config: Value,
    text: String,
    result: String,
) -> Result<(), String> {
    if window.label() != "settings" || text.len() > 64000 || result.len() > 1024 * 1024 {
        return Err("请从生词本发送单条记录".into());
    }
    let value = call(&state, "collection", &provider, &config, &text, "", &result).await?;
    if value == false {
        return Err("收藏插件返回失败".into());
    }
    Ok(())
}
