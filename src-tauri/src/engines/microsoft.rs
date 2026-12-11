//! Microsoft Translator (Azure AI Translator, API v3) with the user's key.
//! The free tier (F0) gives 2 million characters a month.

use serde_json::json;

use super::{agent, by_pieces, normalize, reply, Req, Translation, CHUNK};

const URL: &str = "https://api.cognitive.microsofttranslator.com/translate";

/// `region`: of the Azure resource; empty for a global one.
pub fn translate(key: &str, region: &str, r: &Req) -> Result<Translation, String> {
    let to = to_ms(r.to);
    let from = (r.from != "auto").then(|| to_ms(r.from));
    by_pieces(r, CHUNK, |piece| {
        let mut req = agent(false)
            .post(URL)
            .query("api-version", "3.0")
            .query("to", &to)
            .header("Ocp-Apim-Subscription-Key", key);
        if let Some(from) = &from {
            req = req.query("from", from);
        }
        if !region.is_empty() {
            req = req.header("Ocp-Apim-Subscription-Region", region);
        }
        let v = reply(req.send_json(json!([{ "Text": piece }])), |_, _| None)?;
        let item = &v[0];
        let text = item["translations"][0]["text"]
            .as_str()
            .ok_or("parse")?
            .to_string();
        Ok((
            text,
            item["detectedLanguage"]["language"].as_str().map(from_ms),
        ))
    })
}

/// Google's codes → Microsoft's. Google's "ku" is Kurmanji, Microsoft's is Sorani.
fn to_ms(code: &str) -> String {
    match code {
        "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        "no" => "nb",
        "tl" => "fil",
        "iw" => "he",
        "sr" => "sr-Cyrl",
        "mn" => "mn-Cyrl",
        "ku" => "kmr",
        "ckb" => "ku",
        other => other,
    }
    .to_string()
}

fn from_ms(code: &str) -> String {
    match code {
        "ku" => "ckb".into(),
        "kmr" => "ku".into(),
        other => normalize(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_go_both_ways() {
        for code in ["zh-CN", "zh-TW", "no", "tl", "sr", "ku", "ckb", "uk", "en"] {
            assert_eq!(from_ms(&to_ms(code)), code);
        }
    }
}
