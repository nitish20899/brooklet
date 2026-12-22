//! Your bank data, through Plaid: the requests themselves, connecting a bank on a page Plaid hosts,
//! and bringing in what is new. Also a bank link that Plaid's own command-line tool already holds.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::app::{App, COUNTRIES, Core, Linking, days_ago, is_local, random_id};
use crate::error::{Fail, Res};
use crate::js;
use crate::jsre::re;
use crate::process::{self, Run};

// ---------- Plaid ----------

pub struct PlaidConfig {
    pub client_id: String,
    pub secret: String,
    pub env: String,
    pub countries: Vec<String>,
    pub base: String,
    pub redirect_uri: String,
    pub configured: bool,
    /// Where the keys come from: "settings", "env", or nowhere.
    pub source: Option<&'static str>,
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

impl Core {
    /// Your own Plaid keys: the ones saved in Settings > Accounts, else PLAID_CLIENT_ID and PLAID_SECRET from
    /// the environment or a .env file beside the app.
    pub fn plaid_config(&self) -> Res<PlaidConfig> {
        let settings = self.settings()?;
        let saved = settings.get("plaid").filter(|p| js::truthy(p));
        let saved = |key: &str| saved.and_then(|p| js::get(p, key));
        let from_settings =
            self.store.has_secret("plaid_client_id")? && self.store.has_secret("plaid_secret")?;
        let client_id = if from_settings {
            self.store.secret("plaid_client_id")?
        } else {
            js::trim(&env("PLAID_CLIENT_ID")).to_string()
        };
        let secret = if from_settings {
            self.store.secret("plaid_secret")?
        } else {
            js::trim(&env("PLAID_SECRET")).to_string()
        };
        let from_env = env("PLAID_ENV");
        let named = match saved("env").filter(|e| js::truthy(e)) {
            Some(e) => js::string(Some(e)),
            None if !from_env.is_empty() => from_env,
            None => "production".to_string(),
        };
        let env_name = if js::trim(&named).to_lowercase() == "sandbox" {
            "sandbox"
        } else {
            "production"
        }
        .to_string();
        let listed: Vec<String> = match saved("countries")
            .and_then(Value::as_array)
            .filter(|list| !list.is_empty())
        {
            Some(list) => list.iter().map(|c| js::string(Some(c))).collect(),
            None => {
                let codes = env("PLAID_COUNTRY_CODES");
                if codes.is_empty() { "US" } else { &codes }
                    .split(',')
                    .map(str::to_string)
                    .collect()
            }
        };
        let countries: Vec<String> = listed
            .iter()
            .map(|c| js::trim(c).to_uppercase())
            .filter(|c| COUNTRIES.contains(&c.as_str()))
            .collect();
        let base = env("PLAID_BASE_URL");
        let base = if base.is_empty() {
            format!("https://{env_name}.plaid.com")
        } else {
            base
        };
        let configured = !client_id.is_empty() && !secret.is_empty();
        Ok(PlaidConfig {
            client_id,
            secret,
            env: env_name,
            countries: if countries.is_empty() {
                vec!["US".to_string()]
            } else {
                countries
            },
            base: base.trim_end_matches('/').to_string(),
            redirect_uri: js::trim(&env("PLAID_REDIRECT_URI")).to_string(),
            configured,
            source: if !configured {
                None
            } else if from_settings {
                Some("settings")
            } else {
                Some("env")
            },
        })
    }
}

pub async fn plaid(app: &Arc<App>, pathname: &str, body: Map<String, Value>) -> Res<Value> {
    let cfg = app.tick(|core| core.plaid_config()).await?;
    if !cfg.configured {
        return Err(Fail::coded(
            400,
            "Plaid keys are missing. Add them on the Accounts page.",
            "NOT_CONFIGURED",
        ));
    }
    let mut full = Map::new();
    full.insert("client_id".to_string(), json!(cfg.client_id));
    full.insert("secret".to_string(), json!(cfg.secret));
    full.extend(body);
    let url = format!("{}{pathname}", cfg.base);
    let sent = app
        .http
        .post(&url)
        .header("Content-Type", "application/json")
        .body(js::stringify(&Value::Object(full)))
        .timeout(Duration::from_millis(45000))
        .send()
        .await;
    let res = match sent {
        Ok(res) => res,
        Err(e) => {
            let why = if e.is_timeout() {
                "timed out".to_string()
            } else if e.is_builder() {
                format!("Failed to parse URL from {url}")
            } else {
                "fetch failed".to_string()
            };
            return Err(Fail::coded(
                502,
                format!("Could not reach Plaid ({why})."),
                "NETWORK",
            ));
        }
    };
    let status = res.status();
    let json: Value = res
        .bytes()
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(js::object);
    if !status.is_success() {
        let message = js::either_text(
            &[js::get(&json, "error_message")],
            &format!("Plaid returned an error ({}).", status.as_u16()),
        );
        return Err(Fail::coded(
            502,
            message,
            &js::either_text(&[js::get(&json, "error_code")], "PLAID_ERROR"),
        ));
    }
    Ok(json)
}

fn body(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// Asks Plaid something harmless to find out whether the saved keys work, so the setup guide can say so
/// before anyone tries to connect a bank.
pub async fn check_plaid(app: &Arc<App>) -> Res<Value> {
    let cfg = app.tick(|core| core.plaid_config()).await?;
    match plaid(
        app,
        "/institutions/get",
        body(json!({ "count": 1, "offset": 0, "country_codes": cfg.countries })),
    )
    .await
    {
        Ok(_) => Ok(json!({ "ok": true, "env": cfg.env })),
        Err(e) if e.is("INVALID_API_KEYS") => Err(Fail::coded(
            400,
            format!(
                "Plaid did not accept these keys. Check the client ID, and that the secret is the {} one.",
                if cfg.env == "sandbox" {
                    "Sandbox"
                } else {
                    "Production"
                }
            ),
            "INVALID_API_KEYS",
        )),
        Err(e) => Err(e),
    }
}

// ---------- a bank link the Plaid command-line tool already holds ----------
// If Plaid's own `plaid` command-line tool is installed on this computer and has a bank linked, the app
// reuses that link instead of asking for a new one. The CLI keeps the access token to itself (it only ever prints it masked),
// so this app never holds it: it asks the CLI for the transactions and reads what comes back.
// PLAID_CLI=off turns this off; PLAID_CLI=/path/to/plaid picks a specific binary.

static LONG_RUN: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9_-]{24,}", ""));
static ITEM_ID: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Za-z0-9_-]+$", ""));
static MOVEMENT: LazyLock<Regex> =
    LazyLock::new(|| re(r"\s+-\s+(purchase|refund|achat|remboursement)\s*$", "i"));

