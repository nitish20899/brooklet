//! A command-line AI agent already installed and signed in on this computer (Google's Antigravity tool).
//! Each question runs it once, in its non-interactive mode, in an empty folder. The agent behind the tool
//! can normally read and write files, run commands and open web pages; the app needs none of that, and the
//! prompt carries text from your bank, so every one of those is denied for the run.
//!
//!   AI_CLI=/path/to/antigravity   use a specific binary       AI_CLI=off   never use one
//!   AI_CLI_FLAGS="..."            extra flags added to every run

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde_json::Value;

use super::util::{clean, fail};
use super::{Config, Model, Question, Said, Turn, Usage, count};
use crate::error::{Fail, Res};
use crate::js;
use crate::jsre::re;
use crate::process::{self, Ran, Run};

const EFFORT_ORDER: [&str; 6] = ["none", "low", "medium", "high", "xhigh", "max"];
pub const ANY_MODEL_EFFORTS: [&str; 4] = ["low", "medium", "high", "xhigh"];
/// The settings every run is given: nothing may be written, read, run or fetched.
const LOCKED: &str = r#"{"permissions":{"deny":["write_file(*)","read_file(*)","command(*)","read_url(*)","execute_url(*)"]}}"#;
const SIGN_IN: &str = "The command-line tool is not signed in. Open a terminal, run it once and sign in, then ask again.";

static NEEDS_SIGN_IN: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"authentication required|please sign in|not logged in|log in, then retry",
        "i",
    )
});
static ABOUT_SIGN_IN: LazyLock<Regex> = LazyLock::new(|| re(r"sign in|log in|authentication", "i"));
static TOOL_NAME: LazyLock<Regex> = LazyLock::new(|| re(r"^(antigravity|agy)(\.exe|\.cmd)?$", ""));
static COLOUR: LazyLock<Regex> = LazyLock::new(|| re(r"\x1b\[[0-9;]*m", ""));
static MODEL_LINE: LazyLock<Regex> =
    LazyLock::new(|| re(r"^([a-z][a-z0-9]*(?:[-._][a-z0-9]+)+)\s+(\S.*)$", "i"));
static EFFORT_TAIL: LazyLock<Regex> = LazyLock::new(|| re(r"^(.*\S)\s*\(([A-Za-z]+)\)$", ""));
static LONG_RUN: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9_-]{32,}", ""));

// Is this a file this user may run?
fn runnable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    meta.is_file() && may_run(path)
}

#[cfg(unix)]
fn may_run(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `name` is a valid NUL-terminated string that outlives the call, and access() only reads it.
    unsafe { libc::access(name.as_ptr(), libc::X_OK) == 0 }
}

#[cfg(not(unix))]
fn may_run(_path: &Path) -> bool {
    true // elsewhere, a file that is there can be run
}

fn modified(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

// The newest copy of the tool under a folder, for installers that keep each version in its own folder.
fn newest_in(dir: &Path, depth: usize, best: &mut Option<(PathBuf, std::time::SystemTime)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if depth < 3 {
                newest_in(&path, depth + 1, best);
            }
        } else if entry
            .file_name()
            .to_str()
            .is_some_and(|name| TOOL_NAME.is_match(name))
            && runnable(&path)
            && let Some(at) = modified(&path)
            && best.as_ref().is_none_or(|(_, newest)| at > *newest)
        {
            *best = Some((path, at));
        }
    }
}

/// Whether AI_CLI says which tool to use.
pub fn named() -> bool {
    std::env::var("AI_CLI").is_ok_and(|set| {
        let set = js::trim(&set);
        !set.is_empty() && !set.eq_ignore_ascii_case("off")
    })
}

