//! DeepL API with the user's key. Keys of the free plan (500,000 characters a
//! month) end in ":fx" and go to a separate address.

use serde_json::json;

use super::{agent, by_pieces, normalize, reply, Req, Translation, CHUNK};

pub fn translate(key: &str, r: &Req) -> Result<Translation, String> {
    let key = key.trim();
    let host = if key.ends_with(":fx") {
        "https://api-free.deepl.com"
    } else {
        "https://api.deepl.com"
    };
    let url = format!("{host}/v2/translate");
    let target = target_code(r.to);
    let source = (r.from != "auto").then(|| source_code(r.from));
    by_pieces(r, CHUNK, |piece| {
        let mut body = json!({ "text": [piece], "target_lang": target });
        if let Some(source) = &source {
            body["source_lang"] = json!(source);
        }
        let res = agent(false)
            .post(&url)
            .header("Authorization", format!("DeepL-Auth-Key {key}"))
            .send_json(&body);
        let v = reply(res, |status, _| match status {
            403 => Some("key".into()),
            456 => Some("quota".into()),
            _ => None,
        })?;
        let t = &v["translations"][0];
        let text = t["text"].as_str().ok_or("parse")?.to_string();
        Ok((text, t["detected_source_language"].as_str().map(normalize)))
    })
}

/// DeepL wants a variant for some target languages.
fn target_code(code: &str) -> String {
    match code {
        "en" => "EN-US".into(),
        "pt" => "PT-BR".into(),
        "zh-CN" => "ZH-HANS".into(),
        "zh-TW" => "ZH-HANT".into(),
        other => source_code(other),
    }
}

fn source_code(code: &str) -> String {
    match code {
        "no" => "NB".into(),
        "iw" => "HE".into(),
        other => other
            .split('-')
            .next()
            .unwrap_or(other)
            .to_ascii_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deepl_codes() {
        assert_eq!(target_code("en"), "EN-US");
        assert_eq!(target_code("zh-TW"), "ZH-HANT");
        assert_eq!(target_code("uk"), "UK");
        assert_eq!(source_code("zh-CN"), "ZH");
        assert_eq!(source_code("no"), "NB");
    }
}