fn cli_missing(app: &App) -> Fail {
    Fail::coded(
        409,
        if app.plaid_cli_on {
            "This account is read through Plaid's command-line tool, which was not found on this computer. Install it again, or remove the account and connect the bank from the Accounts page."
        } else {
            "This account is read through Plaid's command-line tool, which is switched off here (PLAID_CLI=off)."
        },
        "PLAID_CLI_MISSING",
    )
}

async fn run_cli(app: &App, args: &[&str]) -> Res<String> {
    if !app.plaid_cli_on {
        return Err(cli_missing(app));
    }
    let bins: Vec<&str> = if app.plaid_cli.is_empty() {
        vec!["plaid", "/opt/homebrew/bin/plaid", "/usr/local/bin/plaid"]
    } else {
        vec![&app.plaid_cli]
    };
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    for bin in bins {
        let ran = process::run(Run {
            program: bin,
            args: &args,
            cwd: None,
            timeout: Duration::from_millis(60000),
            max_output: 32 * 1024 * 1024,
            close_input: false,
            end_on: None,
        })
        .await;
        if ran.missing {
            continue;
        }
        if ran.ok() {
            return Ok(ran.stdout);
        }
        // The tool reports problems as JSON; pass on its short code and message, never its raw output.
        let mut code = "PLAID_CLI".to_string();
        let mut detail = if ran.ended_late {
            "it did not answer in time"
        } else {
            "it stopped with an error"
        }
        .to_string();
        for line in ran.stderr.split('\n') {
            let Ok(j) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let error = js::at(&j, "error");
            if let Some(said) = js::get(error, "code").filter(|c| js::truthy(c)) {
                code = js::cut(&js::string(Some(said)), 60).to_string();
                let message = js::either_text(&[js::get(error, "message")], &detail);
                detail = js::cut(&LONG_RUN.replace_all(&message, "…"), 200).to_string();
            }
        }
        return Err(Fail::coded(
            502,
            format!(
                "The Plaid command-line tool could not do that: {detail}. Run \"plaid doctor\" in a terminal to check it."
            ),
            &code,
        ));
    }
    Err(cli_missing(app))
}

fn parse(text: &str) -> Res<Value> {
    serde_json::from_str(text).map_err(|e| {
        Fail::internal(format!(
            "The Plaid command-line tool printed something that is not JSON: {e}"
        ))
    })
}

// The bank links the tool holds: (item id, the bank's id at Plaid if it says).
async fn cli_items(app: &App) -> Res<Vec<(String, Option<Value>)>> {
    if !app.plaid_cli_on {
        return Ok(Vec::new());
    }
    let out = match run_cli(app, &["item", "list", "--json"]).await {
        Ok(out) => out,
        Err(e) if e.is("PLAID_CLI_MISSING") => return Ok(Vec::new()), // not installed: nothing to reuse
        Err(e) => return Err(e),
    };
    let json = parse(&out)?;
    Ok(js::at(&json, "items")
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter_map(|i| {
            js::at(i, "item_id")
                .as_str()
                .filter(|id| ITEM_ID.is_match(id))
                .map(|id| {
                    (
                        id.to_string(),
                        js::get(i, "institution_id")
                            .filter(|v| js::truthy(v))
                            .cloned(),
                    )
                })
        })
        .collect())
}

fn id_of(item: &Value) -> &str {
    js::at(item, "item_id").as_str().unwrap_or("")
}

