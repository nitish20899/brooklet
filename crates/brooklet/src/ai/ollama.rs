//! Ollama: models that run on this computer, so nothing in the prompt leaves it. Its own API is used
//! rather than its OpenAI-compatible one because only this one lets a request ask for a context window
//! big enough to hold the transactions; Ollama's default window is small and silently drops the rest.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::util::{clean, fail, problem, reach};
use super::{Config, Model, Question, Said, Usage, count};
use crate::app::App;
use crate::error::Res;
use crate::js;
use crate::jsre::re;

/// tokens; more than this needs more memory than most computers have
pub const WINDOWS: [usize; 3] = [8192, 16384, 32768];
static EMBED: LazyLock<Regex> = LazyLock::new(|| re("embed", "i"));

fn url(cfg: &Config, tail: &str) -> String {
    let base = if cfg.base_url.is_empty() {
        "http://127.0.0.1:11434"
    } else {
        &cfg.base_url
    };
    format!("{}{tail}", base.trim_end_matches('/'))
}

pub async fn models(app: &App, cfg: &Config) -> Res<Vec<Model>> {
    let at = url(cfg, "/api/tags");
    let res = reach(cfg, app.http.get(&at), &at, 8000).await?;
    if !res.ok() {
        return Err(problem(cfg, res.status, res.json.as_ref()));
    }
    let json = res.json.unwrap_or(Value::Null);
    Ok(js::at(&json, "models")
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter_map(|m| {
            js::at(m, "name")
                .as_str()
                .filter(|name| !EMBED.is_match(name))
                .map(|name| (name, m))
        })
        .map(|(name, m)| {
            let size = js::get(js::at(m, "details"), "parameter_size").filter(|s| js::truthy(s));
            let label = match size {
                Some(size) => format!("{name} · {}", js::string(Some(size))),
                None => name.to_string(),
            };
            Model {
                id: name.to_string(),
                label,
                first: None,
                efforts: Vec::new(),
            }
        })
        .collect())
}

/// Roughly how many tokens a prompt is: generous, since running out of window loses the start of it.
pub fn tokens(text: &str) -> usize {
    js::len(text).div_ceil(3)
}

pub async fn ask(app: &App, cfg: &Config, req: &Question<'_>) -> Res<Said> {
    if req.model.is_empty() {
        return Err(fail(
            400,
            "Pick one of your Ollama models in Settings > AI first.",
            "AI_NO_MODEL",
        ));
    }
    let need =
        tokens(req.system) + req.messages.iter().map(|m| tokens(&m.text)).sum::<usize>() + 2500;
    let window = WINDOWS
        .iter()
        .copied()
        .find(|w| *w >= need)
        .unwrap_or(WINDOWS[WINDOWS.len() - 1]);
    let mut messages = vec![json!({ "role": "system", "content": req.system })];
    messages.extend(
        req.messages
            .iter()
            .map(|m| json!({ "role": m.role, "content": m.text })),
    );
    let body = json!({ "model": req.model, "stream": false, "messages": messages, "options": { "num_ctx": window } });
    // A local model on an ordinary computer can take minutes to read a long prompt.
    let at = url(cfg, "/api/chat");
    let request = app
        .http
        .post(&at)
        .header("Content-Type", "application/json")
        .body(js::stringify(&body));
    let res = reach(cfg, request, &at, req.seconds.unwrap_or(0).max(600) * 1000).await?;
    if !res.ok() {
        if res.status == 404 {
            return Err(fail(
                404,
                format!(
                    "Ollama does not have the model \"{0}\". Download it with \"ollama pull {0}\", or pick another in Settings > AI.",
                    req.model
                ),
                "AI_NO_MODEL",
            ));
        }
        return Err(problem(cfg, res.status, res.json.as_ref()));
    }
    let json = res.json.unwrap_or(Value::Null);
    let content = Some(js::at(&json, "message"))
        .filter(|m| js::truthy(m))
        .map(|m| js::string_or_blank(js::get(m, "content")))
        .unwrap_or_default();
    let text = clean(&content);
    if text.is_empty() {
        return Err(fail(
            502,
            "The model returned an empty answer. Try again, or pick another model.",
            "AI_ERROR",
        ));
    }
    Ok(Said {
        text,
        model: Some(req.model.to_string()),
        effort: None,
        usage: Some(Usage {
            input: count(js::get(&json, "prompt_eval_count")),
            output: count(js::get(&json, "eval_count")),
            thinking: 0.0,
            cached: 0.0,
        }),
        seconds: None,
    })
}
