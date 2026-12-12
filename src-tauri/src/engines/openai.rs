//! Services that speak the OpenAI chat API: OpenAI itself, and servers with
//! the same API (OpenRouter, LM Studio, vLLM…), and Ollama on this computer.

use serde_json::json;

use super::{agent, ai, base_url, on_host, reply, Model, Req, Translation};
use crate::keys;
use crate::settings::Settings;

pub struct Server {
    /// Up to and including the version: "https://api.openai.com/v1".
    base: String,
    key: Option<String>,
    model: String,
    /// OpenAI itself wants a key; a local server usually does not.
    needs_key: bool,
    /// Characters per request: local models often have a small context.
    chunk: usize,
    /// The user's rules for the instructions (empty: the default ones).
    rules: String,
}

impl Server {
    pub fn openai(s: &Settings) -> Self {
        let base = base_url(&s.openai_url);
        Self {
            needs_key: on_host(&base, "api.openai.com"),
            key: keys::get("openai"),
            model: s.openai_model.trim().to_string(),
            base,
            chunk: 12_000,
            rules: s.ai_prompt.clone(),
        }
    }

    pub fn ollama(s: &Settings) -> Self {
        Self {
            base: format!("{}/v1", ollama_root(&s.ollama_url)),
            key: None,
            model: s.ollama_model.trim().to_string(),
            needs_key: false,
            // Ollama gives a model 4096 tokens of context unless told otherwise.
            chunk: 3_000,
            rules: s.ai_prompt.clone(),
        }
    }
}

/// "http://localhost:11434", whether or not the user added "/v1".
fn ollama_root(url: &str) -> String {
    let url = base_url(url);
    url.strip_suffix("/v1").map(str::to_string).unwrap_or(url)
}

pub fn translate(srv: &Server, r: &Req) -> Result<Translation, String> {
    if srv.base.is_empty() || srv.base == "/v1" {
        return Err("nourl".into());
    }
    if srv.needs_key && srv.key.is_none() {
        return Err("nokey".into());
    }
    if srv.model.is_empty() {
        return Err("nomodel".into());
    }
    ai::translate(r, srv.chunk, &srv.rules, |instructions, text| {
        ask(srv, instructions, text)
    })
}

fn ask(srv: &Server, instructions: &str, text: &str) -> Result<String, String> {
    let body = json!({
        "model": srv.model,
        "messages": [
            { "role": "system", "content": instructions },
            { "role": "user", "content": text },
        ],
        "stream": false,
    });
    let mut req = agent(true).post(format!("{}/chat/completions", srv.base));
    if let Some(key) = &srv.key {
        req = req.header("Authorization", format!("Bearer {key}"));
    }
    let v = reply(req.send_json(&body), errors)?;
    let message = &v["choices"][0]["message"];
    if message["refusal"].as_str().is_some_and(|s| !s.is_empty()) {
        return Err("refusal".into());
    }
    Ok(message["content"].as_str().ok_or("parse")?.to_string())
}

pub fn models(srv: &Server) -> Result<Vec<Model>, String> {
    if srv.needs_key && srv.key.is_none() {
        return Err("nokey".into());
    }
    let mut req = agent(false).get(format!("{}/models", srv.base));
    if let Some(key) = &srv.key {
        req = req.header("Authorization", format!("Bearer {key}"));
    }
    let v = reply(req.call(), errors)?;
    let mut list: Vec<Model> = v["data"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|m| m["id"].as_str())
                .map(|id| Model {
                    id: id.to_string(),
                    name: id.to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(list)
}

/// The models downloaded into Ollama.
pub fn ollama_models(url: &str) -> Result<Vec<Model>, String> {
    let v = reply(
        agent(false)
            .get(format!("{}/api/tags", ollama_root(url)))
            .call(),
        errors,
    )?;
    Ok(v["models"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|m| m["name"].as_str())
                .map(|id| Model {
                    id: id.to_string(),
                    name: id.to_string(),
                })
                .collect()
        })
        .unwrap_or_default())
}

fn errors(status: u16, _msg: &str) -> Option<String> {
    match status {
        401 => Some("key".into()),
        404 => Some("model".into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_address_with_or_without_v1() {
        assert_eq!(ollama_root("localhost:11434/v1/"), "http://localhost:11434");
        assert_eq!(
            ollama_root("http://127.0.0.1:11434"),
            "http://127.0.0.1:11434"
        );
    }
}
