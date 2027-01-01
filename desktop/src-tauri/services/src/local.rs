// The compressed resource is mapped into the executable's read-only sections.
// Keep only the page index alive between queries.
use flate2::read::ZlibDecoder;
use serde_json::{json, Value};
use std::{io::Read, sync::LazyLock};

const DATA: &[u8] = include_bytes!("../dictionary/english.potdict");
struct Page {
    first: &'static str,
    compressed: &'static [u8],
}
static PAGES: LazyLock<Vec<Page>> = LazyLock::new(|| {
    let mut bytes = DATA;
    fn number(bytes: &mut &[u8]) -> usize {
        let n = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        *bytes = &bytes[4..];
        n as usize
    }
    let n = number(&mut bytes);
    let mut index = Vec::with_capacity(n);
    for _ in 0..n {
        let size = bytes[0] as usize;
        bytes = &bytes[1..];
        let length = number(&mut bytes);
        let first = std::str::from_utf8(&bytes[..size]).unwrap();
        bytes = &bytes[size..];
        index.push((first, length));
    }
    index
        .into_iter()
        .map(|(first, length)| {
            let (compressed, rest) = bytes.split_at(length);
            bytes = rest;
            Page { first, compressed }
        })
        .collect()
});
fn unpack(page: &Page) -> Option<String> {
    let mut data = String::new();
    ZlibDecoder::new(page.compressed)
        .take(256 * 1024)
        .read_to_string(&mut data)
        .ok()?;
    Some(data)
}
fn entry(key: &str) -> Option<Value> {
    let i = PAGES.partition_point(|p| p.first <= key).checked_sub(1)?;
    let page = unpack(&PAGES[i])?;
    let mut row = page
        .lines()
        .find_map(|row| {
            let (word, fields) = row.split_once('\t')?;
            (word == key).then_some(fields)
        })?
        .split('\t');
    Some(json!({
        "word":key,
        "phonetic":row.next().unwrap_or_default(),
        "meaning":row.next().unwrap_or_default().replace("\\n","\n"),
        "lemma":row.next().unwrap_or_default(),
        "exchange":row.next().unwrap_or_default(),
        "tags":row.next().unwrap_or_default()
    }))
}
pub fn lookup(text: &str) -> Result<Value, String> {
    if text.len() > 400 {
        return Err("离线词典适合英文单词和短语".into());
    }
    let key = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['’', '‘'], "'")
        .replace(['‐', '‑'], "-")
        .to_ascii_lowercase();
    let mut result = entry(&key).ok_or("离线词典未收录该词条")?;
    if let Some(base) = result["lemma"]
        .as_str()
        .filter(|s| !s.is_empty())
        .and_then(entry)
    {
        if result["meaning"] == "" {
            result["meaning"] = base["meaning"].clone();
            result["fromLemma"] = json!(true);
        } else if result["meaning"] != base["meaning"] {
            result["lemmaMeaning"] = base["meaning"].clone();
        }
        result["baseExchange"] = base["exchange"].clone();
    }
    if result["meaning"] == "" {
        return Err("离线词典未收录该词条".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_pages_are_sorted_and_decodable() {
        let mut previous = String::new();
        let mut count = 0;
        for p in PAGES.iter() {
            let page = unpack(p).unwrap();
            assert!(page.len() < 256 * 1024);
            assert_eq!(page.split_once('\t').unwrap().0, p.first);
            for line in page.lines() {
                let (word, _) = line.split_once('\t').unwrap();
                assert!(word > previous.as_str());
                previous = word.into();
                count += 1;
            }
        }
        assert_eq!(count, 109293);
    }
    #[test]
    fn local_words_phrases_lemmas() {
        for (key, expected) in [
            (" Apple ", "苹果"),
            ("machine   LEARNING", "机器学习"),
            ("take off", "起飞"),
            ("Hello", "喂"),
            ("went", "去"),
            ("running", "跑"),
        ] {
            let v = lookup(key).unwrap();
            assert!(v["meaning"].as_str().unwrap().contains(expected), "{v}");
        }
        assert_eq!(lookup("went").unwrap()["lemma"], "go");
        assert_eq!(lookup("mice").unwrap()["lemma"], "mouse");
        assert!(lookup("fooasdfzzzz").is_err());
    }
    #[test]
    fn warm_lookup_measurement() {
        let _ = lookup("warm");
        let start = std::time::Instant::now();
        for _ in 0..100 {
            for word in [
                "apple",
                "went",
                "take off",
                "reading",
                "system",
                "hello",
                "machine learning",
                "go",
                "zero",
                "dictionaries",
            ] {
                std::hint::black_box(lookup(word)).unwrap();
            }
        }
        println!("1000 offline lookups {:?}", start.elapsed());
    }
}
