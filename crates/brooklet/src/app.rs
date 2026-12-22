//! What the whole server shares: the data folder, what is remembered between requests, and the two
//! rules that keep requests from treading on each other.
//!
//! The first rule: anything that reads or writes the files does so in one go, with the files to itself
//! (`App::tick`). Nothing waits on the network or on another program in the middle of one.
//! The second: work that changes the files in several steps with waiting in between (a sync, say)
//! goes through one queue, so two of them never run at once (`App::exclusive`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value};

use crate::ai::Status;
use crate::categories::{self, Categories, Category};
use crate::error::{Fail, Res};
use crate::myrules::{self, Rule};
use crate::store::Store;
use crate::{Desktop, js};

/// The name the files and the repository go by.
pub const REPO: &str = "brooklet";

pub const CURRENCIES: [&str; 18] = [
    "USD", "CAD", "EUR", "GBP", "AUD", "NZD", "CHF", "SEK", "NOK", "DKK", "JPY", "INR", "MXN",
    "BRL", "ZAR", "SGD", "HKD", "PLN",
];
pub const COUNTRIES: [&str; 18] = [
    "US", "CA", "GB", "IE", "FR", "ES", "NL", "DE", "IT", "PL", "DK", "NO", "SE", "EE", "LT", "LV",
    "PT", "BE",
];

/// Everything a backup holds: all the files except the keys in secrets.json.
pub const BACKED_UP: [&str; 12] = [
    "items.json",
    "transactions.json",
    "choices.json",
    "edits.json",
    "names.json",
    "budgets.json",
    "categories.json",
    "rules.json",
    "auto.json",
    "hidden.json",
    "settings.json",
    "logos.json",
];

/// accounts kept only on this computer
const LOCAL_SOURCES: [&str; 3] = ["csv", "sample", "manual"];

pub fn is_local(item: &Value) -> bool {
    js::at(item, "source")
        .as_str()
        .is_some_and(|s| LOCAL_SOURCES.contains(&s))
}

/// A connection to a bank that has been started on Plaid's page and not finished yet.
pub struct Linking {
    pub token: Value,
    pub item: Option<String>,
    pub started: i64,
    /// Plaid has said the person is done there; what came of it is picked up on the next look.
    pub finished: bool,
    /// The desktop app's window has been brought to the front for this attempt.
    pub forward: bool,
}

/// What the synchronous parts of the server work on. Only ever touched inside `App::tick`.
pub struct Core {
    pub store: Store,
    pub data_dir: PathBuf,
    /// Whether this server is running inside the desktop app.
    pub desktop: bool,
    cat_cache: Option<(String, Arc<Categories>)>,
    pub linking: HashMap<String, Linking>,
    /// Whether new merchants are being filed right now.
    pub auto_running: bool,
    /// provider id -> when it was asked, and what it said about itself
    pub ai_cache: HashMap<String, (i64, Arc<Status>)>,
    /// How many bank links the Plaid command-line tool holds that the app does not show. The page
    /// offers them; none is taken up until the person says so.
    pub tool_links: usize,
}

pub struct App {
    core: Mutex<Core>,
    queue: Arc<tokio::sync::Mutex<()>>,
    /// For Plaid and for the AI providers that are reached over plain HTTP.
    pub http: reqwest::Client,
    pub port: AtomicU16,
    pub desktop: Option<Arc<dyn Desktop>>,
    /// Whether the chat or the budget suggestions are waiting for an answer.
    pub busy: AtomicBool,
    /// PLAID_CLI as it was when the server started, and whether the tool may be used at all.
    pub plaid_cli: String,
    pub plaid_cli_on: bool,
    /// Turns true once the first look for bank links the Plaid command-line tool holds is over.
    pub ready: tokio::sync::watch::Sender<bool>,
}

