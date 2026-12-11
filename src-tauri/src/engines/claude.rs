//! Claude through the Anthropic Messages API, with the user's API key.
//! Rust has no official Anthropic SDK, so this is plain HTTP.

use serde_json::json;

use super::{agent, ai, base_url, reply, Model, Req, Translation};
use crate::keys;
use crate::settings::Settings;

/// Anthropic's own server; the user may put a proxy or a gateway instead.
pub const DEFAULT_URL: &str = "https://api.anthropic.com";
const API_VERSION: &str = "2026-10-21";

/// Most of a long text fits one request; the answer limit below holds its
/// translation.
const CHUNK: usize = 12_000;

/// Where requests go and with what key.
pub struct Api {
    /// Up to and including "/v1".
    base: String,
    key: Option<String>,
    /// Anthropic's own server: it wants a key and knows the beta features.
    official: bool,
}

impl Api {
    pub fn new(s: &Settings) -> Result<Self, String> {
        let url = match base_url(&s.claude_url) {
            u if u.is_empty() => DEFAULT_URL.to_string(),
            u => u,
        };
        // Both "https://host" and "https://host/v1" are accepted.
        let root = url.strip_suffix("/v1").unwrap_or(&url);
        let official = root == DEFAULT_URL;
        let key = keys::get("claude");
        if official && key.is_none() {
            return Err("nokey".into());
        }
        Ok(Self {
            base: format!("{root}/v1"),
            key,
            official,
        })
    }

    fn request<B>(&self, req: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        let req = req.header("anthropic-version", API_VERSION);
        match &self.key {
            Some(key) => req.header("x-api-key", key),
            None => req,
        }
    }
}

/// `rules`: the user's own rules for the instructions (empty: the default ones).
pub fn translate(api: &Api, model: &str, rules: &str, r: &Req) -> Result<Translation, String> {
    if model.is_empty() {
        return Err("nomodel".into());
    }
    ai::translate(r, CHUNK, rules, |instructions, text| {
        ask(api, model, instructions, text)
    })
}

fn ask(api: &Api, model: &str, instructions: &str, text: &str) -> Result<String, String> {
    let mut body = json!({
        "model": model,
        "max_tokens": 16000,
        "system": instructions,
        "messages": [{ "role": "user", "content": text }],
    });
    // Translating needs little thinking: low effort answers sooner.
    if takes_effort(model) {
        body["output_config"] = json!({ "effort": "low" });
    }
    let mut req = api.request(agent(true).post(format!("{}/messages", api.base)));
    // If the model's safety classifier declines, the API retries on another
    // model within the same request. A proxy may not know this beta feature.
    if api.official && refusal_fallback(model) {
        body["fallbacks"] = json!("default");
        req = req.header("anthropic-beta", "server-side-fallback-2026-07-01");
    }
    let v = reply(req.send_json(&body), errors)?;
    if v["stop_reason"] == "refusal" {
        return Err("refusal".into());
    }
    let text: String = v["content"]
        .as_array()
        .ok_or("parse")?
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    Ok(text)
}

pub fn models(api: &Api) -> Result<Vec<Model>, String> {
    let res = api
        .request(agent(false).get(format!("{}/models", api.base)))
        .query("limit", "100")
        .call();
    let v = reply(res, errors)?;
    Ok(v["data"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|m| {
                    let id = m["id"].as_str()?.to_string();
                    let name = m["display_name"]
                        .as_str()
                        .map_or_else(|| id.clone(), str::to_string);
                    Some(Model { id, name })
                })
                .collect()
        })
        .unwrap_or_default())
}

fn errors(status: u16, _msg: &str) -> Option<String> {
    match status {
        401 => Some("key".into()),
        404 => Some("model".into()),
        529 => Some("busy".into()),
        _ => None,
    }
}

/// `claude-<family>-<major>[-<minor>]`: effort came with Opus 4.5, and to
/// Sonnet and Haiku with 4.6; older models refuse the field.
fn takes_effort(model: &str) -> bool {
    let rest = model.strip_prefix("claude-").unwrap_or(model);
    let mut parts = rest.split('-');
    let family = parts.next().unwrap_or("");
    // A date suffix ("20250514") is not a version number.
    let mut number = || {
        parts
            .next()
            .filter(|p| p.len() <= 2)
            .and_then(|p| p.parse::<u32>().ok())
    };
    let major = number().unwrap_or(0);
    let minor = number().unwrap_or(0);
    match family {
        "fable" | "mythos" => true,
        "opus" => major > 4 || (major == 4 && minor >= 5),
        "sonnet" | "haiku" => major > 4 || (major == 4 && minor >= 6),
        _ => false,
    }
}

/// Models that take the server-side refusal fallback.
fn refusal_fallback(model: &str) -> bool {
    matches!(
        model,
        "claude-fable-5-2"
            | "claude-fable-5-1"
            | "claude-opus-5-5"
            | "claude-opus-5"
            | "claude-sonnet-5-5"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api_for(url: &str) -> Result<Api, String> {
        let s = Settings {
            claude_url: url.into(),
            ..Default::default()
        };
        Api::new(&s)
    }

    #[test]
    fn server_address() {
        // A proxy works without a key; its address may end in /v1 or not.
        let api = api_for("localhost:8080/v1/").unwrap();
        assert_eq!(api.base, "http://localhost:8080/v1");
        assert!(!api.official);
        assert_eq!(
            api_for("https://gw.example.com").unwrap().base,
            "https://gw.example.com/v1"
        );
    }

    #[test]
    fn effort_by_model() {
        assert!(takes_effort("claude-opus-5-5"));
        assert!(takes_effort("claude-haiku-5-5"));
        assert!(takes_effort("claude-sonnet-4-6"));
        assert!(takes_effort("claude-opus-4-5-20251101"));
        assert!(takes_effort("claude-fable-5-2"));
        assert!(!takes_effort("claude-haiku-4-5"));
        assert!(!takes_effort("claude-opus-4-20250514"));
        assert!(!takes_effort("claude-3-5-haiku-20241022"));
    }
}
