//! The one place the rest of the app asks an AI model anything. It knows which provider the person chose
//! in Settings and hands each request to that provider's adapter, so the chat, the budget suggestions and
//! the filing of new merchants work the same whether the model is in the cloud or on this computer.
//!
//! Every provider answers the same two calls:
//!   models(cfg) -> [Model { id, label, efforts: ["low", …], first }]
//!   ask(cfg, Question { system, messages: [{ role, text }], model, effort, seconds, known }) -> Said { text, model, effort, usage }

pub mod anthropic;
pub mod cli;
pub mod ollama;
pub mod openai;
pub mod util;

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde_json::{Value, json};

use crate::app::{App, Core};
use crate::error::{Fail, Res};
use crate::js;
use crate::jsre::re;
use util::fail;

const EFFORT_LABELS: &[(&str, &str)] = &[
    ("none", "None"),
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
    ("xhigh", "Extra high"),
    ("max", "Max"),
];

pub fn effort_label(id: &str) -> Option<&'static str> {
    EFFORT_LABELS
        .iter()
        .find(|(e, _)| *e == id)
        .map(|(_, label)| *label)
}

fn labelled(id: &str) -> Value {
    json!({ "id": id, "label": effort_label(id).unwrap_or(id) })
}

/// Whether a provider wants an API key: it must have one, it may have one, or it takes none.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum KeyNeed {
    Yes,
    Optional,
    #[default]
    No,
}

pub struct Provider {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    pub local: bool,
    pub key: KeyNeed,
    pub base_url: &'static str,
    /// Whether the person may type the server's address.
    pub url: bool,
    /// Whether the person may say where the program is.
    pub path: bool,
    pub key_at: &'static str,
    pub get_at: &'static str,
    pub blurb: &'static str,
}

/// What Settings > AI offers. `local` providers run on this computer; for the rest, what the app sends goes
/// to that company. key_at is where a person gets a key; get_at is where they get the program.
pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "off",
        label: "Off",
        kind: "off",
        local: false,
        key: KeyNeed::No,
        base_url: "",
        url: false,
        path: false,
        key_at: "",
        get_at: "",
        blurb: "No AI. Everything else works as usual.",
    },
    Provider {
        id: "ollama",
        label: "Ollama",
        kind: "ollama",
        local: true,
        key: KeyNeed::No,
        base_url: "http://127.0.0.1:11434",
        url: true,
        path: false,
        key_at: "",
        get_at: "https://ollama.com/download",
        blurb: "Free models that run on this computer. Nothing leaves it.",
    },
    Provider {
        id: "lmstudio",
        label: "LM Studio",
        kind: "openai",
        local: true,
        key: KeyNeed::No,
        base_url: "http://127.0.0.1:1234/v1",
        url: true,
        path: false,
        key_at: "",
        get_at: "https://lmstudio.ai",
        blurb: "Models that run on this computer, served by LM Studio. Nothing leaves it.",
    },
    Provider {
        id: "anthropic",
        label: "Anthropic (Claude)",
        kind: "anthropic",
        local: false,
        key: KeyNeed::Yes,
        base_url: "",
        url: false,
        path: false,
        key_at: "https://platform.claude.com/settings/keys",
        get_at: "",
        blurb: "Claude models, with your own Anthropic API key.",
    },
    Provider {
        id: "openai",
        label: "OpenAI",
        kind: "openai",
        local: false,
        key: KeyNeed::Yes,
        base_url: "https://api.openai.com/v1",
        url: false,
        path: false,
        key_at: "https://platform.openai.com/api-keys",
        get_at: "",
        blurb: "GPT models, with your own OpenAI API key.",
    },
    Provider {
        id: "gemini",
        label: "Google Gemini",
        kind: "openai",
        local: false,
        key: KeyNeed::Yes,
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        url: false,
        path: false,
        key_at: "https://aistudio.google.com/apikey",
        get_at: "",
        blurb: "Gemini models, with your own Google AI Studio key.",
    },
    Provider {
        id: "openrouter",
        label: "OpenRouter",
        kind: "openai",
        local: false,
        key: KeyNeed::Yes,
        base_url: "https://openrouter.ai/api/v1",
        url: false,
        path: false,
        key_at: "https://openrouter.ai/keys",
        get_at: "",
        blurb: "Hundreds of models from many companies behind one key.",
    },
    Provider {
        id: "custom",
        label: "Other (OpenAI-compatible)",
        kind: "openai",
        local: false,
        key: KeyNeed::Optional,
        base_url: "",
        url: true,
        path: false,
        key_at: "",
        get_at: "",
        blurb: "Any server that speaks the OpenAI chat format: Groq, Mistral, llama.cpp, vLLM and so on.",
    },
    Provider {
        id: "cli",
        label: "Antigravity command-line tool",
        kind: "cli",
        local: false,
        key: KeyNeed::No,
        base_url: "",
        url: false,
        path: true,
        key_at: "",
        get_at: "",
        blurb: "Uses the Antigravity tool already signed in on this computer.",
    },
];

