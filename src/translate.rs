use crate::config::percent_encode;
use crate::http::http_get_text;

pub const TRANSLATE_LANGS: &[(&str, &str)] = &[
    ("en", "English"),
    ("id", "Bahasa Indonesia"),
    ("ms", "Bahasa Melayu"),
    ("es", "Español"),
    ("pt", "Português"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("cs", "Čeština"),
    ("hu", "Magyar"),
    ("tr", "Türkçe"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("ar", "العربية"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("th", "ไทย"),
    ("vi", "Tiếng Việt"),
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("sv", "Svenska"),
    ("ro", "Română"),
];

#[allow(dead_code)]
pub fn target_label(code: &str) -> &'static str {
    TRANSLATE_LANGS
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(code))
        .map(|(_, l)| *l)
        .unwrap_or("English")
}

pub fn translate_text(text: &str, target_lang: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&q={}",
        percent_encode(target_lang),
        percent_encode(trimmed),
    );
    let body = http_get_text(&url)?;
    parse_translate_response(&body)
        .ok_or_else(|| "Unexpected translation response format".to_string())
}

/// Splits text segments into batches under `max_chars` so GET requests stay within URL limits.
#[allow(dead_code)]
pub fn translate_segments_batched(segments: &[String], target_lang: &str, max_chars: usize) -> Result<Vec<String>, String> {
    if segments.is_empty() {
        return Ok(Vec::new());
    }
    let sep = "\n\x1e\n";
    let mut out = Vec::with_capacity(segments.len());
    let mut batch: Vec<&str> = Vec::new();
    let mut batch_len = 0usize;

    let flush = |batch: &mut Vec<&str>, out: &mut Vec<String>| -> Result<(), String> {
        if batch.is_empty() {
            return Ok(());
        }
        let joined = batch.join(sep);
        let translated = translate_text(&joined, target_lang)?;
        let parts: Vec<&str> = translated.split('\x1e').collect();
        if parts.len() == batch.len() {
            for p in parts {
                out.push(p.trim().to_string());
            }
        } else {
            for &item in batch.iter() {
                out.push(translate_text(item, target_lang)?);
            }
        }
        batch.clear();
        Ok(())
    };

    for seg in segments {
        let len = seg.len() + sep.len();
        if !batch.is_empty() && batch_len + len > max_chars {
            flush(&mut batch, &mut out)?;
            batch_len = 0;
        }
        batch.push(seg.as_str());
        batch_len += len;
    }
    flush(&mut batch, &mut out)?;
    Ok(out)
}

pub fn parse_translate_response(json: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(json).ok()?;
    let segments = val.get(0)?.as_array()?;
    let mut out = String::new();
    for seg in segments {
        if let Some(chunk) = seg.get(0).and_then(|v| v.as_str()) {
            out.push_str(chunk);
        }
    }
    Some(out)
}

pub const GET_SELECTION_JS: &str = r#"(window.getSelection ? window.getSelection().toString() : "")"#;

pub const EXTRACT_PAGE_SEGMENTS_JS: &str = r#"(() => {
  const skipTags = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'CODE', 'PRE', 'TEXTAREA', 'INPUT']);
  const origMap = window.__kryonOrig || new Map();
  window.__kryonOrig = origMap;
  const nodes = [];
  const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
  let node;
  let id = 0;
  while ((node = walker.nextNode()) && id < 120) {
    const parent = node.parentElement;
    if (!parent || skipTags.has(parent.tagName)) continue;
    const text = (node.nodeValue || '').trim();
    if (text.length < 2) continue;
    const style = window.getComputedStyle(parent);
    if (style.display === 'none' || style.visibility === 'hidden') continue;
    if (!origMap.has(id)) origMap.set(id, { node, text: node.nodeValue });
    else origMap.get(id).node = node;
    nodes.push(text);
    id++;
  }
  return JSON.stringify(nodes);
})()"#;

pub fn build_apply_translations_js(translated: &[String]) -> String {
    let json = serde_json::to_string(translated).unwrap_or_else(|_| "[]".to_string());
    format!(
        r#"(() => {{
  const map = window.__kryonOrig;
  if (!map) return 0;
  const arr = {json};
  let n = 0;
  for (let i = 0; i < arr.length; i++) {{
    const entry = map.get(i);
    if (entry && entry.node && entry.node.isConnected) {{
      entry.node.nodeValue = arr[i];
      n++;
    }}
  }}
  return n;
}})()"#
    )
}

pub const RESTORE_ORIGINAL_JS: &str = r#"(() => {
  const map = window.__kryonOrig;
  if (!map) return 0;
  let n = 0;
  for (const [, entry] of map.entries()) {
    if (entry && entry.node && entry.node.isConnected) {
      entry.node.nodeValue = entry.text;
      n++;
    }
  }
  return n;
})()"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_translate_json_segments() {
        let sample = r#"[[["Halo ","Hello ",null,null,1],["dunia","world",null,null,1]],null,"en"]"#;
        assert_eq!(parse_translate_response(sample).as_deref(), Some("Halo dunia"));
        assert!(TRANSLATE_LANGS.len() >= 26);
        assert_eq!(target_label("he"), "עברית");
        assert_eq!(target_label("zh-TW"), "繁體中文");
    }
}
