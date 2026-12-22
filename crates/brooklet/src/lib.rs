//! Brooklet: a personal finance app that runs on your own computer. This is its server: it keeps your
//! data in plain files in one folder, talks to your banks through Plaid with your own keys, and serves
//! the page you look at. It answers only on this computer (127.0.0.1).
//!
//! `start` runs it inside another program (the desktop app does this); the `brooklet` binary runs it
//! by itself from a terminal.

pub mod accounts;
pub mod ai;
pub mod app;
pub mod assistant;
pub mod backup;
pub mod budgets;
pub mod categories;
pub mod changes;
pub mod csv;
pub mod data;
pub mod edits;
pub mod error;
pub mod filing;
pub mod http;
pub mod icons;
pub mod js;
pub mod jsre;
pub mod myrules;
pub mod plaid;
pub mod process;
pub mod rules;
pub mod sample;
pub mod settings;
pub mod store;

use std::io;
use std::net::Ipv4Addr;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use axum::serve::ListenerExt;
use tokio::net::TcpListener;

pub const NAME: &str = "Brooklet";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What only a desktop app can do for the page: open a link in the person's own browser, and save a
/// file through the system's own "save" window.
pub trait Desktop: Send + Sync + 'static {
    fn open_url(&self, url: &str) -> Result<(), String>;
    /// Returns where the file was saved, or `None` when the person closed the window without saving.
    fn save_file(&self, suggested_name: &str, contents: &[u8]) -> Result<Option<PathBuf>, String>;
    /// Brings the app's window to the front: the person has finished on a page in their browser.
    fn come_forward(&self);
}

pub struct Options {
    /// The port to listen on; 0 takes any free one.
    pub port: u16,
    /// Whether any free port will do when that one is taken.
    pub or_any_port: bool,
    /// The folder the data is kept in.
    pub data_dir: PathBuf,
    pub desktop: Option<Arc<dyn Desktop>>,
}

/// A server that is running. Call `stop` to end it; letting go of this without calling it ends it too.
pub struct Running {
    pub port: u16,
    /// "http://127.0.0.1:<port>"
    pub url: String,
    pub data_dir: PathBuf,
    stop: tokio::sync::oneshot::Sender<()>,
    served: tokio::task::JoinHandle<()>,
}

impl Running {
    /// Stops taking requests and waits for the ones in progress to finish.
    pub async fn stop(self) {
        let _ = self.stop.send(());
        let _ = self.served.await;
    }
}

// Lets the first page load go ahead.
struct Ready(Arc<app::App>);

impl Drop for Ready {
    fn drop(&mut self) {
        self.0.ready.send_replace(true);
    }
}

// The folder as a full path, with any "." and ".." worked out, whether or not it exists yet.
fn resolve(dir: &Path) -> io::Result<PathBuf> {
    let mut out = PathBuf::new();
    for part in std::path::absolute(dir)?.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    Ok(out)
}

/// Starts the server and says where it is.
pub async fn start(options: Options) -> io::Result<Running> {
    let data_dir = resolve(&options.data_dir)?;
    let app = app::App::new(data_dir.clone(), options.desktop).map_err(io::Error::other)?;
    let local = |port: u16| TcpListener::bind((Ipv4Addr::LOCALHOST, port));
    let listener = match local(options.port).await {
        Err(e)
            if e.kind() == io::ErrorKind::AddrInUse && options.or_any_port && options.port != 0 =>
        {
            local(0).await?
        }
        other => other?,
    };
    let port = listener.local_addr()?.port();
    app.port.store(port, Ordering::Relaxed);

    // Look for bank links the Plaid command-line tool already holds before the first page load. Where the
    // tool is already in use they are picked up; anywhere else the page offers them and waits to be told.
    let first = app.reserve().await;
    let early = app.clone();
    tokio::spawn(async move {
        let _turn = first;
        let _ready = Ready(early.clone()); // the page is let in when this is over, however it ends
        match plaid::import_cli_items(&early, false).await {
            Ok(0) => {}
            Ok(n) => app::say(&format!(
                "Reusing {n} bank link{} from the Plaid command-line tool.",
                if n == 1 { "" } else { "s" }
            )),
            Err(e) => app::warn(&format!("Plaid command-line tool: {}", e.message)),
        }
    });

    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let router = axum::Router::new().fallback(http::handle).with_state(app);
    let listener = listener.tap_io(|connection| {
        let _ = connection.set_nodelay(true);
    });
    let served = tokio::spawn(async move {
        let asked_to_stop = async move {
            let _ = stopped.await;
        };
        if let Err(e) = axum::serve(listener, router)
            .with_graceful_shutdown(asked_to_stop)
            .await
        {
            app::warn(&format!("The server stopped: {e}"));
        }
    });
    Ok(Running {
        port,
        url: format!("http://127.0.0.1:{port}"),
        data_dir,
        stop,
        served,
    })
}
