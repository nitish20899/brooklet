//! Any service that speaks the OpenAI chat-completions format: OpenAI itself, Google Gemini, OpenRouter,
//! Groq, Mistral and others in the cloud, and LM Studio, llama.cpp or vLLM on this computer. One request
//! in, one answer out; nothing is streamed and the model is given no tools.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::util::{Reply, clean, fail, problem, reach};
use super::{Config, Model, Question, Said, Usage, count};
use crate::app::App;
use crate::error::Res;
use crate::js;
use crate::jsre::re;

// Names that are plainly not chat models, left out of the picker.
static NOT_CHAT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"embed|whisper|tts|dall-e|image|moderation|audio|realtime|transcri|rerank|sora|veo|imagen|aqa|guard|speech|ocr",
        "i",
    )
});
pub const EFFORTS: [&str; 3] = ["low", "medium", "high"];

fn url(cfg: &Config, tail: &str) -> String {
    format!("{}{tail}", cfg.base_url.trim_end_matches('/'))
}

fn with_headers(cfg: &Config, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    let request = request.header("Content-Type", "application/json");
    if cfg.key.is_empty() {
        request
    } else {
        request.header("Authorization", format!("Bearer {}", cfg.key))
    }
}

pub async fn models(app: &App, cfg: &Config) -> Res<Vec<Model>> {
    let at = url(cfg, "/models");
    let res = reach(cfg, with_headers(cfg, app.http.get(&at)), &at, 20000).await?;
    if !res.ok() {
        return Err(problem(cfg, res.status, res.json.as_ref()));
    }
    let listed = match &res.json {
        Some(Value::Array(list)) => list.as_slice(),
        Some(json) => js::at(json, "data")
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]),
        None => &[],
    };
    let mut list: Vec<(&str, &Value)> = listed
        .iter()
        .filter_map(|m| {
            js::at(m, "id")
                .as_str()
                .filter(|id| !NOT_CHAT.is_match(id))
                .map(|id| (id, m))
        })
        .collect();
    // The newest first, and by name among those made at the same time.
    list.sort_by(|a, b| {
        count(js::get(b.1, "created"))
            .total_cmp(&count(js::get(a.1, "created")))
            .then_with(|| js::locale_compare(a.0, b.0))
    });
    Ok(list
        .into_iter()
        .take(400)
        .map(|(id, m)| {
            let id = id.strip_prefix("models/").unwrap_or(id); // Gemini lists "models/gemini-…" and takes either form
            let label = js::at(m, "name")
                .as_str()
                .filter(|name| js::len(name) < 60)
                .unwrap_or(id);
            Model {
                id: id.to_string(),
                label: label.to_string(),
                first: None,
                efforts: Vec::new(),
            }
        })
        .collect())
}

pub async fn ask(app: &App, cfg: &Config, req: &Question<'_>) -> Res<Said> {
    if req.model.is_empty() {
        return Err(fail(
            400,
            format!("Pick a model for {} in Settings > AI first.", cfg.label),
            "AI_NO_MODEL",
        ));
    }
    let mut messages = vec![json!({ "role": "system", "content": req.system })];
    messages.extend(
        req.messages
            .iter()
            .map(|m| json!({ "role": m.role, "content": m.text })),
    );
    let mut body = json!({ "model": req.model, "messages": messages, "stream": false });
    let effort = if EFFORTS.contains(&req.effort) {
        req.effort
    } else {
        ""
    };
    if !effort.is_empty() {
        body["reasoning_effort"] = json!(effort);
    }
    let at = url(cfg, "/chat/completions");
    let timeout = req.seconds.filter(|s| *s != 0).unwrap_or(170) * 1000;
    let send = |body: &Value| {
        reach(
            cfg,
            with_headers(cfg, app.http.post(&at)).body(js::stringify(body)),
            &at,
            timeout,
        )
    };
    let mut res: Reply = send(&body).await?;
    let mut used = effort;
    // Many models take no thinking effort and refuse the request outright: ask again without it.
    if res.status == 400 && !effort.is_empty() {
        if let Some(fields) = body.as_object_mut() {
            fields.shift_remove("reasoning_effort");
        }
        res = send(&body).await?;
        used = "";
    }
    if !res.ok() {
        return Err(problem(cfg, res.status, res.json.as_ref()));
    }
    let json = res.json.unwrap_or(Value::Null);
    let choice = js::at(&json, "choices")
        .as_array()
        .and_then(|list| list.first())
        .filter(|c| js::truthy(c));
    let content = choice
        .map(|c| js::at(c, "message"))
        .filter(|m| js::truthy(m))
        .map(|m| js::get(m, "content"));
    let text = match content {
        None => String::new(),
        Some(Some(Value::Array(parts))) => parts
            .iter()
            .map(|p| js::at(p, "text").as_str().unwrap_or(""))
            .collect(),
        Some(other) => js::string_or_blank(other),
    };
    let text = clean(&text);
    if text.is_empty() {
        if choice.is_some_and(|c| js::at(c, "finish_reason").as_str() == Some("content_filter")) {
            return Err(fail(
                422,
                "The model declined to answer that.",
                "AI_REFUSED",
            ));
        }
        return Err(fail(
            502,
            "The model returned an empty answer. Try again, or pick another model.",
            "AI_ERROR",
        ));
    }
    let u = js::at(&json, "usage");
    Ok(Said {
        text,
        model: Some(req.model.to_string()),
        effort: Some(used.to_string()).filter(|e| !e.is_empty()),
        usage: Some(Usage {
            input: count(js::get(u, "prompt_tokens")),
            output: count(js::get(u, "completion_tokens")),
            thinking: count(js::get(
                js::at(u, "completion_tokens_details"),
                "reasoning_tokens",
            )),
            cached: count(js::get(js::at(u, "prompt_tokens_details"), "cached_tokens")),
        }),
        seconds: None,
    })
}
