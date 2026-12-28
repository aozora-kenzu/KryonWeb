use crate::config::percent_encode;
use crate::http::http_get_text;

pub const TRANSLATE_LANGS: &[(&str, &str)] = &[
    ("id", "Indonesian"),
    ("en", "English"),
    ("es", "Spanish"),
    ("zh-CN", "Chinese"),
    ("ar", "Arabic"),
    ("vi", "Vietnamese"),
    ("ru", "Russian"),
    ("ja", "Japanese"),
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
    }
}
