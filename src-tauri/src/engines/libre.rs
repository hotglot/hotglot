//! LibreTranslate: open source, on one's own server (no key needed) or on
//! libretranslate.com (with a key).

use serde_json::json;

use super::{agent, base_url, by_pieces, normalize, reply, Req, Translation, CHUNK};

pub fn translate(url: &str, key: Option<&str>, r: &Req) -> Result<Translation, String> {
    let base = base_url(url);
    if base.is_empty() {
        return Err("nourl".into());
    }
    let endpoint = format!("{base}/translate");
    let source = if r.from == "auto" {
        "auto".to_string()
    } else {
        code(r.from)
    };
    let target = code(r.to);
    by_pieces(r, CHUNK, |piece| {
        let mut body = json!({ "q": piece, "source": source, "target": target, "format": "text" });
        if let Some(key) = key {
            body["api_key"] = json!(key);
        }
        let v = reply(agent(false).post(&endpoint).send_json(&body), |_, _| None)?;
        let text = v["translatedText"].as_str().ok_or("parse")?.to_string();
        Ok((
            text,
            v["detectedLanguage"]["language"].as_str().map(normalize),
        ))
    })
}

fn code(code: &str) -> String {
    match code {
        "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        "no" => "nb",
        "iw" => "he",
        other => other,
    }
    .to_string()
}