/// Looks at the bank links the CLI holds. Where the tool is already in use here (the app shows one of
/// its links), a link the app does not show yet is added by itself. Anywhere else nothing is added: the
/// page is told how many links are waiting and offers them, and `force` (the person saying yes) takes
/// them up. `force` also brings back links that were removed from the app earlier.
pub async fn import_cli_items(app: &Arc<App>, force: bool) -> Res<usize> {
    if !app.plaid_cli_on {
        return Ok(0);
    }
    let found = cli_items(app).await?;
    let (mut items, hidden) = app
        .tick(move |core| {
            let mut hidden = core.store.list("hidden.json")?;
            if force && !hidden.is_empty() {
                hidden = Vec::new();
                core.store.write_list("hidden.json", Vec::new())?;
            }
            Ok((core.store.list("items.json")?, hidden))
        })
        .await?;
    let in_use = items
        .iter()
        .any(|i| js::at(i, "source").as_str() == Some("cli"));
    let mut imported = 0;
    if force || in_use {
        for (item_id, institution_id) in &found {
            if hidden.iter().any(|h| h.as_str() == Some(item_id))
                || items.iter().any(|i| id_of(i) == item_id)
            {
                continue;
            }
            let mut name = "Bank".to_string();
            if let Some(institution_id) = institution_id {
                let cfg = app.tick(|core| core.plaid_config()).await?;
                if cfg.configured {
                    // the name is only a label
                    if let Ok(r) = plaid(
                        app,
                        "/institutions/get_by_id",
                        body(
                            json!({ "institution_id": institution_id, "country_codes": cfg.countries }),
                        ),
                    )
                    .await
                        && let Some(found) =
                            js::get(js::at(&r, "institution"), "name").filter(|n| js::truthy(n))
                    {
                        name = js::string(Some(found));
                    }
                }
            }
            items.push(json!({ "item_id": item_id, "source": "cli", "institution": js::cut(&name, 80), "cursor": null, "accounts": [], "added_at": js::now_iso(), "last_sync": null, "error": null }));
            imported += 1;
        }
    }
    let waiting = found
        .iter()
        .filter(|(id, _)| !items.iter().any(|i| id_of(i) == id))
        .count();
    app.tick(move |core| {
        if imported > 0 {
            core.store.write_list("items.json", items)?;
        }
        core.tool_links = waiting;
        Ok(())
    })
    .await?;
    Ok(imported)
}

/// "Corner Store 1234 - Purchase" -> "Corner Store 1234": some banks add the kind of movement after the merchant.
pub fn tidy_name(name: Option<&Value>) -> String {
    let name = js::either_text(&[name], "Unknown");
    let name = MOVEMENT.replace(&name, "");
    let name = js::squash(&name);
    let name = js::trim(&name);
    if name.is_empty() {
        "Unknown".to_string()
    } else {
        name.to_string()
    }
}

// An account as the app keeps it, from what Plaid says about it.
fn account(x: &Value) -> Value {
    let mut a = Map::new();
    js::put(&mut a, "id", js::get(x, "account_id").cloned());
    a.insert(
        "name".into(),
        json!(js::either_text(
            &[js::get(x, "name"), js::get(x, "official_name")],
            "Account"
        )),
    );
    a.insert(
        "mask".into(),
        js::either(&[js::get(x, "mask")])
            .filter(|v| js::truthy(v))
            .cloned()
            .unwrap_or_else(|| json!("")),
    );
    a.insert(
        "type".into(),
        js::either(&[js::get(x, "subtype"), js::get(x, "type")])
            .filter(|v| js::truthy(v))
            .cloned()
            .unwrap_or_else(|| json!("")),
    );
    Value::Object(a)
}

/// How many transactions a sync brought, changed and took away.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Counts {
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
}

impl Counts {
    pub fn to_json(self) -> Value {
        json!({ "added": self.added, "modified": self.modified, "removed": self.removed })
    }
}

fn key_of(t: &Value) -> String {
    js::string(js::get(t, "transaction_id"))
}

