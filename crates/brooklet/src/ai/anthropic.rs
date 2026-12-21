//! Anthropic's Claude models, through Anthropic's own SDK. The long first part of every request, the
//! instructions and your figures, is marked for prompt caching, so a follow-up question in the same chat
//! costs a fraction of the first.

use std::time::Duration;

use anthropic::error::{ApiErrorKind, RequestError};
use anthropic::types::beta::messages as beta;
use anthropic::types::messages as stable;
use anthropic::types::models::ModelListParams;
use anthropic::{CallError, Client, ClientBuilder, StreamError};
use serde_json::Value;

use super::util::{clean, fail, short};
use super::{Config, Model, Question, Said, Usage};
use crate::error::{Fail, Res};
use crate::js;

pub const MAIN: &str = "claude-opus-5-5";
pub const SMALL: &str = "claude-haiku-5-5";
pub const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
// On these models a safety classifier can decline a request. With fallbacks on, Anthropic re-runs a
// declined request on another model inside the same call instead of leaving the question unanswered.
const WITH_FALLBACK: [&str; 5] = [
    "claude-fable-5-2",
    "claude-fable-5-1",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
];
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

// With no key saved in Settings, the SDK looks for credentials itself: the ANTHROPIC_API_KEY
// environment variable, or a sign-in made with Anthropic's `ant auth login`.
fn client(cfg: &Config) -> Res<Client> {
    // Like the rest of the app's requests, these go straight out rather than through a system proxy.
    let mut builder = ClientBuilder::from_env()
        .max_retries(2)
        .timeout(Duration::from_secs(10 * 60))
        .no_proxy();
    if !cfg.key.is_empty() {
        builder = builder.api_key(cfg.key.as_str());
    }
    if !cfg.base_url.is_empty() {
        builder = builder.base_url(cfg.base_url.as_str());
    }
    builder.build().map_err(|_| no_key())
}

fn no_key() -> Fail {
    fail(
        401,
        "Anthropic needs an API key. Add one in Settings > AI.",
        "AI_KEY",
    )
}