pub fn by_id(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

pub static MODEL: LazyLock<Regex> =
    LazyLock::new(|| re(r"^[A-Za-z0-9][A-Za-z0-9._:\/@+-]{0,119}$", ""));

// A model name that reads as the cheap, quick one of its family: offered as the default for filing.
static LOOKS_SMALL: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"haiku|mini|nano|flash|lite|small|hydrogen|:[0-9.]+b\b|-8b\b",
        "i",
    )
});

/// What Settings holds about the provider in use (see settings.rs).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub small_model: String,
    pub cli_path: String,
}

/// The provider in use and everything its adapter needs. Nothing here is ever sent to the page.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub id: String,
    pub kind: &'static str,
    pub label: String,
    pub local: bool,
    pub key_need: KeyNeed,
    pub data_dir: PathBuf,
    pub base_url: String,
    pub key: String,
    pub cli_path: String,
    pub model: String,
    pub small_model: String,
}

/// One model a provider offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub id: String,
    pub label: String,
    pub first: Option<String>,
    pub efforts: Vec<String>,
}

/// Which provider, whether it answers, and which models it offers.
#[derive(Debug, Clone)]
pub struct Status {
    pub id: String,
    pub label: String,
    pub local: bool,
    pub available: bool,
    pub ready: Option<bool>,
    pub note: Option<String>,
    pub code: Option<String>,
    pub models: Vec<Model>,
    pub efforts: Vec<&'static str>,
    pub model: String,
    pub small_model: String,
    pub suggested_model: String,
    pub suggested_small: String,
}