/// Where the tool is: AI_CLI, else the file or folder saved in Settings, else the first "antigravity" or
/// "agy" on the PATH.
pub fn find(saved: &str) -> Option<String> {
    let set = std::env::var("AI_CLI").unwrap_or_default();
    let set = js::trim(&set);
    if set.eq_ignore_ascii_case("off") {
        return None;
    }
    if !set.is_empty() {
        return Some(set.to_string());
    }
    if !saved.is_empty() {
        if runnable(Path::new(saved)) {
            return Some(saved.to_string());
        }
        let mut best = None;
        newest_in(Path::new(saved), 0, &mut best);
        if let Some((path, _)) = best {
            return Some(path.to_string_lossy().into_owned());
        }
    }
    let names: &[&str] = if cfg!(windows) {
        &["antigravity.exe", "antigravity.cmd", "agy.exe", "agy.cmd"]
    } else {
        &["antigravity", "agy"]
    };
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path
        .split(if cfg!(windows) { ';' } else { ':' })
        .filter(|d| !d.is_empty())
    {
        for name in names {
            let candidate = Path::new(dir).join(name);
            if runnable(&candidate) {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    None
}

async fn find_later(saved: &str) -> Option<String> {
    let saved = saved.to_string();
    tokio::task::spawn_blocking(move || find(&saved))
        .await
        .ok()
        .flatten()
}

fn word(effort: &str) -> &str {
    super::effort_label(effort).unwrap_or(effort)
}

struct Outcome {
    code: i32,
    sign_in: bool,
    timed_out: bool,
    missing: bool,
    stdout: String,
    stderr: String,
}

async fn run(cli: &str, args: &[String], cwd: &Path, timeout_ms: u64) -> Outcome {
    // A signed-out tool can print a login link and then wait for it; the run is ended instead of waited for.
    let ran: Ran = process::run(Run {
        program: cli,
        args,
        cwd: Some(cwd),
        timeout: Duration::from_millis(timeout_ms),
        max_output: 16 * 1024 * 1024,
        close_input: true,
        end_on: Some(&NEEDS_SIGN_IN),
    })
    .await;
    let failed = !ran.ok();
    Outcome {
        code: if failed {
            ran.code.filter(|c| *c != 0).unwrap_or(1)
        } else {
            0
        },
        sign_in: ran.ended_on_match || (failed && NEEDS_SIGN_IN.is_match(&ran.stderr)),
        timed_out: ran.ended_late && !ran.ended_on_match,
        missing: ran.missing,
        stdout: ran.stdout,
        stderr: ran.stderr,
    }
}

/// `antigravity models` prints one line per model and effort, "gemini-neon-high<tab>Gemini Neon (High)".
/// Lines for the same model are folded into one entry that lists its efforts, in the tool's order.
pub fn parse_models(text: &str) -> Vec<Model> {
    let mut out: Vec<Model> = Vec::new();
    for raw in text.split('\n') {
        let line = COLOUR.replace_all(raw, "");
        let Some(m) = MODEL_LINE.captures(js::trim(&line)) else {
            continue;
        };
        let (mut id, mut label, mut effort) = (m[1].to_string(), js::trim(&m[2]).to_string(), None);
        if let Some(tail) = EFFORT_TAIL.captures(&label.clone()) {
            let named = tail[2].to_lowercase();
            if EFFORT_ORDER.contains(&named.as_str())
                && id.to_lowercase().ends_with(&format!("-{named}"))
            {
                id.truncate(id.len() - (named.len() + 1));
                label = tail[1].to_string();
                effort = Some(named);
            }
        }
        let at = match out.iter().position(|o| o.id == id) {
            Some(at) => at,
            None => {
                out.push(Model {
                    id,
                    label,
                    first: None,
                    efforts: Vec::new(),
                });
                out.len() - 1
            }
        };
        if let Some(effort) = effort
            && !out[at].efforts.contains(&effort)
        {
            if out[at].first.is_none() {
                out[at].first = Some(effort.clone());
            }
            out[at].efforts.push(effort);
        }
    }
    out.truncate(60);
    for o in &mut out {
        o.efforts
            .sort_by_key(|e| EFFORT_ORDER.iter().position(|x| x == e));
    }
    out
}

fn workdir(cfg: &Config) -> Res<PathBuf> {
    let dir = cfg.data_dir.join("ai-workdir"); // an empty folder, so the agent has no files of yours around it
    crate::store::make_private_dir(&dir)
        .map_err(|e| Fail::internal(format!("Could not make {}: {e}", dir.display())))?;
    Ok(dir)
}

pub async fn models(cfg: &Config) -> Res<Vec<Model>> {
    let Some(cli) = find_later(&cfg.cli_path).await else {
        return Err(fail(
            503,
            "The command-line tool was not found on this computer.",
            "AI_MISSING",
        ));
    };
    let r = run(&cli, &["models".to_string()], &workdir(cfg)?, 30000).await;
    let text = format!("{}\n{}", r.stdout, r.stderr);
    if r.missing {
        return Err(fail(
            503,
            "The command-line tool could not be started.",
            "AI_MISSING",
        ));
    }
    if r.sign_in || (ABOUT_SIGN_IN.is_match(&text) && r.code != 0) {
        return Err(fail(401, SIGN_IN, "AI_SIGN_IN"));
    }
    Ok(if r.code == 0 {
        parse_models(&r.stdout)
    } else {
        Vec::new()
    })
}

/// The tool takes one prompt, so the instructions and the conversation are written out as one text.
pub fn as_prompt(system: &str, messages: &[Turn]) -> String {
    let mut lines = vec![system.to_string(), String::new()];
    if messages.len() > 1 {
        lines.push("CONVERSATION SO FAR".to_string());
        for m in messages {
            lines.push(format!(
                "{}{}",
                if m.role == "user" {
                    "User: "
                } else {
                    "Assistant: "
                },
                m.text
            ));
        }
        lines.push(String::new());
        lines.push("Write the assistant's next reply.".to_string());
    } else {
        lines.push(messages.first().map(|m| m.text.clone()).unwrap_or_default());
    }
    lines.join("\n")
}

pub async fn ask(cfg: &Config, req: &Question<'_>) -> Res<Said> {
    let Some(cli) = find_later(&cfg.cli_path).await else {
        return Err(fail(
            503,
            "The command-line tool was not found on this computer.",
            "AI_MISSING",
        ));
    };
    let secs = req.seconds.filter(|s| *s != 0).unwrap_or(170);
    let extra = std::env::var("AI_CLI_FLAGS").unwrap_or_default();
    let mut args: Vec<String> = [
        "-p",
        &as_prompt(req.system, req.messages),
        "--output-format",
        "json",
        "--print-timeout",
        &format!("{secs}s"),
        "--disable-slash-commands",
        "--settings",
        LOCKED,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    args.extend(
        extra
            .split(js::is_space)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    );
    // The tool takes a model and an effort as a pair and refuses a pair it does not offer.
    let known = if req.model.is_empty() {
        None
    } else {
        req.known.iter().find(|m| m.id == req.model)
    };
    let mut used = req.effort.to_string();
    if let Some(known) = known {
        if known.efforts.is_empty() {
            used.clear();
        } else {
            if used.is_empty() {
                used = known
                    .first
                    .clone()
                    .filter(|f| !f.is_empty())
                    .unwrap_or_else(|| known.efforts[0].clone());
            }
            if !known.efforts.contains(&used) {
                if req.lowest {
                    used = known.efforts[0].clone(); // unattended runs take the lowest effort the model has
                } else {
                    let offered: Vec<&str> = known.efforts.iter().map(|e| word(e)).collect();
                    return Err(Fail::new(
                        400,
                        format!(
                            "{} has no \"{}\" thinking effort. Pick one of: {}.",
                            known.label,
                            word(&used),
                            offered.join(", ")
                        ),
                    ));
                }
            }
        }
    }
    if !req.model.is_empty() {
        args.push("--model".to_string());
        args.push(req.model.to_string());
    }
    if !used.is_empty() {
        args.push("--effort".to_string());
        args.push(used.clone());
    }

    let r = run(&cli, &args, &workdir(cfg)?, (secs + 15) * 1000).await;
    if r.missing {
        return Err(fail(
            503,
            "The command-line tool could not be started.",
            "AI_MISSING",
        ));
    }
    // The answer is the last line the tool printed, as JSON.
    let last = js::trim(&r.stdout)
        .split('\n')
        .rfind(|line| !line.is_empty())
        .unwrap_or("");
    let out: Option<Value> = serde_json::from_str(last).ok();
    let truthy = out.as_ref().filter(|o| js::truthy(o));
    let error: String = match truthy {
        None => String::new(),
        Some(o) => match js::get(o, "error").filter(|e| js::truthy(e)) {
            Some(e) => js::string(Some(e)),
            None if js::string_or_empty(js::get(o, "status")).to_uppercase() == "ERROR" => {
                "the tool reported an error".to_string()
            }
            None => String::new(),
        },
    };
    let response = truthy.and_then(|o| js::get(o, "response"));
    if r.sign_in
        || (ABOUT_SIGN_IN.is_match(&format!("{error} {}", r.stderr)) && !js::truthy_opt(response))
    {
        return Err(fail(401, SIGN_IN, "AI_SIGN_IN"));
    }
    if r.timed_out {
        return Err(fail(
            504,
            "The assistant took too long to answer. Try a lower thinking effort or a shorter question.",
            "AI_TIMEOUT",
        ));
    }
    let answer = response
        .and_then(Value::as_str)
        .filter(|text| !js::trim(text).is_empty());
    let (Some(out), Some(answer), true) = (truthy, answer, error.is_empty()) else {
        let detail = if !error.is_empty() {
            error
        } else if !r.stderr.is_empty() {
            r.stderr.clone()
        } else {
            "it returned no answer".to_string()
        };
        let detail = js::squash(&detail);
        let detail = LONG_RUN.replace_all(&detail, "…");
        return Err(fail(
            502,
            format!("The assistant could not answer: {}", js::cut(&detail, 300)),
            "AI_ERROR",
        ));
    };
    let usage = js::get(out, "usage").filter(|u| js::is_object(Some(u)));
    let seconds = js::number(js::get(out, "duration_seconds"));
    Ok(Said {
        text: clean(answer),
        model: Some(req.model.to_string()).filter(|m| !m.is_empty()),
        effort: Some(used).filter(|e| !e.is_empty()),
        usage: usage.map(|u| Usage {
            input: count(js::get(u, "input_tokens")),
            output: count(js::get(u, "output_tokens")),
            thinking: count(js::get(u, "thinking_tokens")),
            cached: 0.0,
        }),
        seconds: Some(seconds).filter(|s| !s.is_nan() && *s != 0.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_folded_by_name_with_their_efforts_in_order() {
        let text = "\u{1b}[2mFetching…\u{1b}[0m\ntest-model-a-high\tTest Model A (High)\ntest-model-a-low\tTest Model A (Low)\ntest-model-b-medium\tTest Model B (Medium)\ntest-solo\tSolo (Plain)\nnot a model line\n\n";
        let models = parse_models(text);
        assert_eq!(
            models,
            [
                Model {
                    id: "test-model-a".into(),
                    label: "Test Model A".into(),
                    first: Some("high".into()),
                    efforts: vec!["low".into(), "high".into()]
                },
                Model {
                    id: "test-model-b".into(),
                    label: "Test Model B".into(),
                    first: Some("medium".into()),
                    efforts: vec!["medium".into()]
                },
                Model {
                    id: "test-solo".into(),
                    label: "Solo (Plain)".into(),
                    first: None,
                    efforts: vec![]
                },
            ]
        );
    }

    #[test]
    fn one_question_or_a_conversation_becomes_one_prompt() {
        let one = [Turn {
            role: "user".into(),
            text: "hello".into(),
        }];
        assert_eq!(as_prompt("SYSTEM", &one), "SYSTEM\n\nhello");
        let two = [
            Turn {
                role: "user".into(),
                text: "a".into(),
            },
            Turn {
                role: "assistant".into(),
                text: "b".into(),
            },
            Turn {
                role: "user".into(),
                text: "c".into(),
            },
        ];
        assert_eq!(
            as_prompt("SYSTEM", &two),
            "SYSTEM\n\nCONVERSATION SO FAR\nUser: a\nAssistant: b\nUser: c\n\nWrite the assistant's next reply."
        );
    }

    #[test]
    fn the_run_is_locked_down() {
        let settings: Value = serde_json::from_str(LOCKED).unwrap();
        let mut denied: Vec<&str> = settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        denied.sort_unstable();
        assert_eq!(
            denied,
            [
                "command(*)",
                "execute_url(*)",
                "read_file(*)",
                "read_url(*)",
                "write_file(*)"
            ]
        );
    }
}
