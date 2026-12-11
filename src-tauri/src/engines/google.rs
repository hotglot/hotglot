//! Google Translate, two ways:
//! - `free`: the endpoint Google's own widgets and browser extensions use
//!   (`translate_a/single?client=gtx`). No key and no account, but it is not a
//!   public API: Google may slow it down or stop it at any time.
//! - `cloud`: the official Cloud Translation API (v2) with the user's key.

use serde_json::{json, Value};

use super::{agent, by_pieces, reply, split, DictEntry, Req, Translation, CHUNK};

pub fn free(r: &Req) -> Result<Translation, String> {
    let mut out = Translation {
        source: r.from.to_string(),
        target: r.to.to_string(),
        ..Default::default()
    };
    let pieces = split(r.text, CHUNK);
    let single = pieces.len() == 1;
    for (piece, sep) in pieces {
        let v = free_request(piece, r.from, r.to, r.ui)?;
        if let Some(sentences) = v["sentences"].as_array() {
            for s in sentences {
                if let Some(t) = s["trans"].as_str() {
                    out.text.push_str(t);
                }
            }
        }
        out.text.push_str(sep);
        if out.source == "auto" {
            if let Some(src) = v["src"].as_str() {
                out.source = src.to_string();
            }
        }
        if single {
            out.dict = dict(&v);
        }
    }
    if out.text.trim().is_empty() && !r.text.trim().is_empty() {
        return Err("parse".into());
    }
    Ok(out)
}

fn free_request(text: &str, from: &str, to: &str, ui: &str) -> Result<Value, String> {
    let res = agent(false)
        .post("https://translate.googleapis.com/translate_a/single")
        .query("client", "gtx")
        .query("sl", from)
        .query("tl", to)
        .query("hl", ui)
        .query("dt", "t")
        .query("dt", "bd")
        .query("dj", "1")
        .query("ie", "UTF-8")
        .query("oe", "UTF-8")
        .send_form([("q", text)]);
    // No key to blame here: any refusal is Google limiting requests.
    reply(res, |status, _| {
        Some(match status {
            429 | 403 => "rate".into(),
            _ => format!("http:{status}"),
        })
    })
}

fn dict(v: &Value) -> Vec<DictEntry> {
    let Some(entries) = v["dict"].as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|d| {
            let terms: Vec<String> = d["terms"]
                .as_array()?
                .iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .take(8)
                .collect();
            (!terms.is_empty()).then(|| DictEntry {
                pos: d["pos"].as_str().unwrap_or("").to_string(),
                terms,
            })
        })
        .collect()
}

pub fn cloud(key: &str, r: &Req) -> Result<Translation, String> {
    by_pieces(r, CHUNK, |piece| {
        let mut body = json!({ "q": [piece], "target": r.to, "format": "text" });
        if r.from != "auto" {
            body["source"] = json!(r.from);
        }
        // The key goes in a header, not the address: addresses end up in logs.
        let res = agent(false)
            .post("https://translation.googleapis.com/language/translate/v2")
            .header("X-Goog-Api-Key", key)
            .send_json(&body);
        let v = reply(res, |_, _| None)?;
        let t = &v["data"]["translations"][0];
        let text = t["translatedText"].as_str().ok_or("parse")?.to_string();
        Ok((
            text,
            t["detectedSourceLanguage"].as_str().map(str::to_string),
        ))
    })
}