// JSON over several lines, two spaces a level, the way JavaScript lays it out.
fn laid_out(v: &Value, depth: usize, out: &mut String) {
    let pad = |n: usize| "  ".repeat(n);
    match v {
        Value::Array(list) if !list.is_empty() => {
            out.push_str("[\n");
            for (i, x) in list.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                laid_out(x, depth + 1, out);
                out.push_str(if i + 1 < list.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        Value::Object(map) if !map.is_empty() => {
            out.push_str("{\n");
            for (i, (k, x)) in map.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&js::stringify(&Value::String(k.clone())));
                out.push_str(": ");
                laid_out(x, depth + 1, out);
                out.push_str(if i + 1 < map.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        other => out.push_str(&js::stringify(other)),
    }
}

/// What Anthropic said about a refused request, kept short. It is put together the way Anthropic's SDK
/// for JavaScript words its errors, so the message reads as it always has: the status, what Anthropic
/// said, then in brackets the request's id, the path and the kind of error.
/// `event` is an error sent inside an answer that had already started: it has no status of its own.
fn said(
    status: Option<u16>,
    raw: &str,
    request_id: Option<&str>,
    path: &str,
    event: bool,
) -> String {
    let parsed: Option<Value> = serde_json::from_str(raw).ok();
    // What stands for the body, and the plain text to fall back on when the body is not JSON.
    let (error, text): (Option<Value>, Option<&str>) = if event {
        let body = parsed
            .filter(|v| !v.is_null())
            .unwrap_or_else(|| Value::String(raw.to_string()));
        (Some(body), None)
    } else {
        let usable = parsed.as_ref().is_some_and(js::truthy);
        (parsed, if usable { None } else { Some(raw) })
    };
    let inner = error.as_ref().and_then(|e| js::get(e, "error"));
    let within = |key: &str| inner.and_then(|e| js::get(e, key));
    let api_message = within("message")
        .and_then(Value::as_str)
        .filter(|m| !m.is_empty());
    let own_message = error
        .as_ref()
        .and_then(|e| js::get(e, "message"))
        .filter(|m| js::truthy(m));
    let msg: Option<String> = match (api_message, own_message, &error) {
        (Some(message), _, _) => Some(message.to_string()),
        (None, Some(Value::String(message)), _) => Some(message.clone()),
        (None, Some(other), _) => Some(js::stringify(other)),
        (None, None, Some(error)) if js::truthy(error) => Some(js::stringify(error)),
        _ => text.map(str::to_string),
    };
    let details = within("details").filter(|d| !d.is_null());
    let word = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let asked = request_id
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .or_else(|| word(error.as_ref().and_then(|e| js::get(e, "request_id"))));
    let values: Vec<String> = [
        (
            "error_code",
            word(details.and_then(|d| js::get(d, "error_code"))),
        ),
        ("request_id", asked),
        ("path", Some(path.to_string()).filter(|p| !p.is_empty())),
        ("type", word(within("type"))),
    ]
    .into_iter()
    .filter_map(|(label, value)| value.map(|value| format!("{label}: {value}")))
    .collect();
    let mut suffix = if values.is_empty() {
        String::new()
    } else {
        format!(" ({})", values.join(", "))
    };
    // Details that say more than a code are shown in full after a message of Anthropic's own.
    let more = details.is_some_and(|d| {
        d.as_object()
            .is_none_or(|fields| fields.keys().any(|k| k != "error_code"))
    });
    if let (Some(_), true, Some(details)) = (api_message, more, details) {
        suffix.push_str("\n\n");
        laid_out(details, 0, &mut suffix);
    }
    let msg = msg.filter(|m| !m.is_empty());
    short(&match (status, msg) {
        (Some(status), Some(msg)) => format!("{status} {msg}{suffix}"),
        (Some(status), None) => format!("{status} status code (no body){suffix}"),
        (None, Some(msg)) => format!("{msg}{suffix}"),
        (None, None) => format!("(no status code or body){suffix}"),
    })
}

// The path a question is sent to, with whatever comes before it in an address of your own.
fn messages_path(cfg: &Config) -> String {
    let before = url::Url::parse(&cfg.base_url)
        .map(|base| base.path().trim_end_matches('/').to_string())
        .unwrap_or_default();
    format!("{before}/v1/messages")
}

fn refused(detail: &str) -> Fail {
    fail(
        502,
        format!("Anthropic refused the request ({detail})."),
        "AI_ERROR",
    )
}

fn too_slow() -> Fail {
    fail(
        504,
        "Claude took too long to answer. Try a lower thinking effort or a shorter question.",
        "AI_TIMEOUT",
    )
}

fn unreachable() -> Fail {
    fail(
        502,
        "Could not reach Anthropic. Check your internet connection.",
        "AI_UNREACHABLE",
    )
}

fn told(e: &anthropic::error::ApiError) -> String {
    said(
        Some(e.status().as_u16()),
        e.raw_body(),
        e.request_id(),
        e.path(),
        false,
    )
}

// The SDK's kinds of error, most specific first, put in words a person can act on.
fn explain(e: CallError) -> Fail {
    match e {
        CallError::Api(e) => match e.kind() {
            ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied => fail(
                401,
                "Anthropic did not accept the API key. Check it in Settings > AI.",
                "AI_KEY",
            ),
            ApiErrorKind::NotFound => fail(
                404,
                "Anthropic does not know that model. Pick another in Settings > AI.",
                "AI_NO_MODEL",
            ),
            ApiErrorKind::RateLimit => fail(
                429,
                "Anthropic says you have hit a rate or spending limit. Wait a moment, or check your account with them.",
                "AI_LIMIT",
            ),
            ApiErrorKind::BadRequest => refused(&told(&e)),
            _ if e.status().as_u16() >= 500 => fail(
                502,
                "Anthropic is having trouble right now. Try again in a moment.",
                "AI_ERROR",
            ),
            _ => refused(&told(&e)),
        },
        CallError::Timeout(_) => too_slow(),
        CallError::Connection(_) => unreachable(),
        CallError::Request(RequestError::MissingCredentials { .. }) => no_key(),
        other => Fail::internal(other.to_string()),
    }
}

// The same for an error that arrives after the answer has started.
fn explain_stream(e: StreamError, path: &str) -> Fail {
    match e {
        StreamError::Event(event) => refused(&said(
            None,
            event.raw_body(),
            event.request_id(),
            path,
            true,
        )),
        StreamError::Timeout(_) => too_slow(),
        StreamError::Connection(_) => unreachable(),
        other => Fail::internal(other.to_string()),
    }
}

pub async fn models(cfg: &Config) -> Res<Vec<Model>> {
    let c = client(cfg)?;
    let mut out = Vec::new();
    // Each model is read field by field, so one this version of the SDK has not met is still listed.
    let mut listed = c
        .models()
        .list(ModelListParams::new())
        .unvalidated()
        .auto_pager();
    while let Some(m) = listed.try_next().await.map_err(explain)? {
        let Ok(id) = m.id() else { continue };
        let effort = m
            .capabilities()
            .ok()
            .flatten()
            .and_then(|c| c.effort().ok());
        let efforts = match effort {
            Some(effort) if effort.supported().unwrap_or(false) => {
                let takes = |level: &str| -> bool {
                    let support = match level {
                        "low" => effort.low().ok(),
                        "medium" => effort.medium().ok(),
                        "high" => effort.high().ok(),
                        "xhigh" => effort.xhigh().ok().flatten(),
                        _ => effort.max().ok(),
                    };
                    support.and_then(|s| s.supported().ok()).unwrap_or(false)
                };
                LEVELS
                    .iter()
                    .filter(|level| takes(level))
                    .map(|level| level.to_string())
                    .collect()
            }
            _ => Vec::new(),
        };
        let label = m
            .display_name()
            .ok()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| id.clone());
        out.push(Model {
            id,
            label,
            first: None,
            efforts,
        });
        if out.len() >= 200 {
            break;
        }
    }
    Ok(out)
}

// The finished message, whichever of the two forms of the API it came through.
struct Got {
    refused: bool,
    text: String,
    model: String,
    input: i64,
    output: i64,
    cache_read: i64,
    cache_creation: i64,
}

enum Trouble {
    Call(CallError),
    Stream(StreamError),
}

// One request. It is streamed and gathered into one message, so a long answer never runs into a request
// timeout. Dropping it (the page's Stop button) ends the request.
async fn send(c: &Client, req: &Question<'_>, model: &str, effort: &str) -> Result<Got, Trouble> {
    if WITH_FALLBACK.contains(&model) {
        let system = beta::BetaTextBlockParam::new(req.system)
            .cache_control(beta::BetaCacheControl::ephemeral());
        let turns = req.messages.iter().map(|m| {
            if m.role == "assistant" {
                beta::BetaMessageParam::assistant(m.text.as_str())
            } else {
                beta::BetaMessageParam::user(m.text.as_str())
            }
        });
        let mut params = beta::MessageCreateParams::new(model, turns, 16000)
            .system([system])
            .add_beta(FALLBACK_BETA)
            .fallbacks(beta::BetaFallbacksParam::Default);
        if !effort.is_empty() {
            params = params.output_config(beta::BetaOutputConfig::new().effort(beta_level(effort)));
        }
        let stream = c
            .beta()
            .messages()
            .create_stream(params)
            .accumulate()
            .await
            .map_err(Trouble::Call)?;
        let msg = stream.final_message().await.map_err(Trouble::Stream)?;
        Ok(Got {
            refused: matches!(msg.stop_reason, Some(beta::BetaStopReason::Refusal)),
            text: msg.text(),
            model: msg.model.as_ref().to_string(),
            input: msg.usage.input_tokens,
            output: msg.usage.output_tokens,
            cache_read: msg.usage.cache_read_input_tokens.unwrap_or(0),
            cache_creation: msg.usage.cache_creation_input_tokens.unwrap_or(0),
        })
    } else {
        let system = stable::TextBlockParam::new(req.system)
            .cache_control(stable::CacheControl::ephemeral());
        let turns = req.messages.iter().map(|m| {
            if m.role == "assistant" {
                stable::MessageParam::assistant(m.text.as_str())
            } else {
                stable::MessageParam::user(m.text.as_str())
            }
        });
        let mut params = stable::MessageCreateParams::new(model, turns, 16000).system([system]);
        if !effort.is_empty() {
            params = params.output_config(stable::OutputConfig::new().effort(level(effort)));
        }
        let stream = c
            .messages()
            .create_stream(params)
            .accumulate()
            .await
            .map_err(Trouble::Call)?;
        let msg = stream.final_message().await.map_err(Trouble::Stream)?;
        Ok(Got {
            refused: matches!(msg.stop_reason, Some(stable::StopReason::Refusal)),
            text: msg.text(),
            model: msg.model.as_ref().to_string(),
            input: msg.usage.input_tokens,
            output: msg.usage.output_tokens,
            cache_read: msg.usage.cache_read_input_tokens.unwrap_or(0),
            cache_creation: msg.usage.cache_creation_input_tokens.unwrap_or(0),
        })
    }
}

fn level(effort: &str) -> stable::EffortLevel {
    match effort {
        "low" => stable::EffortLevel::Low,
        "medium" => stable::EffortLevel::Medium,
        "high" => stable::EffortLevel::High,
        "xhigh" => stable::EffortLevel::XHigh,
        _ => stable::EffortLevel::Max,
    }
}

fn beta_level(effort: &str) -> beta::BetaEffortLevel {
    match effort {
        "low" => beta::BetaEffortLevel::Low,
        "medium" => beta::BetaEffortLevel::Medium,
        "high" => beta::BetaEffortLevel::High,
        "xhigh" => beta::BetaEffortLevel::XHigh,
        _ => beta::BetaEffortLevel::Max,
    }
}

pub async fn ask(cfg: &Config, req: &Question<'_>) -> Res<Said> {
    let c = client(cfg)?;
    let model = if req.model.is_empty() {
        MAIN
    } else {
        req.model
    };
    // Thinking is left to the model (adaptive); effort sets how deep it goes, on the models that take one.
    let info = req.known.iter().find(|m| m.id == model);
    let effort = if LEVELS.contains(&req.effort)
        && info.is_none_or(|m| m.efforts.iter().any(|e| e == req.effort))
    {
        req.effort
    } else {
        ""
    };

    let mut used = effort;
    let got = match send(&c, req, model, effort).await {
        // A model this app has no listing for may take no effort setting: ask once more without it.
        Err(Trouble::Call(CallError::Api(e)))
            if e.kind() == ApiErrorKind::BadRequest && !effort.is_empty() && info.is_none() =>
        {
            used = "";
            send(&c, req, model, "").await
        }
        other => other,
    };
    let msg = got.map_err(|trouble| match trouble {
        Trouble::Call(e) => explain(e),
        Trouble::Stream(e) => explain_stream(e, &messages_path(cfg)),
    })?;

    if msg.refused {
        return Err(fail(422, "Claude declined to answer that.", "AI_REFUSED"));
    }
    let text = clean(&msg.text);
    if text.is_empty() {
        return Err(fail(
            502,
            "Claude returned an empty answer. Try again.",
            "AI_ERROR",
        ));
    }
    Ok(Said {
        text,
        model: Some(if msg.model.is_empty() {
            model.to_string()
        } else {
            msg.model
        }),
        effort: Some(used.to_string()).filter(|e| !e.is_empty()),
        usage: Some(Usage {
            input: (msg.input + msg.cache_read + msg.cache_creation) as f64,
            output: msg.output as f64,
            thinking: 0.0,
            cached: msg.cache_read as f64,
        }),
        seconds: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each wording here is what Anthropic's SDK for JavaScript (1.23) makes of the same answer.
    #[test]
    fn what_anthropic_said_reads_as_it_always_has() {
        let path = "/proxy/v1/messages";
        let refused =
            |status: u16, body: &str, id: Option<&str>| said(Some(status), body, id, path, false);
        assert_eq!(
            refused(
                400,
                r#"{"type":"error","error":{"type":"invalid_request_error","message":"max_tokens:   too large"}}"#,
                None
            ),
            "400 max_tokens: too large (path: /proxy/v1/messages, type: invalid_request_error)"
        );
        assert_eq!(
            refused(400, "nope, not json", None),
            "400 nope, not json (path: /proxy/v1/messages)"
        );
        assert_eq!(
            refused(400, "", None),
            "400 status code (no body) (path: /proxy/v1/messages)"
        );
        assert_eq!(
            refused(
                413,
                r#"{"type":"error","error":{"type":"request_too_large","message":"Too big"},"request_id":"req_011"}"#,
                None
            ),
            "413 Too big (request_id: req_011, path: /proxy/v1/messages, type: request_too_large)"
        );
        assert_eq!(
            refused(
                400,
                r#"{"type":"error","error":{"type":"invalid_request_error","message":"Bad","details":{"error_code":"E12"}}}"#,
                Some("req_abc")
            ),
            "400 Bad (error_code: E12, request_id: req_abc, path: /proxy/v1/messages, type: invalid_request_error)"
        );
        assert_eq!(
            refused(
                400,
                r#"{"type":"error","error":{"type":"invalid_request_error","message":"Bad","details":{"error_code":"E12","field":"max_tokens","limits":[1,2.5,{"a":null}],"none":{},"list":[]}}}"#,
                None
            ),
            r#"400 Bad (error_code: E12, path: /proxy/v1/messages, type: invalid_request_error) { "error_code": "E12", "field": "max_tokens", "limits": [ 1, 2.5, { "a": null } ], "none": {}, "list": [] }"#
        );
        assert_eq!(
            refused(
                400,
                r#"{"type":"error","error":{"type":"invalid_request_error","message":"","details":"words"}}"#,
                None
            ),
            r#"400 {"type":"error","error":{"type":"invalid_request_error","message":"","details":"words"}} (path: /proxy/v1/messages, type: invalid_request_error)"#
        );
        assert_eq!(
            refused(400, r#"{"message":"top level"}"#, None),
            "400 top level (path: /proxy/v1/messages)"
        );
        assert_eq!(
            refused(400, r#"{"message":{"deep":1}}"#, None),
            r#"400 {"deep":1} (path: /proxy/v1/messages)"#
        );
        assert_eq!(
            refused(422, r#"{"error":"just a string"}"#, None),
            r#"422 {"error":"just a string"} (path: /proxy/v1/messages)"#
        );
        assert_eq!(
            refused(400, "null", None),
            "400 null (path: /proxy/v1/messages)"
        );
        assert_eq!(refused(400, "0", None), "400 0 (path: /proxy/v1/messages)");
        assert_eq!(
            refused(400, r#""text""#, None),
            r#"400 "text" (path: /proxy/v1/messages)"#
        );
        assert_eq!(
            refused(400, "[1,2]", None),
            "400 [1,2] (path: /proxy/v1/messages)"
        );

        // An error sent inside an answer that had already started has no status.
        let late = |body: &str| said(None, body, None, path, true);
        assert_eq!(
            late(r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#),
            "Overloaded (path: /proxy/v1/messages, type: overloaded_error)"
        );
        assert_eq!(
            late("not json at all"),
            r#""not json at all" (path: /proxy/v1/messages)"#
        );
        assert_eq!(late("null"), r#""null" (path: /proxy/v1/messages)"#);
        assert_eq!(
            late(r#"{"type":"error","error":{"details":{"x":1}}}"#),
            r#"{"type":"error","error":{"details":{"x":1}}} (path: /proxy/v1/messages)"#
        );
        assert_eq!(
            late(""),
            "(no status code or body) (path: /proxy/v1/messages)"
        );
    }

    #[test]
    fn anything_that_looks_like_a_key_is_left_out_and_the_path_follows_the_address() {
        assert_eq!(
            said(
                Some(400),
                r#"{"message":"bad key sk-ant-abcdefghijklmnopqrstuvwxyz0123456789"}"#,
                None,
                "/v1/messages",
                false
            ),
            "400 bad key … (path: /v1/messages)"
        );
        let at = |base: &str| {
            messages_path(&Config {
                base_url: base.to_string(),
                ..Config::default()
            })
        };
        assert_eq!(at(""), "/v1/messages");
        assert_eq!(at("http://127.0.0.1:4497"), "/v1/messages");
        assert_eq!(at("https://gateway.example/proxy/"), "/proxy/v1/messages");
    }
}
