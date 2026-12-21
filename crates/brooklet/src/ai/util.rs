//! Shared by the AI providers: errors worded for a person, and one way of making a request.

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde_json::Value;

use super::Config;
use crate::error::{Fail, Res};
use crate::js;
use crate::jsre::re;

pub fn fail(status: u16, message: impl Into<String>, code: &str) -> Fail {
    Fail::coded(status, message, code)
}

static THOUGHT: LazyLock<Regex> = LazyLock::new(|| re(r"<think>[\s\S]*?<\/think>", "i"));
static THOUGHT_END: LazyLock<Regex> = LazyLock::new(|| re(r"^[\s\S]*?<\/think>", "i"));
static LONG_RUN: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9_-]{28,}", ""));
static TOO_LONG: LazyLock<Regex> =
    LazyLock::new(|| re(r"context|too long|too many tokens|maximum.*tokens", "i"));
static ORIGIN: LazyLock<Regex> = LazyLock::new(|| re(r"^(https?:\/\/[^/]+).*$", ""));

/// Some models think out loud inside <think> tags before the answer; only the answer is kept.
pub fn clean(text: &str) -> String {
    let text = THOUGHT.replace_all(text, "");
    let text = THOUGHT_END.replace(&text, "");
    js::trim(&text).to_string()
}

/// What a provider said about a problem, kept short, with anything that looks like a key taken out.
pub fn short(raw: &str) -> String {
    let said = js::squash(raw);
    let said = LONG_RUN.replace_all(&said, "…");
    js::cut(js::trim(&said), 240).to_string()
}

/// What came back from a provider: the HTTP status, and the body if it was JSON.
pub struct Reply {
    pub status: u16,
    pub json: Option<Value>,
}

impl Reply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// One request with a time limit, and with network failures put in plain words. When the page's Stop
/// button closes the request this is part of, the request to the provider is dropped with it.
pub async fn reach(
    cfg: &Config,
    request: reqwest::RequestBuilder,
    url: &str,
    timeout_ms: u64,
) -> Res<Reply> {
    match request
        .timeout(Duration::from_millis(timeout_ms))
        .send()
        .await
    {
        Ok(response) => {
            let status = response.status().as_u16();
            // A body that is not JSON, or that stops arriving, is read as no body at all.
            let json = response
                .bytes()
                .await
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            Ok(Reply { status, json })
        }
        Err(e) if e.is_timeout() => Err(fail(
            504,
            format!(
                "{} took too long to answer. Try a shorter question{}",
                cfg.label,
                if cfg.local {
                    " or a smaller model."
                } else {
                    " or a faster model."
                }
            ),
            "AI_TIMEOUT",
        )),
        Err(_) => {
            let place = ORIGIN.replace(url, "$1");
            if cfg.local {
                Err(fail(
                    503,
                    format!(
                        "Could not reach {} at {place}. Check that it is running on this computer.",
                        cfg.label
                    ),
                    "AI_UNREACHABLE",
                ))
            } else {
                Err(fail(
                    502,
                    format!(
                        "Could not reach {} ({place}). Check your internet connection.",
                        cfg.label
                    ),
                    "AI_UNREACHABLE",
                ))
            }
        }
    }
}

/// Turns a refused request into something a person can act on. The provider's own words are kept short and
/// anything that looks like a key is taken out.
pub fn problem(cfg: &Config, status: u16, json: Option<&Value>) -> Fail {
    let error = json.and_then(|j| js::get(j, "error"));
    let from_error = match error {
        Some(Value::String(s)) => Some(Value::String(s.clone())),
        Some(e) if js::truthy(e) => js::get(e, "message").cloned(),
        other => other.cloned(),
    };
    let raw = js::either(&[
        from_error.as_ref(),
        json.and_then(|j| js::get(j, "message")),
    ])
    .filter(|v| js::truthy(v));
    let said = short(&raw.map_or_else(String::new, |v| js::string(Some(v))));
    let tail = if said.is_empty() {
        String::new()
    } else {
        format!(" ({said})")
    };
    let label = &cfg.label;
    if status == 401 || status == 403 {
        return fail(
            401,
            format!("{label} did not accept the API key. Check it in Settings > AI.{tail}"),
            "AI_KEY",
        );
    }
    if status == 404 {
        return fail(
            404,
            format!(
                "{label} does not know that model or address. Pick another model in Settings > AI.{tail}"
            ),
            "AI_NO_MODEL",
        );
    }
    if status == 429 {
        return fail(
            429,
            format!(
                "{label} says you have hit a rate or spending limit. Wait a moment, or check your account with them.{tail}"
            ),
            "AI_LIMIT",
        );
    }
    if status == 413 || TOO_LONG.is_match(&said) {
        return fail(
            413,
            format!(
                "That was too much for this model to read at once. Pick a model with a larger context, or narrow the dates.{tail}"
            ),
            "AI_TOO_LONG",
        );
    }
    if status >= 500 {
        return fail(
            502,
            format!("{label} is having trouble right now. Try again in a moment.{tail}"),
            "AI_ERROR",
        );
    }
    fail(
        502,
        format!("{label} refused the request.{tail}"),
        "AI_ERROR",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cfg() -> Config {
        Config {
            id: "custom".into(),
            kind: "openai",
            label: "Other".into(),
            local: false,
            key_need: super::super::KeyNeed::Optional,
            ..Config::default()
        }
    }

    #[test]
    fn scratch_work_is_taken_out_of_an_answer() {
        assert_eq!(
            clean("<think>2+2…</think>\nThe answer is 4."),
            "The answer is 4."
        );
        assert_eq!(clean("still thinking</THINK> Done. "), "Done.");
        assert_eq!(clean("  plain  "), "plain");
    }

    #[test]
    fn refusals_are_worded_for_a_person() {
        let e = problem(
            &cfg(),
            401,
            Some(
                &json!({ "error": { "message": "Incorrect API key provided: sk-abcdefghijklmnopqrstuvwxyz0123456789" } }),
            ),
        );
        assert_eq!(
            (e.status, e.code.as_deref(), e.message.as_str()),
            (
                Some(401),
                Some("AI_KEY"),
                "Other did not accept the API key. Check it in Settings > AI. (Incorrect API key provided: …)"
            )
        );
        let e = problem(
            &cfg(),
            400,
            Some(&json!({ "error": "This model's maximum context length is 8192 tokens" })),
        );
        assert_eq!(
            (e.status, e.code.as_deref()),
            (Some(413), Some("AI_TOO_LONG"))
        );
        let e = problem(
            &cfg(),
            500,
            Some(&json!({ "message": "model   overloaded" })),
        );
        assert_eq!(
            e.message,
            "Other is having trouble right now. Try again in a moment. (model overloaded)"
        );
        let e = problem(&cfg(), 400, None);
        assert_eq!(e.message, "Other refused the request.");
        assert_eq!(
            problem(&cfg(), 404, Some(&json!({ "error": { "code": 5 } }))).message,
            "Other does not know that model or address. Pick another model in Settings > AI."
        );
    }
}
