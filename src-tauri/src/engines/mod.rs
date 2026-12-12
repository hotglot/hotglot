//! Translation services. Each one turns text into a `Translation`.
//!
//! Errors are short codes the page turns into words: "net", "timeout",
//! "rate", "busy", "key", "nokey", "quota", "model", "nomodel", "nourl",
//! "refusal", "parse", "engine", "http:<status>", "api:<the service's message>".
//! What reaches the page is "<engine>|<code>", so it can say which service failed.

mod ai;
mod claude;
mod deepl;
mod google;
mod libre;
mod microsoft;
mod names;
mod openai;

use std::sync::OnceLock;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::keys;
use crate::settings::Settings;

/// Every service, by the id the settings use.
pub const ENGINES: [&str; 8] = [
    "google",
    "gcloud",
    "microsoft",
    "deepl",
    "libre",
    "claude",
    "openai",
    "ollama",
];

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Translation {
    pub text: String,
    /// Language of the original: detected, or as asked ("auto" if the service
    /// did not say).
    pub source: String,
    /// Language of `text`: the one asked for, or the second one when the
    /// original already was in it.
    pub target: String,
    /// Dictionary variants for a single word (Google only).
    pub dict: Vec<DictEntry>,
    /// The service that translated.
    pub engine: String,
    /// The main service failed with this "<engine>|<code>" and `engine` is
    /// the fallback one.
    pub fallback_error: Option<String>,
}

#[derive(Serialize)]
pub struct DictEntry {
    /// Part of speech, in the interface language.
    pub pos: String,
    pub terms: Vec<String>,
}

/// A model the service offers (AI services).
#[derive(Serialize)]
pub struct Model {
    pub id: String,
    pub name: String,
}

/// One translation job, as a service sees it.
pub struct Req<'a> {
    pub text: &'a str,
    /// Language of the text, or "auto".
    pub from: &'a str,
    pub to: &'a str,
    /// The text may already be in `to`: then translate into this one. Only AI
    /// services act on it themselves; for the rest `with_second` asks again.
    pub second: Option<&'a str>,
    /// Interface language: Google names parts of speech in it.
    pub ui: &'a str,
}

/// Translates with the service from the settings, or with `only` (the
/// "Check" button: no fallback). When the main service fails and a fallback
/// one is set, that one translates and the result keeps the first error.
pub fn translate(
    s: &Settings,
    text: &str,
    from: &str,
    to: &str,
    second: &str,
    ui: &str,
    only: Option<&str>,
) -> Result<Translation, String> {
    let main = only.unwrap_or(&s.engine);
    let error = match with_second(main, s, text, from, to, second, ui) {
        Ok(t) => return Ok(t),
        Err(e) => format!("{main}|{e}"),
    };
    let fallback = s.fallback.as_str();
    if only.is_some() || fallback.is_empty() || fallback == main {
        return Err(error);
    }
    // When both fail, the main service's error is the one worth fixing.
    let mut t = with_second(fallback, s, text, from, to, second, ui).map_err(|_| error.clone())?;
    t.fallback_error = Some(error);
    Ok(t)
}

/// The models an AI service offers.
pub fn models(engine: &str, s: &Settings) -> Result<Vec<Model>, String> {
    let list = || match engine {
        "claude" => claude::models(&claude::Api::new(s)?),
        "openai" => openai::models(&openai::Server::openai(s)),
        "ollama" => openai::ollama_models(&s.ollama_url),
        _ => Ok(Vec::new()),
    };
    list().map_err(|e| format!("{engine}|{e}"))
}

/// The AI services' instructions for Settings: the default rules, and the
/// whole text the model would get for a translation into `to`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiPrompt {
    pub default_rules: &'static str,
    pub full: String,
}

pub fn ai_prompt(s: &Settings, to: &str, second: &str) -> AiPrompt {
    let second = (!second.is_empty() && !same_lang(second, to)).then_some(second);
    let r = Req {
        text: "",
        from: "auto",
        to,
        second,
        ui: "en",
    };
    AiPrompt {
        default_rules: ai::DEFAULT_RULES,
        full: ai::instructions(&r, &s.ai_prompt),
    }
}

/// `second`: when the text turns out to be in `to` already, translate into
/// it instead (empty: never).
fn with_second(
    engine: &str,
    s: &Settings,
    text: &str,
    from: &str,
    to: &str,
    second: &str,
    ui: &str,
) -> Result<Translation, String> {
    let second = (from == "auto" && !second.is_empty() && !same_lang(second, to)).then_some(second);
    let mut t = run(
        engine,
        s,
        &Req {
            text,
            from,
            to,
            second,
            ui,
        },
    )?;
    if let Some(second) = second {
        if same_lang(&t.source, to) && same_lang(&t.target, to) {
            let source = t.source.clone();
            t = run(
                engine,
                s,
                &Req {
                    text,
                    from: &source,
                    to: second,
                    second: None,
                    ui,
                },
            )?;
        }
    }
    t.engine = engine.to_string();
    Ok(t)
}