impl Status {
    pub fn to_json(&self) -> Value {
        json!({
            "provider": { "id": self.id, "label": self.label, "local": self.local },
            "available": self.available, "ready": self.ready, "note": self.note, "code": self.code,
            "models": self.models.iter().map(|m| json!({ "id": m.id, "label": m.label, "first": m.first, "efforts": m.efforts.iter().map(|e| labelled(e)).collect::<Vec<_>>() })).collect::<Vec<_>>(),
            "efforts": self.efforts.iter().map(|e| labelled(e)).collect::<Vec<_>>(),
            "model": self.model, "smallModel": self.small_model,
            "suggested": { "model": self.suggested_model, "small": self.suggested_small }
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub role: String,
    pub text: String,
}

/// One question as the rest of the app asks it: instructions and figures in `system`, the conversation in
/// `messages`. `model` and `effort` are what the page sent, unchecked.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub system: String,
    pub messages: Vec<Turn>,
    pub model: Option<Value>,
    pub effort: Option<Value>,
    pub seconds: Option<u64>,
    /// Unattended runs take the lowest effort a model has rather than fail on one it lacks.
    pub lowest: bool,
    /// Use the model saved for filing, which falls back to the main one.
    pub small: bool,
}

/// One question as an adapter gets it, with the model and effort settled.
pub struct Question<'a> {
    pub system: &'a str,
    pub messages: &'a [Turn],
    pub model: &'a str,
    pub effort: &'a str,
    pub seconds: Option<u64>,
    pub lowest: bool,
    /// The models from the provider's last listing.
    pub known: &'a [Model],
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Usage {
    pub input: f64,
    pub output: f64,
    pub thinking: f64,
    pub cached: f64,
}

impl Usage {
    pub fn to_json(&self) -> Value {
        json!({ "input": js::num(self.input), "output": js::num(self.output), "thinking": js::num(self.thinking), "cached": js::num(self.cached) })
    }
}

/// `Number(value) || 0`, for the token counts providers report.
pub fn count(v: Option<&Value>) -> f64 {
    let n = js::number(v);
    if n.is_nan() { 0.0 } else { n }
}

/// What an adapter answers.
#[derive(Debug, Clone, Default)]
pub struct Said {
    pub text: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub usage: Option<Usage>,
    pub seconds: Option<f64>,
}

/// What the rest of the app gets back.
#[derive(Debug, Clone)]
pub struct Answer {
    pub text: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub usage: Option<Usage>,
    pub seconds: f64,
    pub provider: String,
}

pub struct Describe {
    pub id: String,
    pub label: String,
    pub local: bool,
    pub model: String,
    pub small_model: String,
}

impl Core {
    /// The provider in use and everything its adapter needs.
    pub fn ai_current(&self) -> Res<Config> {
        let saved = self.ai_settings()?;
        // Before anyone has chosen, nothing is used: a tool found on this computer is offered, not taken.
        // The exceptions are a tool named in AI_CLI, which is a choice, and a folder where the tool has
        // been at work since before the app asked.
        let id = if by_id(&saved.provider).is_some() {
            saved.provider.clone()
        } else if cli::find(&saved.cli_path).is_some()
            && (cli::named() || self.store.read("auto.json")?.is_some())
        {
            "cli".to_string()
        } else {
            "off".to_string()
        };
        self.ai_config(&id, saved)
    }

    // `id` is a provider on the list, and `saved` what Settings holds about it.
    fn ai_config(&self, id: &str, saved: Saved) -> Res<Config> {
        let p = by_id(id).expect("a provider on the list");
        let typed = js::trim(&saved.base_url);
        let url = if p.url && !typed.is_empty() {
            typed
        } else {
            p.base_url
        };
        Ok(Config {
            id: id.to_string(),
            kind: p.kind,
            label: p.label.to_string(),
            local: p.local,
            key_need: p.key,
            data_dir: self.data_dir.clone(),
            base_url: if p.kind == "anthropic" {
                std::env::var("ANTHROPIC_BASE_URL").unwrap_or_default()
            } else {
                url.to_string()
            },
            key: if p.key == KeyNeed::No {
                String::new()
            } else {
                self.store.secret(&format!("ai_key_{id}"))?
            },
            cli_path: saved.cli_path,
            model: saved.model,
            small_model: saved.small_model,
        })
    }

    /// Can a question be asked at all? (A wrong key or a stopped local server only shows when one is.)
    pub fn ai_available(&self) -> Res<bool> {
        Ok(usable(&self.ai_current()?))
    }

    pub fn ai_has_cli(&self) -> Res<bool> {
        Ok(cli::find(&self.ai_settings()?.cli_path).is_some())
    }

    pub fn ai_describe(&self) -> Res<Describe> {
        let c = self.ai_current()?;
        Ok(Describe {
            id: c.id,
            label: c.label,
            local: c.local,
            model: c.model,
            small_model: c.small_model,
        })
    }

    /// How much the model can be given at once. A model on this computer has a small window, so it gets
    /// the newest transactions only; the monthly totals it is given still cover everything.
    pub fn ai_limits(&self) -> Res<usize> {
        let cfg = self.ai_current()?;
        Ok(if cfg.kind == "ollama" || cfg.local {
            300
        } else {
            1500
        })
    }

    pub fn ai_forget(&mut self) {
        self.ai_cache.clear();
    }
}

fn usable(cfg: &Config) -> bool {
    match cfg.kind {
        "off" => false,
        "cli" => cli::find(&cfg.cli_path).is_some(),
        "openai" => {
            !cfg.base_url.is_empty() && (!cfg.key.is_empty() || cfg.key_need != KeyNeed::Yes)
        }
        _ => true, // Anthropic can also find a key in the environment; Ollama needs none
    }
}

async fn list_models(app: &App, cfg: &Config) -> Res<Vec<Model>> {
    match cfg.kind {
        "openai" => openai::models(app, cfg).await,
        "anthropic" => anthropic::models(cfg).await,
        "ollama" => ollama::models(app, cfg).await,
        _ => cli::models(cfg).await,
    }
}

/// Which AI servers are running on this computer right now, and how many models each has. Asked while a
/// person is choosing: nothing is chosen by it, and nothing but this computer is contacted.
pub async fn look(app: &Arc<App>) -> Res<Value> {
    let ask = |id: &'static str| async move {
        let cfg = app
            .tick(move |core| core.ai_config(id, core.ai_settings_for(Some(id))?))
            .await?;
        let wait = std::time::Duration::from_millis(1500);
        let models = tokio::time::timeout(wait, list_models(app, &cfg)).await;
        Ok::<_, Fail>(match models {
            Ok(Ok(models)) => Some(json!({ "id": id, "models": models.len() })),
            _ => None, // not there, or not answering
        })
    };
    let (ollama, lmstudio) = tokio::join!(ask("ollama"), ask("lmstudio"));
    let found: Vec<Value> = [ollama?, lmstudio?].into_iter().flatten().collect();
    Ok(json!({ "found": found }))
}

/// Which provider, whether it answers, and which models it offers. Cached for two minutes.
pub async fn status(app: &Arc<App>, fresh: bool) -> Res<Arc<Status>> {
    let (cfg, available, hit) = app
        .tick(move |core| {
            let cfg = core.ai_current()?;
            let hit = core
                .ai_cache
                .get(&cfg.id)
                .filter(|(at, _)| !fresh && js::now_ms() - at < 120_000)
                .map(|(_, value)| value.clone());
            let available = hit.is_none() && usable(&cfg);
            Ok((cfg, available, hit))
        })
        .await?;
    if let Some(value) = hit {
        return Ok(value);
    }
    let p = by_id(&cfg.id).expect("a provider on the list");
    let mut value = Status {
        id: cfg.id.clone(),
        label: cfg.label.clone(),
        local: cfg.local,
        available,
        ready: None,
        note: None,
        code: None,
        models: Vec::new(),
        efforts: Vec::new(),
        model: cfg.model.clone(),
        small_model: cfg.small_model.clone(),
        suggested_model: String::new(),
        suggested_small: String::new(),
    };
    if cfg.kind == "off" {
        value.note = Some("AI is off. Choose a provider in Settings > AI.".to_string());
        value.ready = Some(false);
    } else if !available {
        value.ready = Some(false);
        value.note = Some(if cfg.kind == "cli" {
            "The command-line tool was not found on this computer. Choose another provider in Settings > AI.".to_string()
        } else if cfg.base_url.is_empty() {
            "Add the server's address in Settings > AI.".to_string()
        } else {
            format!("Add your {} API key in Settings > AI.", p.label)
        });
    } else {
        match list_models(app, &cfg).await {
            Ok(models) => {
                value.models = models;
                value.ready = Some(true);
            }
            Err(e) => {
                value.ready = Some(false);
                // Some servers answer questions without listing their models: a typed-in model name still works.
                if cfg.kind == "openai"
                    && !e.is("AI_KEY")
                    && !e.is("AI_UNREACHABLE")
                    && !cfg.model.is_empty()
                {
                    value.ready = None;
                }
                value.note = Some(e.message);
                value.code = e.code;
            }
        }
    }
    if cfg.kind == "cli" {
        value.efforts = cli::ANY_MODEL_EFFORTS.to_vec();
    } else if cfg.kind == "openai" {
        value.efforts = openai::EFFORTS.to_vec();
    }
    let has = |id: &str| value.models.iter().any(|m| m.id == id);
    if cfg.kind == "anthropic" {
        value.suggested_model = if value.models.is_empty() || has(anthropic::MAIN) {
            anthropic::MAIN.to_string()
        } else {
            String::new()
        };
        value.suggested_small = if value.models.is_empty() || has(anthropic::SMALL) {
            anthropic::SMALL.to_string()
        } else {
            String::new()
        };
    } else if !value.models.is_empty() {
        value.suggested_small = value
            .models
            .iter()
            .find(|m| LOOKS_SMALL.is_match(&m.id))
            .map(|m| m.id.clone())
            .unwrap_or_default();
        // One model, or models on this computer (no cost in trying the first): offered as the one to use.
        if value.models.len() == 1 || cfg.local {
            value.suggested_model = value.models[0].id.clone();
        }
    }
    let value = Arc::new(value);
    let kept = value.clone();
    app.tick(move |core| {
        core.ai_cache.insert(cfg.id, (js::now_ms(), kept));
        Ok(())
    })
    .await?;
    Ok(value)
}

// The model a request runs on: the one asked for, else the one saved in Settings, else the provider's
// suggestion. `small` picks the model saved for filing, which falls back to the main one.
fn pick(cfg: &Config, req: &Ask, last: Option<&Status>, known: &[Model]) -> Res<String> {
    let asked = req
        .model
        .as_ref()
        .and_then(Value::as_str)
        .map(js::trim)
        .unwrap_or("");
    if !asked.is_empty() {
        if !MODEL.is_match(asked) {
            return Err(Fail::new(400, "That model name is not valid."));
        }
        return Ok(asked.to_string());
    }
    let (suggested, suggested_small) = last.map_or(("", ""), |st| {
        (st.suggested_model.as_str(), st.suggested_small.as_str())
    });
    let chosen: Vec<&str> = if req.small {
        vec![
            &cfg.small_model,
            suggested_small,
            &cfg.model,
            suggested,
            if cfg.kind == "anthropic" {
                anthropic::SMALL
            } else {
                ""
            },
        ]
    } else {
        vec![
            &cfg.model,
            suggested,
            if cfg.kind == "anthropic" {
                anthropic::MAIN
            } else if known.len() == 1 {
                &known[0].id
            } else {
                ""
            },
        ]
    };
    Ok(chosen
        .into_iter()
        .find(|m| !m.is_empty())
        .unwrap_or("")
        .to_string())
}

/// One question: instructions and figures in `system`, the conversation in `messages`, the answer out.
pub async fn ask(app: &Arc<App>, req: Ask) -> Res<Answer> {
    let (cfg, can) = app
        .tick(|core| {
            let cfg = core.ai_current()?;
            let can = usable(&cfg);
            Ok((cfg, can))
        })
        .await?;
    if cfg.kind == "off" {
        return Err(fail(
            503,
            "AI is off. Choose a provider in Settings > AI.",
            "AI_OFF",
        ));
    }
    if !can {
        let note = status(app, false)
            .await?
            .note
            .clone()
            .filter(|n| !n.is_empty());
        return Err(fail(
            503,
            note.unwrap_or_else(|| "The AI provider is not set up yet.".to_string()),
            "AI_MISSING",
        ));
    }
    let effort = req
        .effort
        .as_ref()
        .and_then(Value::as_str)
        .map(js::trim)
        .unwrap_or("")
        .to_string();
    if !effort.is_empty() && effort_label(&effort).is_none() {
        return Err(Fail::new(400, "That thinking effort is not valid."));
    }
    let id = cfg.id.clone();
    let last = app
        .tick(move |core| Ok(core.ai_cache.get(&id).map(|(_, value)| value.clone())))
        .await?;
    let known: &[Model] = last.as_ref().map_or(&[], |st| &st.models);
    let model = pick(&cfg, &req, last.as_deref(), known)?;
    let started = js::now_ms();
    let question = Question {
        system: &req.system,
        messages: &req.messages,
        model: &model,
        effort: &effort,
        seconds: req.seconds,
        lowest: req.lowest,
        known,
    };
    let said = match cfg.kind {
        "openai" => openai::ask(app, &cfg, &question).await,
        "anthropic" => anthropic::ask(&cfg, &question).await,
        "ollama" => ollama::ask(app, &cfg, &question).await,
        _ => cli::ask(&cfg, &question).await,
    };
    match said {
        Ok(r) => Ok(Answer {
            text: r.text,
            model: r
                .model
                .filter(|m| !m.is_empty())
                .or_else(|| Some(model.clone()).filter(|m| !m.is_empty())),
            effort: r.effort.filter(|e| !e.is_empty()),
            usage: r.usage,
            seconds: r
                .seconds
                .filter(|s| *s != 0.0 && !s.is_nan())
                .unwrap_or_else(|| js::round((js::now_ms() - started) as f64 / 100.0) / 10.0),
            provider: cfg.id,
        }),
        Err(e) => {
            if e.is("AI_KEY") || e.is("AI_SIGN_IN") || e.is("AI_UNREACHABLE") {
                let id = cfg.id.clone();
                app.tick(move |core| {
                    core.ai_cache.remove(&id);
                    Ok(())
                })
                .await?;
            }
            Err(e)
        }
    }
}

/// What the Settings page may know about the providers: never a key.
pub fn catalog() -> Vec<Value> {
    PROVIDERS
        .iter()
        .map(|p| {
            let key = match p.key {
                KeyNeed::Yes => json!(true),
                KeyNeed::Optional => json!("optional"),
                KeyNeed::No => json!(false),
            };
            json!({ "id": p.id, "label": p.label, "local": p.local, "key": key, "url": p.url, "path": p.path, "baseUrl": p.base_url, "keyAt": p.key_at, "getAt": p.get_at, "blurb": p.blurb })
        })
        .collect()
}
