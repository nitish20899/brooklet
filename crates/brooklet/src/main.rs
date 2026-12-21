//! Brooklet from a terminal: the server by itself, with the page in your browser.
//!
//! PORT picks the port (4319 unless set; 0 takes any free one) and DATA_DIR the folder the data is
//! kept in ("data" here unless set). A .env file in this folder can hold these and your Plaid keys.

use std::path::{Path, PathBuf};
use std::process::exit;

use brooklet::{Options, js, jsre};

/// Reads NAME=value lines from a file into the environment. A variable that is already set, even to
/// nothing, is left alone.
fn load_env(file: &Path) {
    let text = match std::fs::read(file) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            eprintln!("Could not read {}: {e}", file.display());
            exit(1);
        }
    };
    let line = jsre::re(r"^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*?)\s*$", "");
    for l in text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)) {
        let Some(m) = line.captures(l) else { continue };
        let (name, mut v) = (&m[1], &m[2]);
        let quoted = |q: char| v.starts_with(q) && v.ends_with(q);
        if quoted('"') || quoted('\'') {
            v = if v.len() < 2 { "" } else { &v[1..v.len() - 1] };
        }
        if std::env::var_os(name).is_none() && !v.contains('\0') {
            // SAFETY: this runs first thing in `main`, before the async runtime or any other thread
            // exists, so nothing else can be reading or writing the environment at the same time.
            unsafe { std::env::set_var(name, v) };
        }
    }
}

fn main() {
    load_env(Path::new(".env"));
    let asked = std::env::var("PORT").unwrap_or_default();
    // 0: any free port
    let wanted = if asked == "0" {
        0.0
    } else {
        Some(js::str_to_number(&asked))
            .filter(|n| !n.is_nan() && *n != 0.0)
            .unwrap_or(4319.0)
    };
    if wanted.fract() != 0.0 || !(0.0..65536.0).contains(&wanted) {
        eprintln!(
            "options.port should be >= 0 and < 65536. Received type number ({}).",
            js::num_str(wanted)
        );
        exit(1);
    }
    let port = wanted as u16;
    let dir = std::env::var_os("DATA_DIR")
        .filter(|d| !d.is_empty())
        .map_or_else(|| PathBuf::from("data"), PathBuf::from);
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("{e}");
            exit(1);
        }
    };
    runtime.block_on(async {
        match brooklet::start(Options { port, or_any_port: false, data_dir: dir, desktop: None }).await {
            Ok(at) => {
                println!("{} is running at http://localhost:{}", brooklet::NAME, at.port);
                println!("Your data is kept in {}", at.data_dir.display());
                // The server runs until the program is stopped. `at` is kept: letting go of it would stop the server.
                std::future::pending::<()>().await;
                drop(at);
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::AddrInUse {
                    eprintln!("Port {port} is already in use. Is the app already running? Set PORT to use another.");
                } else {
                    eprintln!("{e}");
                }
                exit(1);
            }
        }
    });
}