impl App {
    pub fn new(data_dir: PathBuf, desktop: Option<Arc<dyn Desktop>>) -> Res<Arc<App>> {
        let cli = std::env::var("PLAID_CLI").unwrap_or_default();
        let cli = js::trim(&cli).to_string();
        let base_set = std::env::var("PLAID_BASE_URL").is_ok_and(|v| !v.is_empty());
        // Requests go straight out, as they always have: no proxy from the environment or the system.
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::limited(20))
            .user_agent(format!("{REPO}/{}", crate::VERSION))
            .build()
            .map_err(|e| Fail::internal(format!("Could not set up the network client: {e}")))?;
        Ok(Arc::new(App {
            core: Mutex::new(Core {
                store: Store::new(&data_dir),
                data_dir,
                desktop: desktop.is_some(),
                cat_cache: None,
                linking: HashMap::new(),
                auto_running: false,
                ai_cache: HashMap::new(),
                tool_links: 0,
            }),
            queue: Arc::new(tokio::sync::Mutex::new(())),
            http,
            port: AtomicU16::new(0),
            desktop,
            busy: AtomicBool::new(false),
            plaid_cli_on: !cli.eq_ignore_ascii_case("off") && (!cli.is_empty() || !base_set),
            plaid_cli: cli,
            ready: tokio::sync::watch::Sender::new(false),
        }))
    }

    /// One piece of work on the files, start to finish with nothing else in between.
    pub async fn tick<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&mut Core) -> Res<T> + Send + 'static,
    ) -> Res<T> {
        let app = self.clone();
        let done = tokio::task::spawn_blocking(move || {
            let mut core = app.core.lock().unwrap_or_else(PoisonError::into_inner);
            work(&mut core)
        });
        done.await
            .unwrap_or_else(|_| Err(Fail::internal("Something went wrong.")))
    }

    /// The same, for the one place that cannot wait: letting go of a flag when a request is dropped.
    pub fn tick_now<T>(&self, work: impl FnOnce(&mut Core) -> T) -> T {
        work(&mut self.core.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// One sync at a time, so two requests never write the files at once.
    pub async fn exclusive<T>(&self, work: impl Future<Output = T>) -> T {
        let _turn = self.queue.lock().await;
        work.await
    }

    /// A place in the queue taken now, for work that starts later.
    pub async fn reserve(&self) -> tokio::sync::OwnedMutexGuard<()> {
        self.queue.clone().lock_owned().await
    }

    /// A change to the files that needs no waiting: it takes its turn in the queue, then runs in one go.
    pub async fn once<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&mut Core) -> Res<T> + Send + 'static,
    ) -> Res<T> {
        let _turn = self.queue.lock().await;
        self.tick(work).await
    }

    /// Waits until the first look for bank links the Plaid command-line tool holds is over.
    pub async fn ready(&self) {
        let mut ready = self.ready.subscribe();
        let _ = ready.wait_for(|done| *done).await;
    }
}

impl Core {
    /// What you choose in Settings, in settings.json. Keys are kept apart, in secrets.json (see store.rs).
    pub fn settings(&self) -> Res<Map<String, Value>> {
        self.store.map("settings.json")
    }

    pub fn currency(&self) -> Res<&'static str> {
        let st = self.settings()?;
        let chosen = st.get("currency").and_then(Value::as_str).unwrap_or("");
        Ok(CURRENCIES
            .iter()
            .find(|c| **c == chosen)
            .copied()
            .unwrap_or("USD"))
    }

    /// The categories as this person has them: the built-in ones with their renames and additions laid over.
    pub fn cats(&mut self) -> Res<Arc<Categories>> {
        let custom = self.store.read("categories.json")?;
        let text = custom
            .as_ref()
            .map_or_else(|| "null".to_string(), js::stringify);
        if let Some((cached, built)) = &self.cat_cache
            && *cached == text
        {
            return Ok(built.clone());
        }
        let built = Arc::new(categories::build(custom.as_ref()));
        self.cat_cache = Some((text, built.clone()));
        Ok(built)
    }

    pub fn forget_cats(&mut self) {
        self.cat_cache = None;
    }

    /// Is this the code of a category the app can show?
    pub fn known_category(catalog: &[Category], code: &str) -> bool {
        catalog.iter().any(|c| c.code == code)
    }

    /// Rules of your own, in data/rules.json (see myrules.rs): only those whose category still exists.
    pub fn rules(&mut self) -> Res<Vec<Rule>> {
        let cats = self.cats()?;
        let saved = self.store.read("rules.json")?;
        Ok(myrules::clean(saved.as_ref(), |code| {
            Core::known_category(cats.catalog(), code)
        }))
    }
}

/// Today's date on this computer, as YYYY-MM-DD.
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The date `n` days before now on this computer.
pub fn days_ago(n: i64) -> String {
    (chrono::Local::now() - chrono::TimeDelta::days(n))
        .format("%Y-%m-%d")
        .to_string()
}

/// A few random bytes written as hex, for the ids the app makes up.
pub fn random_hex(bytes: usize) -> String {
    let id = uuid::Uuid::new_v4();
    // Bytes 6 and 8 of a random UUID carry its version; the last seven are random through and through.
    id.as_bytes()[16 - bytes.min(7)..]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn random_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// A line for whoever started the app. A terminal that has gone away is no reason to stop.
pub fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// The same, for things that went wrong.
pub fn warn(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{line}");
}