fn run(engine: &str, s: &Settings, r: &Req) -> Result<Translation, String> {
    match engine {
        "google" => google::free(r),
        "gcloud" => google::cloud(&key(engine)?, r),
        "microsoft" => microsoft::translate(&key(engine)?, s.microsoft_region.trim(), r),
        "deepl" => deepl::translate(&key(engine)?, r),
        "libre" => libre::translate(&s.libre_url, keys::get(engine).as_deref(), r),
        "claude" => claude::translate(
            &claude::Api::new(s)?,
            s.claude_model.trim(),
            &s.ai_prompt,
            r,
        ),
        "openai" => openai::translate(&openai::Server::openai(s), r),
        "ollama" => openai::translate(&openai::Server::ollama(s), r),
        _ => Err("engine".into()),
    }
}

fn key(engine: &str) -> Result<String, String> {
    keys::get(engine).ok_or_else(|| "nokey".to_string())
}

// ---------- languages ----------

pub(crate) fn same_lang(a: &str, b: &str) -> bool {
    base(a) == base(b)
}

/// "zh-CN" → "zh"; Google still answers "iw" for Hebrew.
fn base(code: &str) -> String {
    let b = code
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match b.as_str() {
        "iw" => "he".into(),
        "jw" => "jv".into(),
        "nb" | "nn" => "no".into(),
        "fil" => "tl".into(),
        _ => b,
    }
}

/// A language code from any service, as the language list writes it:
/// "zh-Hans" → "zh-CN", "NB" → "no", "en-US" → "en".
pub(crate) fn normalize(code: &str) -> String {
    let lower = code.trim().replace('_', "-").to_ascii_lowercase();
    let (b, rest) = lower.split_once('-').unwrap_or((&lower, ""));
    match b {
        "zh" if rest.starts_with("hant") || matches!(rest, "tw" | "hk" | "mo") => "zh-TW".into(),
        "zh" => "zh-CN".into(),
        "nb" | "nn" => "no".into(),
        "iw" => "he".into(),
        "jw" => "jv".into(),
        "fil" => "tl".into(),
        _ => b.to_string(),
    }
}

// ---------- HTTP ----------

/// `slow`: AI services, which may think for a while (and a local model may
/// first have to load).
fn agent(slow: bool) -> &'static ureq::Agent {
    static FAST: OnceLock<ureq::Agent> = OnceLock::new();
    static SLOW: OnceLock<ureq::Agent> = OnceLock::new();
    let make = |secs| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(secs)))
            // Error answers are read too: services explain what went wrong.
            .http_status_as_error(false)
            .user_agent(concat!(
                "Mozilla/5.0 (compatible; Hotglot/",
                env!("CARGO_PKG_VERSION"),
                ")"
            ))
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .into()
    };
    if slow {
        SLOW.get_or_init(|| make(180))
    } else {
        FAST.get_or_init(|| make(20))
    }
}

/// The JSON of a successful answer, or an error code. `special` turns a
/// service's own statuses into codes first (it gets the status and the
/// service's error message).
fn reply(
    res: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    special: impl Fn(u16, &str) -> Option<String>,
) -> Result<Value, String> {
    let mut resp = res.map_err(net_error)?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().map_err(net_error)?;
    if (200..300).contains(&status) {
        return serde_json::from_str(&body).map_err(|_| "parse".to_string());
    }
    let msg = error_message(&body);
    if let Some(code) = special(status, &msg) {
        return Err(code);
    }
    Err(match status {
        401 => "key".into(),
        429 => "rate".into(),
        400 | 403 | 413 | 422 if !msg.is_empty() => format!("api:{msg}"),
        403 => "key".into(),
        _ => format!("http:{status}"),
    })
}

fn net_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "timeout".into(),
        _ => "net".into(),
    }
}

/// What the service said went wrong: "error.message", "error", "message" or
/// "detail" of its JSON answer.
fn error_message(body: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(body) else {
        return String::new();
    };
    ["/error/message", "/error", "/message", "/detail"]
        .iter()
        .find_map(|p| v.pointer(p).and_then(Value::as_str))
        .map(|s| s.chars().take(300).collect())
        .unwrap_or_default()
}

/// A server address the user typed: "localhost:5000" → "http://localhost:5000".
fn base_url(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    if url.is_empty() || url.contains("://") {
        url.to_string()
    } else {
        format!("http://{url}")
    }
}

/// The address is on `domain` or a subdomain of it ("eu.api.openai.com"). A
/// match anywhere in the text would also take "api.openai.com.example.net"
/// for OpenAI's server.
fn on_host(url: &str, domain: &str) -> bool {
    let url = base_url(url);
    let rest = url.split_once("://").map_or(url.as_str(), |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host_port.split(':').next().unwrap_or(""),
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|sub| sub.ends_with('.'))
}

