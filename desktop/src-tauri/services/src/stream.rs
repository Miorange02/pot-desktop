// Line boundaries, JSON strings and UTF-8 code points may straddle HTTP chunks.
// Keep the authoritative result here. Only send new text to the WebView.
use serde_json::Value;

// Some compatible models send reasoning inside the content stream. Hold
// only a possible opening tag, then match the closing tag without storing the
// reasoning text. A tag may be split across any number of SSE events.
#[derive(Default)]
enum Leading {
    #[default]
    Start,
    Opening(usize),
    Hidden(usize),
    Body,
}
const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";
#[derive(Default)]
pub struct TranslationStream {
    pending: Vec<u8>,
    data: String,
    text: String,
    leading: Leading,
    done: bool,
}
impl TranslationStream {
    pub fn push(&mut self, chunk: &[u8]) -> Result<&str, String> {
        let start = self.text.len();
        for &byte in chunk {
            if self.done {
                break;
            }
            if byte == b'\n' {
                let bytes = std::mem::take(&mut self.pending);
                let line = std::str::from_utf8(&bytes)
                    .map_err(|_| "流式响应编码异常")?
                    .trim_end_matches('\r');
                if line.is_empty() {
                    self.event()?;
                } else if let Some(value) = line.strip_prefix("data:") {
                    if !self.data.is_empty() {
                        self.data.push('\n')
                    }
                    self.data.push_str(value.trim_start());
                }
            } else {
                self.pending.push(byte);
            }
        }
        Ok(&self.text[start..])
    }
    fn append(&mut self, delta: &str) {
        for (idx, ch) in delta.char_indices() {
            match self.leading {
                Leading::Start if ch.is_whitespace() => (),
                Leading::Start if ch == '<' => self.leading = Leading::Opening(1),
                Leading::Opening(n) if ch == OPEN.as_bytes()[n] as char => {
                    self.leading = if n + 1 == OPEN.len() {
                        Leading::Hidden(0)
                    } else {
                        Leading::Opening(n + 1)
                    };
                }
                Leading::Hidden(n) => {
                    let next = if ch == CLOSE.as_bytes()[n] as char {
                        n + 1
                    } else {
                        usize::from(ch == '<')
                    };
                    self.leading = if next == CLOSE.len() {
                        Leading::Start
                    } else {
                        Leading::Hidden(next)
                    };
                }
                _ => {
                    if let Leading::Opening(n) = self.leading {
                        self.text.push_str(&OPEN[..n])
                    }
                    self.leading = Leading::Body;
                    self.text.push_str(&delta[idx..]);
                    break;
                }
            }
        }
    }
    fn complete(&mut self) {
        if let Leading::Opening(n) = self.leading {
            self.text.push_str(&OPEN[..n])
        }
        self.done = true;
    }
    fn event(&mut self) -> Result<(), String> {
        if self.data.is_empty() {
            return Ok(());
        }
        let data = std::mem::take(&mut self.data);
        if data.trim() == "[DONE]" {
            self.complete();
            return Ok(());
        }
        let v: Value =
            serde_json::from_str(&data).map_err(|_| "流式响应格式异常，请尝试关闭流式显示")?;
        if !v["error"].is_null() {
            return Err("服务中断了翻译，请检查模型和额度".into());
        }
        let delta = match v["type"].as_str().unwrap_or_default() {
            "error" | "response.failed" | "response.incomplete" => {
                return Err("服务未完成翻译".into())
            }
            "response.completed" | "message_stop" => {
                self.complete();
                None
            }
            "response.output_text.delta" => v["delta"].as_str(),
            "content_block_delta" if v["delta"]["type"] == "text_delta" => {
                v["delta"]["text"].as_str()
            }
            _ => {
                if matches!(
                    v["choices"][0]["finish_reason"].as_str(),
                    Some("length" | "content_filter")
                ) || v["delta"]["stop_reason"] == "max_tokens"
                {
                    return Err("服务提前停止生成，请缩短原文".into());
                }
                v["choices"][0]["delta"]["content"].as_str()
            }
        };
        if let Some(text) = delta {
            self.append(text)
        }
        Ok(())
    }
    pub fn done(&self) -> bool {
        self.done
    }
    pub fn finish(mut self) -> Result<String, String> {
        self.push(b"\n\n")?;
        if !self.done {
            return Err("流式响应中断，请重试或关闭流式显示".into());
        }
        if self.text.trim().is_empty() {
            return Err("服务未返回译文".into());
        }
        Ok(self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chunk_boundaries_never_corrupt_utf8_or_repeat_text() {
        let wire=": ping\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"🌿\"}}]}\n\ndata: [DONE]\n\n";
        for n in 1..wire.len() {
            let mut stream = TranslationStream::default();
            let mut preview = String::new();
            for bytes in wire.as_bytes().chunks(n) {
                preview.push_str(stream.push(bytes).unwrap())
            }
            assert_eq!(preview, "你好🌿");
            assert_eq!(stream.finish().unwrap(), preview);
        }
    }
    #[test]
    fn responses_and_claude_skip_non_translation_events() {
        for wire in [
            "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"abc\"}\n\ndata: {\"type\":\"response.completed\"}",
            "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"ignore\"}}\n\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"abc\"}}\n\ndata: {\"type\":\"message_stop\"}"
        ] {
            let mut s=TranslationStream::default();s.push(wire.as_bytes()).unwrap();
            assert_eq!(s.finish().unwrap(),"abc");
        }
    }
    #[test]
    fn hides_leading_reasoning_even_when_split_into_single_character_events() {
        for (input, expected) in [
            ("  <think>不展示🌏 <a></think>\n\n在这里", "在这里"),
            ("<think>one</think>\n<think>two</think>text", "text"),
            ("<this> is text", "<this> is text"),
            ("<th", "<th"),
            ("原样 <think>abc</think>", "原样 <think>abc</think>"),
            ("<think>no end", ""),
            ("<think>no answer</think>", ""),
        ] {
            let mut s = TranslationStream::default();
            let mut preview = String::new();
            for ch in input.chars() {
                let data = serde_json::json!({"choices":[{"delta":{"content":ch.to_string()}}]});
                preview.push_str(s.push(format!("data: {data}\n\n").as_bytes()).unwrap());
                assert!(expected.starts_with(&preview));
            }
            preview.push_str(s.push(b"data: [DONE]\n\n").unwrap());
            assert_eq!(preview, expected);
            if expected.is_empty() {
                assert!(s.finish().is_err())
            } else {
                assert_eq!(s.finish().unwrap(), preview)
            }
        }
    }

    #[test]
    fn interruptions_do_not_produce_cacheable_results() {
        let mut s = TranslationStream::default();
        s.push(b"data: {\"choices\":[{\"delta\":{\"content\":\"partial\"}}]}\n\n")
            .unwrap();
        assert!(s.finish().is_err());
        assert!(TranslationStream::default()
            .push(b"data: {\"error\":true}\n\n")
            .is_err());
    }
}