// Reads everything the CLI can see for this bank and replaces what the app had for it.
async fn sync_cli_item(app: &Arc<App>, item: &Value) -> Res<Counts> {
    let item_id = id_of(item).to_string();
    let (start, end) = (days_ago(730), days_ago(0));
    let mut rows: Vec<Value> = Vec::new();
    let mut accounts: Option<Vec<Value>> = None;
    let mut total = f64::INFINITY;
    while (rows.len() as f64) < total {
        let offset = rows.len().to_string();
        let out = parse(
            &run_cli(
                app,
                &[
                    "transactions",
                    "list",
                    "--item",
                    &item_id,
                    "--json",
                    "--count",
                    "500",
                    "--offset",
                    &offset,
                    "--start-date",
                    &start,
                    "--end-date",
                    &end,
                ],
            )
            .await?,
        )?;
        let empty = js::object();
        let part = match js::get(&out, "items").filter(|i| js::truthy(i)) {
            Some(list) => {
                let list = list.as_array().map(Vec::as_slice).unwrap_or(&[]);
                list.iter()
                    .find(|i| {
                        js::get(js::at(i, "item"), "item_id").and_then(Value::as_str)
                            == Some(&item_id)
                    })
                    .or_else(|| list.first().filter(|i| js::truthy(i)))
                    .unwrap_or(&empty)
            }
            None => &out,
        };
        if let Some(listed) = js::at(part, "accounts").as_array() {
            accounts = Some(listed.iter().map(account).collect());
        }
        let counted = js::number(js::get(part, "total_transactions"));
        total = if counted.is_nan() { 0.0 } else { counted };
        match js::at(part, "transactions")
            .as_array()
            .filter(|page| !page.is_empty())
        {
            Some(page) => rows.extend(page.iter().cloned()),
            None => break,
        }
    }
    let item = item.clone();
    app.tick(move |core| {
        core.follow_settled(&rows.iter().collect::<Vec<_>>())?;
        let mut all = core.store.map("transactions.json")?;
        let before: Vec<String> = all
            .iter()
            .filter(|(_, t)| js::at(t, "item").as_str() == Some(&item_id))
            .map(|(k, _)| k.clone())
            .collect();
        for k in &before {
            all.shift_remove(k);
        }
        for t in &rows {
            let mut row = Map::new();
            js::put(&mut row, "id", js::get(t, "transaction_id").cloned());
            row.insert("item".into(), json!(item_id));
            js::put(&mut row, "account", js::get(t, "account_id").cloned());
            js::put(
                &mut row,
                "date",
                js::either(&[js::get(t, "authorized_date"), js::get(t, "date")]).cloned(),
            );
            row.insert(
                "name".into(),
                json!(tidy_name(js::either(&[
                    js::get(t, "merchant_name"),
                    js::get(t, "name")
                ]))),
            );
            row.insert(
                "text".into(),
                json!(js::string_or_empty(js::get(t, "name"))),
            );
            row.insert(
                "logo".into(),
                js::get(t, "logo_url")
                    .filter(|v| js::truthy(v))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            row.insert("amount".into(), js::num(-js::number(js::get(t, "amount"))));
            row.insert("primary".into(), Value::Null);
            row.insert("detailed".into(), Value::Null);
            row.insert(
                "legacy".into(),
                js::get(t, "category")
                    .filter(|c| c.is_array())
                    .cloned()
                    .unwrap_or_else(|| json!([])),
            );
            row.insert(
                "pending".into(),
                json!(js::truthy_opt(js::get(t, "pending"))),
            );
            all.insert(key_of(t), Value::Object(row));
        }
        core.store.write_map("transactions.json", all)?;
        let mut items = core.store.list("items.json")?;
        if let Some(mine) = items
            .iter_mut()
            .find(|i| id_of(i) == item_id)
            .and_then(Value::as_object_mut)
        {
            let kept = accounts.unwrap_or_else(|| {
                js::get(&item, "accounts")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
            });
            mine.insert("accounts".into(), Value::Array(kept));
            mine.insert("last_sync".into(), json!(js::now_iso()));
            mine.insert("error".into(), Value::Null);
            core.store.write_list("items.json", items)?;
        }
        let had: HashSet<&String> = before.iter().collect();
        let has: HashSet<String> = rows.iter().map(key_of).collect();
        Ok(Counts {
            added: rows.iter().filter(|t| !had.contains(&key_of(t))).count(),
            modified: 0,
            removed: before.iter().filter(|k| !has.contains(*k)).count(),
        })
    })
    .await
}

// ---------- connecting a bank ----------
// Connecting a bank happens on a page Plaid hosts, opened in your own browser, so the bank's sign-in
// (and its pop-ups and redirects) never runs inside this app. The app then asks Plaid how it went.
// When the person is done there, Plaid sends them to a page of this app's own (public/linked.html),
// which closes itself or says where to go; the desktop app's window comes to the front.

fn local_user_id(core: &Core) -> Res<String> {
    if let Some(saved) = core.store.read("user.json")?
        && let Some(id) = js::get(&saved, "id").filter(|id| js::truthy(id))
    {
        return Ok(js::string(Some(id)));
    }
    let id = format!("local-{}", random_id());
    core.store.write("user.json", &json!({ "id": id }))?;
    Ok(id)
}

/// `host` is the address this app was reached at, such as `localhost:4319`: where Plaid sends the person back to.
pub async fn start_link(app: &Arc<App>, item_id: Option<Value>, host: &str) -> Res<Value> {
    let wanted = item_id.filter(js::truthy);
    let (cfg, item, user) = app
        .tick(move |core| {
            let cfg = core.plaid_config()?;
            let item = match &wanted {
                Some(id) => Some(
                    core.store
                        .list("items.json")?
                        .into_iter()
                        .find(|i| js::get(i, "item_id") == Some(id))
                        .ok_or_else(|| Fail::new(404, "That connection was not found."))?,
                ),
                None => None,
            };
            Ok((cfg, item, local_user_id(core)?))
        })
        .await?;
    let id = random_id();
    let back = format!(
        "http://{host}/linked.html?id={id}{}",
        if app.desktop.is_some() { "&in=app" } else { "" }
    );
    let mut request = body(
        json!({ "client_name": crate::NAME, "user": { "client_user_id": user }, "country_codes": cfg.countries, "language": "en", "hosted_link": { "completion_redirect_uri": back } }),
    );
    // With an existing connection this opens in update mode, to repair a sign-in that expired.
    match &item {
        Some(item) if js::at(item, "source").as_str() == Some("cli") => {
            return Err(Fail::coded(
                409,
                "This bank link is kept by the Plaid command-line tool. To repair its sign-in, run \"plaid link\" in a terminal.",
                "CLI_ITEM",
            ));
        }
        Some(item) if is_local(item) => {
            return Err(Fail::new(400, "That account is not a bank connection."));
        }
        Some(item) => {
            js::put(
                &mut request,
                "access_token",
                js::get(item, "access_token").cloned(),
            );
            request.insert(
                "update".into(),
                json!({ "account_selection_enabled": true }),
            );
        }
        None => {
            request.insert("products".into(), json!(["transactions"]));
            request.insert("transactions".into(), json!({ "days_requested": 730 }));
        }
    }
    if !cfg.redirect_uri.is_empty() {
        request.insert("redirect_uri".into(), json!(cfg.redirect_uri));
    }
    let r = match plaid(app, "/link/token/create", request.clone()).await {
        // Should Plaid not take the way back, its page is still worth having without one.
        Err(e) if e.is("INVALID_FIELD") => {
            request.insert("hosted_link".into(), json!({}));
            plaid(app, "/link/token/create", request).await?
        }
        other => other?,
    };
    let Some(url) = js::get(&r, "hosted_link_url")
        .filter(|u| js::truthy(u))
        .cloned()
    else {
        return Err(Fail::coded(
            502,
            "Plaid did not return a page to open. Check that your Plaid account can use Hosted Link.",
            "NO_HOSTED_LINK",
        ));
    };
    let (key, token, for_item) = (
        id.clone(),
        js::at(&r, "link_token").clone(),
        item.as_ref().map(|i| id_of(i).to_string()),
    );
    app.tick(move |core| {
        let now = js::now_ms();
        core.linking
            .retain(|_, pending| now - pending.started <= 3_600_000);
        core.linking.insert(
            key,
            Linking {
                token,
                item: for_item,
                started: now,
                finished: false,
                forward: false,
            },
        );
        Ok(())
    })
    .await?;
    Ok(json!({ "id": id, "url": url }))
}

/// Brings the desktop app's window to the front, once for each attempt. Called when Plaid sends the person
/// back, and when Plaid says they are done, whichever is first; an id nobody was given does nothing.
pub async fn come_forward(app: &Arc<App>, id: &str) {
    let key = id.to_string();
    let first = app
        .tick(move |core| {
            Ok(core
                .linking
                .get_mut(&key)
                .is_some_and(|pending| !std::mem::replace(&mut pending.forward, true)))
        })
        .await
        .unwrap_or(false);
    if first && let Some(desktop) = app.desktop.clone() {
        let _ = tokio::task::spawn_blocking(move || desktop.come_forward()).await;
    }
}

/// Has the person finished on Plaid's page? The first time they have, that is all the answer says, so the
/// page can stop telling them to go there; asked again, the new connection is saved and synced.
pub async fn check_link(app: &Arc<App>, id: Option<Value>) -> Res<Value> {
    let key = js::string(id.as_ref());
    let look = key.clone();
    let pending = app
        .tick(move |core| {
            Ok(core
                .linking
                .get(&look)
                .map(|p| (p.token.clone(), p.item.clone(), p.finished)))
        })
        .await?;
    let Some((token, for_item, known)) = pending else {
        return Err(Fail::coded(
            404,
            "That connection attempt has expired. Start again.",
            "LINK_EXPIRED",
        ));
    };
    let r = plaid(app, "/link/token/get", body(json!({ "link_token": token }))).await?;
    let sessions = js::at(&r, "link_sessions")
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let added: Vec<&Value> = sessions
        .iter()
        .flat_map(|session| {
            js::at(js::at(session, "results"), "item_add_results")
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
        })
        .filter(|x| js::truthy_opt(js::get(x, "public_token")))
        .collect();
    let ended = !added.is_empty()
        || sessions
            .iter()
            .any(|session| js::truthy_opt(js::get(session, "finished_at")));
    if ended && !known {
        let mark = key.clone();
        app.tick(move |core| {
            if let Some(pending) = core.linking.get_mut(&mark) {
                pending.finished = true;
            }
            Ok(())
        })
        .await?;
        come_forward(app, &key).await;
        return Ok(json!({ "done": false, "finished": true }));
    }
    let forget = || {
        let (app, key) = (app.clone(), key.clone());
        async move {
            app.tick(move |core| {
                core.linking.remove(&key);
                Ok(())
            })
            .await
        }
    };
    if !added.is_empty() {
        forget().await?;
        let mut total = Counts::default();
        let mut banks = Vec::new();
        for x in added {
            let got = app
                .exclusive(exchange(
                    app,
                    js::get(x, "public_token"),
                    js::get(x, "institution"),
                ))
                .await?;
            total.added += got.added;
            total.modified += got.modified;
            total.removed += got.removed;
            banks.push(bank_name(js::get(x, "institution")));
        }
        return Ok(
            json!({ "done": true, "added": total.added, "modified": total.modified, "removed": total.removed, "banks": banks }),
        );
    }
    if ended {
        forget().await?;
        // A repaired sign-in adds nothing new: sync the connection it was for.
        if let Some(for_item) = for_item {
            let item = app
                .tick(move |core| {
                    Ok(core
                        .store
                        .list("items.json")?
                        .into_iter()
                        .find(|i| id_of(i) == for_item))
                })
                .await?;
            if let Some(item) = item {
                let got = app.exclusive(sync_item(app, &item)).await?;
                return Ok(
                    json!({ "done": true, "repaired": true, "added": got.added, "modified": got.modified, "removed": got.removed }),
                );
            }
        }
        return Ok(json!({ "done": true, "cancelled": true }));
    }
    Ok(json!({ "done": false }))
}

fn bank_name(institution: Option<&Value>) -> String {
    let name = js::either_text(
        &[institution
            .filter(|i| js::truthy(i))
            .and_then(|i| js::get(i, "name"))],
        "Bank",
    );
    js::cut(&name, 80).to_string()
}

// A transaction as the app keeps it, from what Plaid sends.
fn trim(t: &Value, item_id: &str) -> Value {
    let pfc = js::at(t, "personal_finance_category");
    let or_null = |v: Option<&Value>| v.filter(|v| js::truthy(v)).cloned().unwrap_or(Value::Null);
    let mut row = Map::new();
    js::put(&mut row, "id", js::get(t, "transaction_id").cloned());
    row.insert("item".into(), json!(item_id));
    js::put(&mut row, "account", js::get(t, "account_id").cloned());
    js::put(
        &mut row,
        "date",
        js::either(&[js::get(t, "authorized_date"), js::get(t, "date")]).cloned(),
    );
    row.insert(
        "name".into(),
        js::either(&[js::get(t, "merchant_name"), js::get(t, "name")])
            .filter(|v| js::truthy(v))
            .cloned()
            .unwrap_or_else(|| json!("Unknown")),
    );
    row.insert("logo".into(), or_null(js::get(t, "logo_url")));
    row.insert("amount".into(), js::num(-js::number(js::get(t, "amount")))); // Plaid counts money out as positive; this app counts money in as positive.
    row.insert("primary".into(), or_null(js::get(pfc, "primary")));
    row.insert("detailed".into(), or_null(js::get(pfc, "detailed")));
    row.insert(
        "pending".into(),
        json!(js::truthy_opt(js::get(t, "pending"))),
    );
    Value::Object(row)
}

fn list_of(page: &Value, key: &str) -> Vec<Value> {
    js::at(page, key).as_array().cloned().unwrap_or_default()
}

pub async fn sync_item(app: &Arc<App>, item: &Value) -> Res<Counts> {
    if js::at(item, "source").as_str() == Some("cli") {
        return sync_cli_item(app, item).await;
    }
    if is_local(item) {
        return Ok(Counts::default());
    }
    let token = js::get(item, "access_token").cloned();
    let started = js::get(item, "cursor").filter(|c| js::truthy(c)).cloned();
    let mut cursor = started.clone();
    let (mut added, mut modified, mut removed): (Vec<Value>, Vec<Value>, Vec<Value>) =
        (Vec::new(), Vec::new(), Vec::new());
    let mut more = true;
    let mut retries = 0;
    while more {
        let mut request = Map::new();
        js::put(&mut request, "access_token", token.clone());
        request.insert("count".into(), json!(500));
        js::put(&mut request, "cursor", cursor.clone().filter(js::truthy));
        let page = match plaid(app, "/transactions/sync", request).await {
            Ok(page) => page,
            // Plaid asks for a restart from the first cursor if the data changed while paging.
            Err(e) if e.is("TRANSACTIONS_SYNC_MUTATION_DURING_PAGINATION") && retries < 3 => {
                retries += 1;
                cursor = started.clone();
                added.clear();
                modified.clear();
                removed.clear();
                continue;
            }
            Err(e) => return Err(e),
        };
        added.extend(list_of(&page, "added"));
        modified.extend(list_of(&page, "modified"));
        removed.extend(list_of(&page, "removed"));
        cursor = js::get(&page, "next_cursor").cloned();
        more = js::truthy_opt(js::get(&page, "has_more"));
    }
    let mut accounts: Vec<Value> = js::get(item, "accounts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut request = Map::new();
    js::put(&mut request, "access_token", token);
    match plaid(app, "/accounts/get", request).await {
        Ok(a) => {
            accounts = js::at(&a, "accounts")
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .map(account)
                .collect()
        }
        Err(e) if accounts.is_empty() => return Err(e),
        Err(_) => {}
    }

    let item_id = id_of(item).to_string();
    app.tick(move |core| {
        core.follow_settled(&added.iter().chain(&modified).collect::<Vec<_>>())?;
        let mut all = core.store.map("transactions.json")?;
        for r in &removed {
            all.shift_remove(&key_of(r));
        }
        for t in added.iter().chain(&modified) {
            all.insert(key_of(t), trim(t, &item_id));
        }
        core.store.write_map("transactions.json", all)?;

        let mut items = core.store.list("items.json")?;
        if let Some(mine) = items
            .iter_mut()
            .find(|i| id_of(i) == item_id)
            .and_then(Value::as_object_mut)
        {
            match cursor {
                Some(cursor) => mine.insert("cursor".into(), cursor),
                None => mine.shift_remove("cursor"),
            };
            mine.insert("accounts".into(), Value::Array(accounts));
            mine.insert("last_sync".into(), json!(js::now_iso()));
            mine.insert("error".into(), Value::Null);
            core.store.write_list("items.json", items)?;
        }
        Ok(Counts {
            added: added.len(),
            modified: modified.len(),
            removed: removed.len(),
        })
    })
    .await
}

// What went wrong with one bank, as the page and items.json hold it.
fn problem(e: &Fail) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("message".into(), json!(e.message));
    if e.status.is_some() {
        out.insert("code".into(), json!(e.code));
    }
    out
}

/// Asks every bank for what is new. With `only`, just the one bank with that id.
pub async fn sync_all(app: &Arc<App>, only: Option<String>) -> Res<Value> {
    let mut cli_error = None;
    if only.is_none()
        && let Err(e) = import_cli_items(app, false).await
    {
        cli_error = Some(e);
    }
    let wanted = only.clone();
    let items: Vec<Value> = app
        .tick(move |core| {
            Ok(core
                .store
                .list("items.json")?
                .into_iter()
                .filter(|i| wanted.as_deref().is_none_or(|only| id_of(i) == only))
                .collect())
        })
        .await?;
    if only.is_some() && items.is_empty() {
        return Err(Fail::new(404, "That connection was not found."));
    }
    let mut total = Counts::default();
    let mut errors: Vec<Value> = Vec::new();
    for item in &items {
        match sync_item(app, item).await {
            Ok(r) => {
                total.added += r.added;
                total.modified += r.modified;
                total.removed += r.removed;
            }
            Err(e) => {
                let mut entry = Map::new();
                js::put(&mut entry, "item", js::get(item, "item_id").cloned());
                js::put(
                    &mut entry,
                    "institution",
                    js::either(&[js::get(item, "label"), js::get(item, "institution")]).cloned(),
                );
                entry.extend(problem(&e));
                errors.push(Value::Object(entry));
                let item_id = id_of(item).to_string();
                app.tick(move |core| {
                    let mut fresh = core.store.list("items.json")?;
                    if let Some(mine) = fresh
                        .iter_mut()
                        .find(|i| id_of(i) == item_id)
                        .and_then(Value::as_object_mut)
                    {
                        mine.insert("error".into(), Value::Object(problem(&e)));
                        core.store.write_list("items.json", fresh)?;
                    }
                    Ok(())
                })
                .await?;
            }
        }
    }
    if let Some(e) = cli_error.filter(|_| errors.is_empty()) {
        let mut entry = body(json!({ "item": null, "institution": "Plaid command-line tool" }));
        entry.extend(problem(&e));
        errors.push(Value::Object(entry));
    }
    Ok(
        json!({ "added": total.added, "modified": total.modified, "removed": total.removed, "errors": errors }),
    )
}

async fn exchange(
    app: &Arc<App>,
    public_token: Option<&Value>,
    institution: Option<&Value>,
) -> Res<Counts> {
    let Some(public_token) = public_token
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
    else {
        return Err(Fail::new(400, "Missing public token."));
    };
    let r = plaid(
        app,
        "/item/public_token/exchange",
        body(json!({ "public_token": public_token })),
    )
    .await?;
    let label = bank_name(institution);
    // A direct link to a bank replaces the command-line tool's link to the same bank, so nothing is counted twice.
    let item = app
        .tick(move |core| {
            let all = core.store.list("items.json")?;
            let replaced: Vec<Value> = all.iter().filter(|i| js::at(i, "source").as_str() == Some("cli") && js::at(i, "institution").as_str() == Some(&label)).filter_map(|i| js::get(i, "item_id").cloned()).collect();
            if !replaced.is_empty() {
                let mut hidden = core.store.list("hidden.json")?;
                for id in &replaced {
                    if !hidden.contains(id) {
                        hidden.push(id.clone());
                    }
                }
                let mut seen: Vec<Value> = Vec::new();
                hidden.retain(|h| {
                    let first = !seen.contains(h);
                    seen.push(h.clone());
                    first
                });
                core.store.write_list("hidden.json", hidden)?;
                let mut txs = core.store.map("transactions.json")?;
                txs.retain(|_, t| !js::get(t, "item").is_some_and(|i| replaced.contains(i)));
                core.store.write_map("transactions.json", txs)?;
            }
            // The same connection coming back (Plaid can hand an update back as a new link) keeps the name you
            // gave it and the day you first added it.
            let was = all.iter().find(|i| js::get(i, "item_id") == js::get(&r, "item_id"));
            let added_at = was.and_then(|was| js::get(was, "added_at")).filter(|at| js::truthy(at)).cloned().unwrap_or_else(|| json!(js::now_iso()));
            let label_was = was.and_then(|was| js::get(was, "label")).filter(|name| js::truthy(name)).cloned();
            let mut items: Vec<Value> = all.iter().filter(|i| js::get(i, "item_id") != js::get(&r, "item_id") && !js::get(i, "item_id").is_some_and(|id| replaced.contains(id))).cloned().collect();
            let mut item = Map::new();
            js::put(&mut item, "item_id", js::get(&r, "item_id").cloned());
            js::put(&mut item, "access_token", js::get(&r, "access_token").cloned());
            item.insert("institution".into(), json!(label));
            item.extend(body(json!({ "cursor": null, "accounts": [], "added_at": added_at, "last_sync": null, "error": null })));
            js::put(&mut item, "label", label_was);
            let item = Value::Object(item);
            items.push(item.clone());
            core.store.write_list("items.json", items)?;
            Ok(item)
        })
        .await?;
    sync_item(app, &item).await
}

pub async fn disconnect(app: &Arc<App>, item_id: Option<Value>) -> Res<Value> {
    let wanted = item_id.clone();
    let (items, item) = app
        .tick(move |core| {
            let items = core.store.list("items.json")?;
            let item = items
                .iter()
                .find(|i| {
                    wanted
                        .as_ref()
                        .is_some_and(|id| id.is_string() && js::get(i, "item_id") == Some(id))
                })
                .cloned()
                .ok_or_else(|| Fail::new(404, "That connection was not found."))?;
            if js::at(&item, "source").as_str() == Some("cli") {
                // The link belongs to the Plaid command-line tool, so it is left in place there; the app just stops using it.
                let mut hidden = core.store.list("hidden.json")?;
                if let Some(id) = &wanted
                    && !hidden.contains(id)
                {
                    hidden.push(id.clone());
                    core.store.write_list("hidden.json", hidden)?;
                }
            }
            Ok((items, item))
        })
        .await?;
    let kept = js::at(&item, "source").as_str() == Some("cli");
    let mut warning = None;
    if !kept && !is_local(&item) {
        let mut request = Map::new();
        js::put(
            &mut request,
            "access_token",
            js::get(&item, "access_token").cloned(),
        );
        if let Err(e) = plaid(app, "/item/remove", request).await {
            warning = Some(format!(
                "Removed from this computer, but Plaid did not confirm: {}",
                e.message
            ));
        }
    }
    let gone = id_of(&item).to_string();
    let offer_again = kept && app.plaid_cli_on;
    app.tick(move |core| {
        core.store.write_list(
            "items.json",
            items.into_iter().filter(|i| id_of(i) != gone).collect(),
        )?;
        let mut all = core.store.map("transactions.json")?;
        all.retain(|_, t| js::at(t, "item").as_str() != Some(&gone));
        core.store.write_map("transactions.json", all)?;
        if offer_again {
            core.tool_links += 1; // the tool still holds it, so the page may offer it again
        }
        core.drop_orphans()
    })
    .await?;
    Ok(json!({ "warning": warning, "kept": kept }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lose_the_kind_of_movement_some_banks_add() {
        assert_eq!(
            tidy_name(Some(&json!("Corner  Store 1234 - Purchase"))),
            "Corner Store 1234"
        );
        assert_eq!(
            tidy_name(Some(&json!("Dépanneur  -  ACHAT  "))),
            "Dépanneur"
        );
        assert_eq!(
            tidy_name(Some(&json!("Half - purchased"))),
            "Half - purchased"
        );
        assert_eq!(tidy_name(Some(&json!(""))), "Unknown");
        assert_eq!(tidy_name(None), "Unknown");
        assert_eq!(tidy_name(Some(&json!(" - refund"))), "Unknown");
    }

    #[test]
    fn a_transaction_from_plaid_is_kept_with_money_in_as_positive() {
        let t = json!({ "transaction_id": "t3", "account_id": "a1", "date": "2026-12-03", "authorized_date": "2026-12-02", "name": "LOBLAWS #1021", "merchant_name": "Loblaws", "logo_url": "https://logo.test/l.png", "amount": 80.5, "pending": false, "personal_finance_category": { "primary": "FOOD_AND_DRINK", "detailed": "FOOD_AND_DRINK_GROCERIES" } });
        assert_eq!(
            js::stringify(&trim(&t, "item-1")),
            r#"{"id":"t3","item":"item-1","account":"a1","date":"2026-12-02","name":"Loblaws","logo":"https://logo.test/l.png","amount":-80.5,"primary":"FOOD_AND_DRINK","detailed":"FOOD_AND_DRINK_GROCERIES","pending":false}"#
        );
        let bare = json!({ "transaction_id": "t9", "amount": -2840, "date": "2026-12-01" });
        assert_eq!(
            js::stringify(&trim(&bare, "item-1")),
            r#"{"id":"t9","item":"item-1","date":"2026-12-01","name":"Unknown","logo":null,"amount":2840,"primary":null,"detailed":null,"pending":false}"#
        );
    }
}
