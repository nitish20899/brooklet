//! Runs a command-line tool once and gathers what it printed. Both tools the app can use this way
//! (Plaid's, and an AI one) go through here: a time limit, a cap on how much output is kept, and the
//! process is ended if the request that started it goes away.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use regex::Regex;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

pub struct Run<'a> {
    pub program: &'a str,
    pub args: &'a [String],
    pub cwd: Option<&'a Path>,
    pub timeout: Duration,
    /// The most output kept from either stream; a tool that prints more is ended.
    pub max_output: usize,
    /// Whether the tool's input is closed straight away, or left open and silent until it ends.
    pub close_input: bool,
    /// End the run as soon as what the tool writes to its error stream matches this.
    pub end_on: Option<&'a Regex>,
}

#[derive(Debug, Default)]
pub struct Ran {
    /// The program could not be found.
    pub missing: bool,
    /// It was found but could not be started.
    pub unstartable: bool,
    /// What it exited with. `None` when it was ended by a signal or never started.
    pub code: Option<i32>,
    /// It was ended here because it ran out of time, or printed more than is kept.
    pub ended_late: bool,
    /// It was ended here because its error stream matched `end_on`.
    pub ended_on_match: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    /// Did it run and exit cleanly?
    pub fn ok(&self) -> bool {
        self.code == Some(0) && !self.ended_late && !self.ended_on_match
    }
}

fn is_script(program: &str) -> bool {
    program.len() >= 3
        && program
            .get(program.len() - 3..)
            .is_some_and(|end| end.eq_ignore_ascii_case(".js"))
}

pub async fn run(run: Run<'_>) -> Ran {
    // A .js file is run with node, which is how the tests' stand-in works on every system.
    let mut command = if is_script(run.program) {
        let mut c = Command::new("node");
        c.arg(run.program);
        c
    } else {
        Command::new(run.program)
    };
    command
        .args(run.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command.stdin(if run.close_input {
        Stdio::null()
    } else {
        Stdio::piped()
    });
    if let Some(dir) = run.cwd {
        command.current_dir(dir);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ran {
                missing: true,
                ..Ran::default()
            };
        }
        Err(_) => {
            return Ran {
                unstartable: true,
                ..Ran::default()
            };
        }
    };
    let _input = child.stdin.take(); // held open until the tool ends
    let (mut out, mut err) = (child.stdout.take(), child.stderr.take());
    let (mut out_bytes, mut err_bytes) = (Vec::new(), Vec::new());
    let (mut out_chunk, mut err_chunk) = ([0u8; 16384], [0u8; 16384]);
    let mut ran = Ran::default();
    let mut status = None;
    let mut ended = false;
    let limit = tokio::time::sleep(run.timeout);
    tokio::pin!(limit);

    loop {
        // Once the tool has been ended here, what is left in its pipes is not waited for.
        if status.is_some() && (ended || (out.is_none() && err.is_none())) {
            break;
        }
        tokio::select! {
            read = async { out.as_mut().expect("stdout is open").read(&mut out_chunk).await }, if out.is_some() => match read {
                Ok(n) if n > 0 => {
                    if ended {
                        continue; // nothing more is kept once the tool has been ended here
                    }
                    out_bytes.extend_from_slice(&out_chunk[..n]);
                    if out_bytes.len() > run.max_output {
                        out_bytes.truncate(run.max_output);
                        ran.ended_late = true;
                        ended = true;
                        let _ = child.start_kill();
                    }
                }
                _ => out = None,
            },
            read = async { err.as_mut().expect("stderr is open").read(&mut err_chunk).await }, if err.is_some() => match read {
                Ok(n) if n > 0 => {
                    if ended {
                        continue;
                    }
                    err_bytes.extend_from_slice(&err_chunk[..n]);
                    if err_bytes.len() > run.max_output {
                        err_bytes.truncate(run.max_output);
                        ran.ended_late = true;
                        ended = true;
                        let _ = child.start_kill();
                    } else if let Some(pattern) = run.end_on {
                        // Only the end of what it has said so far is looked at.
                        let from = err_bytes.len().saturating_sub(8000);
                        let seen = String::from_utf8_lossy(&err_bytes[from..]);
                        if pattern.is_match(crate::js::tail(&seen, 2000)) {
                            ran.ended_on_match = true;
                            ended = true;
                            let _ = child.start_kill();
                        }
                    }
                }
                _ => err = None,
            },
            exit = child.wait(), if status.is_none() => status = Some(exit),
            () = &mut limit, if !ended => {
                ran.ended_late = true;
                ended = true;
                let _ = child.start_kill();
            }
        }
    }
    ran.code = status.and_then(Result::ok).and_then(|s| s.code());
    ran.stdout = String::from_utf8_lossy(&out_bytes).into_owned();
    ran.stderr = String::from_utf8_lossy(&err_bytes).into_owned();
    ran
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sh(script: &str) -> Vec<String> {
        vec!["-c".to_string(), script.to_string()]
    }

    #[tokio::test]
    async fn gathers_output_and_the_exit_code() {
        let args = sh("echo out; echo err >&2; exit 3");
        let ran = run(Run {
            program: "sh",
            args: &args,
            cwd: None,
            timeout: Duration::from_secs(10),
            max_output: 1000,
            close_input: true,
            end_on: None,
        })
        .await;
        assert_eq!(
            (ran.stdout.as_str(), ran.stderr.as_str(), ran.code, ran.ok()),
            ("out\n", "err\n", Some(3), false)
        );
        let none = run(Run {
            program: "/nowhere/at/all",
            args: &[],
            cwd: None,
            timeout: Duration::from_secs(10),
            max_output: 1000,
            close_input: true,
            end_on: None,
        })
        .await;
        assert!(none.missing && !none.ok());
    }

    #[tokio::test]
    async fn ends_a_tool_that_takes_too_long_prints_too_much_or_asks_to_sign_in() {
        let slow = sh("sleep 30");
        let ran = run(Run {
            program: "sh",
            args: &slow,
            cwd: None,
            timeout: Duration::from_millis(200),
            max_output: 1000,
            close_input: true,
            end_on: None,
        })
        .await;
        assert!(ran.ended_late && ran.code.is_none());
        let loud = sh("while true; do echo aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa; done");
        let ran = run(Run {
            program: "sh",
            args: &loud,
            cwd: None,
            timeout: Duration::from_secs(20),
            max_output: 5000,
            close_input: true,
            end_on: None,
        })
        .await;
        assert!(ran.ended_late && ran.stdout.len() == 5000);
        let asks = sh("echo 'please sign in' >&2; sleep 30");
        let pattern = Regex::new("please sign in").unwrap();
        let ran = run(Run {
            program: "sh",
            args: &asks,
            cwd: None,
            timeout: Duration::from_secs(20),
            max_output: 5000,
            close_input: true,
            end_on: Some(&pattern),
        })
        .await;
        assert!(ran.ended_on_match && !ran.ended_late);
    }
}