// ---------- long text ----------

/// The translators take about 5000 characters per request.
const CHUNK: usize = 4500;

/// Translates piece by piece; `f` gives the translation of a piece and the
/// language it found.
fn by_pieces(
    r: &Req,
    max: usize,
    mut f: impl FnMut(&str) -> Result<(String, Option<String>), String>,
) -> Result<Translation, String> {
    let mut out = Translation {
        source: r.from.to_string(),
        target: r.to.to_string(),
        ..Default::default()
    };
    for (piece, sep) in split(r.text, max) {
        if !piece.trim().is_empty() {
            let (text, detected) = f(piece)?;
            out.text.push_str(&text);
            if out.source == "auto" {
                if let Some(d) = detected.filter(|d| !d.is_empty()) {
                    out.source = d;
                }
            }
        }
        out.text.push_str(sep);
    }
    if out.text.trim().is_empty() && !r.text.trim().is_empty() {
        return Err("parse".into());
    }
    Ok(out)
}

/// Splits long text into pieces of at most `max` characters, at line breaks,
/// sentence ends or spaces; each piece comes with the separator that followed it.
fn split(text: &str, max: usize) -> Vec<(&str, &'static str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while rest.chars().count() > max {
        let limit = rest.char_indices().nth(max).map_or(rest.len(), |(i, _)| i);
        let head = &rest[..limit];
        let (cut, skip, sep) = if let Some(i) = head.rfind('\n').filter(|&i| i > 0) {
            (i, 1, "\n")
        } else if let Some(i) = head.rfind(". ").filter(|&i| i > 0) {
            (i + 1, 1, " ")
        } else if let Some(i) = head.rfind(' ').filter(|&i| i > 0) {
            (i, 1, " ")
        } else {
            (limit, 0, "")
        };
        out.push((&rest[..cut], sep));
        rest = &rest[cut + skip..];
    }
    out.push((rest, ""));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_is_compared_whole() {
        for url in [
            "https://api.openai.com/v1",
            "api.openai.com",
            "HTTPS://API.OpenAI.com:443/v1/",
            "https://eu.api.openai.com/v1",
            "https://user@api.openai.com./v1",
        ] {
            assert!(on_host(url, "api.openai.com"), "{url}");
        }
        for url in [
            "https://api.openai.com.example.net/v1",
            "https://example.net/api.openai.com",
            "https://example.net/?u=api.openai.com",
            "https://api.openai.com@example.net/v1",
            "https://notapi.openai.com/v1",
            "http://localhost:1234/v1",
            "http://[::1]:8080",
            "",
        ] {
            assert!(!on_host(url, "api.openai.com"), "{url}");
        }
    }

    #[test]
    fn short_text_is_one_piece() {
        assert_eq!(split("Hello world", 100), vec![("Hello world", "")]);
    }

    #[test]
    fn long_text_splits_at_lines_and_keeps_everything() {
        let text = "one two three\nfour five six\nseven";
        let parts = split(text, 16);
        assert!(parts.iter().all(|(p, _)| p.chars().count() <= 16));
        let joined: String = parts.iter().map(|(p, s)| format!("{p}{s}")).collect();
        assert_eq!(joined, text);
    }

    #[test]
    fn languages_compare_by_base() {
        assert!(same_lang("zh-CN", "zh"));
        assert!(same_lang("iw", "he"));
        assert!(same_lang("nb", "no"));
        assert!(!same_lang("uk", "ru"));
    }

    #[test]
    fn codes_from_services_match_the_list() {
        assert_eq!(normalize("ZH-HANS"), "zh-CN");
        assert_eq!(normalize("zh-Hant-TW"), "zh-TW");
        assert_eq!(normalize("zh"), "zh-CN");
        assert_eq!(normalize("NB"), "no");
        assert_eq!(normalize("en-US"), "en");
        assert_eq!(normalize("pt_BR"), "pt");
        assert_eq!(normalize("fil"), "tl");
        assert_eq!(normalize("UK"), "uk");
    }

    #[test]
    fn typed_addresses_get_a_scheme() {
        assert_eq!(base_url("localhost:5000/"), "http://localhost:5000");
        assert_eq!(
            base_url(" https://example.com/v1 "),
            "https://example.com/v1"
        );
    }

    #[test]
    fn service_errors_are_read() {
        assert_eq!(
            error_message(r#"{"error":{"type":"x","message":"bad model"}}"#),
            "bad model"
        );
        assert_eq!(
            error_message(r#"{"error":"Visit the portal"}"#),
            "Visit the portal"
        );
        assert_eq!(error_message(r#"{"message":"Quota"}"#), "Quota");
        assert_eq!(error_message("<html>"), "");
    }
}
