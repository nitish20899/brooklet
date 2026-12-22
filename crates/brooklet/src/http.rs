//! The HTTP side: which address does what, who may ask, and what every answer carries with it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method};
use axum::response::Response;
use http_body_util::BodyExt;
use rust_embed::RustEmbed;
use serde_json::{Value, json};

use crate::app::{App, Core, warn};
use crate::error::{Fail, Res};
use crate::{ai, assistant, backup, filing, js, plaid};

/// The page itself: everything in public/. Built into the program for a release; read from the folder
/// while developing, so a change to the page shows without building again.
#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/../../public"]
struct Page;

// The page may load nothing from anywhere else, except merchant logos (images) when you turn those on.
const CSP: &str = "default-src 'self'; script-src 'self'; connect-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; object-src 'none'";
const JSON: &str = "application/json; charset=utf-8";
const HEADER: &str = "local-app";
const SMALL: usize = 400_000;
const BIG: usize = 40 * 1024 * 1024; // a CSV export or a backup can be many megabytes

fn send(status: u16, body: impl Into<Body>, kind: &str) -> Response {
    Response::builder()
        .status(status)
        .header("Content-Type", kind)
        .header("Cache-Control", "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "no-referrer")
        .header("Content-Security-Policy", CSP)
        .body(body.into())
        .expect("a status and headers that are always valid")
}

fn send_json(status: u16, body: &Value) -> Response {
    send(status, js::stringify(body), JSON)
}

// A header as the page's own server has always read it: several of the same name joined with commas.
fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    let text = |v: &axum::http::HeaderValue| {
        v.as_bytes()
            .iter()
            .map(|b| char::from(*b))
            .collect::<String>()
    };
    let mut all = headers.get_all(name).iter().map(text);
    let first = all.next()?;
    Some(all.fold(first, |joined, next| format!("{joined}, {next}")))
}

/// One file of the page, by its exact name, and what kind of file it is.
fn page(path: &str) -> Option<(std::borrow::Cow<'static, [u8]>, &'static str)> {
    if path.contains("..") || path.contains('\\') || path.contains('\0') {
        return None;
    }
    let name = if path == "/" {
        "index.html"
    } else {
        path.strip_prefix('/')?
    };
    // Asked for by its exact name: a folder on disk that ignores letter case must not change the answer.
    if !Page::iter().any(|file| file == name) {
        return None;
    }
    let kind = match name.rsplit_once('.').map_or("", |(_, ending)| ending) {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => JSON,
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    Some((Page::get(name)?.data, kind))
}

// Only this computer's own page may call the API: the Host must be local, and anything that changes
// data must come from this page (same Origin) with the custom header a cross-site form cannot send.
fn from_this_page(headers: &HeaderMap, port: u16) -> bool {
    if let Some(origin) = header(headers, "origin").filter(|o| !o.is_empty())
        && origin != format!("http://localhost:{port}")
        && origin != format!("http://127.0.0.1:{port}")
    {
        return false;
    }
    header(headers, "x-requested-with").as_deref() == Some(HEADER)
}

async fn read_body(body: Body, limit: usize) -> Res<Value> {
    let mut body = body;
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame =
            frame.map_err(|e| Fail::internal(format!("The request could not be read: {e}")))?;
        if let Ok(data) = frame.into_data() {
            if bytes.len() + data.len() > limit {
                return Err(Fail::new(413, "That is too large."));
            }
            bytes.extend_from_slice(&data);
        }
    }
    if bytes.is_empty() {
        return Ok(js::object());
    }
    serde_json::from_str(&String::from_utf8_lossy(&bytes))
        .map_err(|_| Fail::new(400, "Request body is not valid JSON."))
}

/// Every request comes through here.
pub async fn handle(State(app): State<Arc<App>>, req: Request) -> Response {
    match answer(&app, req).await {
        Ok(response) => response,
        Err(e) => {
            if e.status.is_none() {
                warn(&e.message);
            }
            send_json(
                e.status.unwrap_or(500),
                &json!({ "error": if e.message.is_empty() { "Something went wrong." } else { &e.message }, "code": e.code }),
            )
        }
    }
}

// Work that must not stop half way when the page goes away: it runs on its own until it is done.
async fn to_the_end(
    work: impl Future<Output = Res<Option<Value>>> + Send + 'static,
) -> Res<Option<Value>> {
    tokio::spawn(work)
        .await
        .unwrap_or_else(|_| Err(Fail::internal("Something went wrong.")))
}

async fn answer(app: &Arc<App>, req: Request) -> Res<Response> {
    let port = app.port.load(Ordering::Relaxed);
    let host = req
        .headers()
        .get("host")
        .map(|v| {
            v.as_bytes()
                .iter()
                .map(|b| char::from(*b))
                .collect::<String>()
        })
        .unwrap_or_default();
    if host != format!("localhost:{port}") && host != format!("127.0.0.1:{port}") {
        return Ok(send_json(
            403,
            &json!({ "error": "This app only answers on this computer." }),
        ));
    }
    let url = url::Url::parse(&format!("http://{host}"))
        .and_then(|base| base.join(&req.uri().to_string()))
        .map_err(|_| Fail::internal("Invalid URL"))?;
    let path = url.path().to_string();
    let found = if req.method() == Method::GET {
        if let Some((file, kind)) = page(&path) {
            // Where Plaid sends the person when they are done on its page.
            if path == "/linked.html"
                && let Some((_, id)) = url.query_pairs().find(|(name, _)| name == "id")
            {
                plaid::come_forward(app, &id).await;
            }
            return Ok(send(200, file, kind));
        }
        let fresh = url
            .query_pairs()
            .find(|(name, _)| name == "fresh")
            .is_some_and(|(_, value)| value == "1");
        let app = app.clone();
        to_the_end(async move { get(&app, &path, fresh).await }).await?
    } else if req.method() == Method::POST && path.starts_with("/api/") {
        if !from_this_page(req.headers(), port) {
            return Ok(send_json(
                403,
                &json!({ "error": "Request refused: it did not come from this page." }),
            ));
        }
        let big =
            path == "/api/import/csv" || path == "/api/restore" || path == "/api/desktop/save";
        let body = read_body(req.into_body(), if big { BIG } else { SMALL }).await?;
        match path.as_str() {
            // Closing the request (the page's Stop button) ends the run: these two are dropped with it.
            "/api/ai/chat" => Some(chat(app, body).await?),
            "/api/ai/budgets" => Some(suggest_budgets(app, body).await?),
            _ => {
                let app = app.clone();
                to_the_end(async move { post(&app, &path, body, &host).await }).await?
            }
        }
    } else {
        None
    };
    Ok(match found {
        Some(body) => send_json(200, &body),
        None => send_json(404, &json!({ "error": "Not found." })),
    })
}

async fn get(app: &Arc<App>, path: &str, fresh: bool) -> Res<Option<Value>> {
    Ok(Some(match path {
        "/api/data" => {
            app.ready().await;
            app.tick(|core| Ok(core.build_data()?.to_json())).await?
        }
        "/api/ai/status" => ai::status(app, fresh).await?.to_json(),
        "/api/settings" => app.tick(|core| core.settings_view()).await?,
        _ => return Ok(None),
    }))
}

// What reading a property of a body that is `null` has always answered.
fn null_read(property: &str) -> Fail {
    Fail::internal(format!(
        "Cannot read properties of null (reading '{property}')"
    ))
}

fn needs(body: &Value, property: &str) -> Res<()> {
    if body.is_null() {
        Err(null_read(property))
    } else {
        Ok(())
    }
}

// A change to the files that needs no waiting: it takes its turn, then runs in one go.
async fn once(
    app: &Arc<App>,
    body: Value,
    first: &'static str,
    work: impl FnOnce(&mut Core, &Value) -> Res<Value> + Send + 'static,
) -> Res<Value> {
    app.once(move |core| {
        needs(&body, first)?;
        work(core, &body)
    })
    .await
}

async fn post(app: &Arc<App>, path: &str, body: Value, host: &str) -> Res<Option<Value>> {
    let field = |name: &str| js::get(&body, name).cloned();
    Ok(Some(match path {
        // accounts
        "/api/plaid/check" => plaid::check_plaid(app).await?,
        // Opening a link in your browser and saving a file through the system's own window: the desktop app only.
        "/api/desktop/open" => desktop_open(app, &body).await?,
        "/api/desktop/save" => desktop_save(app, &body).await?,
        "/api/link/start" => {
            needs(&body, "item")?;
            plaid::start_link(app, field("item"), host).await?
        }
        "/api/link/check" => {
            needs(&body, "id")?;
            plaid::check_link(app, field("id")).await?
        }
        "/api/sync" => {
            needs(&body, "item")?;
            let only = js::at(&body, "item")
                .as_str()
                .filter(|item| !item.is_empty())
                .map(str::to_string);
            let r = app.exclusive(plaid::sync_all(app, only)).await?;
            filing::auto_file_later(app, false).await; // carries on after the answer is sent
            r
        }
        "/api/import-cli" => {
            json!({ "imported": app.exclusive(plaid::import_cli_items(app, true)).await? })
        }
        "/api/item/rename" => {
            once(app, body, "item", |core, body| {
                core.rename_item(js::get(body, "item"), js::get(body, "name"))
            })
            .await?
        }
        "/api/disconnect" => {
            app.exclusive(async {
                needs(&body, "item")?;
                plaid::disconnect(app, field("item")).await
            })
            .await?
        }
        "/api/sample" => {
            once(app, body, "on", |core, body| {
                core.set_sample(js::get(body, "on") != Some(&Value::Bool(false)))
            })
            .await?
        }
        "/api/import/csv" => {
            let (report, imported) = app
                .once(move |core| {
                    needs(&body, "text")?;
                    core.import_csv(&body)
                })
                .await?;
            if imported > 0 {
                filing::auto_file_later(app, true).await;
            }
            report
        }
        // transactions
        "/api/tx/add" => once(app, body, "date", |core, body| core.add_manual(body)).await?,
        "/api/categorize" => {
            once(app, body, "id", |core, body| {
                core.categorize(
                    js::get(body, "id"),
                    js::get(body, "ids"),
                    js::get(body, "code"),
                )
            })
            .await?
        }
        "/api/edit" => once(app, body, "id", |core, body| core.edit_transaction(body)).await?,
        "/api/set-date" => {
            once(app, body, "id", |core, body| {
                core.set_date(js::get(body, "id"), js::get(body, "date"))
            })
            .await?
        }
        "/api/delete" => {
            once(app, body, "ids", |core, body| {
                core.set_deleted(js::get(body, "ids"), true)
            })
            .await?
        }
        "/api/restore-deleted" => {
            once(app, body, "ids", |core, body| {
                core.set_deleted(js::get(body, "ids"), false)
            })
            .await?
        }
        // budgets, categories, settings
        "/api/budgets" => {
            once(app, body, "caps", |core, body| {
                core.set_budgets(
                    js::get(body, "caps"),
                    js::get(body, "replace") == Some(&Value::Bool(true)),
                )
            })
            .await?
        }
        "/api/categories" => {
            once(app, body, "add", |core, body| {
                Ok(json!({ "code": core.set_category(body)? }))
            })
            .await?
        }
        "/api/rules" => once(app, body, "preview", |core, body| core.set_rule(body)).await?,
        "/api/settings" => {
            once(app, body, "aiNotes", |core, body| core.save_settings(body)).await?
        }
        // AI
        "/api/auto/run" => filing::auto_file(app, true, false).await?,
        "/api/auto/forget" => {
            once(app, body, "key", |core, body| {
                core.auto_forget(js::get(body, "key"))
            })
            .await?
        }
        "/api/ai/look" => ai::look(app).await?,
        "/api/ai/apply" => {
            once(app, body, "actions", |core, body| {
                core.apply_actions(js::get(body, "actions"))
            })
            .await?
        }
        // your data
        "/api/backup" => app.once(|core| core.backup()).await?,
        "/api/restore" => app.once(move |core| core.restore(&body)).await?,
        "/api/erase" => {
            needs(&body, "confirm")?;
            if js::at(&body, "confirm").as_str() != Some("erase") {
                return Err(Fail::new(400, "Not erased: the confirmation was missing."));
            }
            app.exclusive(backup::erase(app)).await?
        }
        _ => return Ok(None),
    }))
}

// ---------- the assistant ----------

async fn chat(app: &Arc<App>, body: Value) -> Res<Value> {
    app.ready().await;
    let (data, mut asked) = app
        .tick(move |core| {
            let data = core.build_data()?;
            let asked = assistant::prepare_chat(
                data.ai_available,
                core.ai_limits()?,
                &core.ai_custom()?,
                &data,
                &body,
            )?;
            Ok((data, asked))
        })
        .await?;
    let _turn = assistant::one_at_a_time(&app.busy)?;
    let r = ai::ask(app, std::mem::take(&mut asked.ask)).await?;
    Ok(assistant::finish_chat(&asked, &data, &r))
}

async fn suggest_budgets(app: &Arc<App>, body: Value) -> Res<Value> {
    app.ready().await;
    let nothing_sent = body.is_null();
    let (data, mut asked) = app
        .tick(move |core| {
            let data = core.build_data()?;
            let asked =
                assistant::prepare_budgets(data.ai_available, &core.ai_custom()?, &data, &body)?;
            Ok((data, asked))
        })
        .await?;
    let _turn = assistant::one_at_a_time(&app.busy)?;
    if nothing_sent {
        return Err(null_read("model"));
    }
    let r = ai::ask(app, std::mem::take(&mut asked.ask)).await?;
    assistant::finish_budgets(&asked, &data, &r)
}

// ---------- the desktop app ----------

fn not_desktop() -> Fail {
    Fail::coded(404, "Only the desktop app can do that.", "NOT_DESKTOP")
}

// The window around the page did not do what was asked.
fn desktop_failed(said: String, otherwise: &str) -> Fail {
    Fail::coded(
        500,
        if said.is_empty() {
            otherwise.to_string()
        } else {
            said
        },
        "DESKTOP",
    )
}

/// Opens a web address in the person's own browser. Only a plain http or https address is passed on.
async fn desktop_open(app: &Arc<App>, body: &Value) -> Res<Value> {
    let Some(desktop) = app.desktop.clone() else {
        return Err(not_desktop());
    };
    let address = url::Url::parse(js::at(body, "url").as_str().unwrap_or(""))
        .ok()
        .filter(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str().is_some_and(|host| !host.is_empty())
                && u.username().is_empty()
                && u.password().is_none()
        });
    let Some(address) = address else {
        return Err(Fail::new(400, "That address cannot be opened."));
    };
    let opened = tokio::task::spawn_blocking(move || desktop.open_url(address.as_str())).await;
    match opened {
        Ok(Ok(())) => Ok(json!({ "opened": true })),
        Ok(Err(said)) => Err(desktop_failed(said, "That address could not be opened.")),
        Err(_) => Err(desktop_failed(
            String::new(),
            "That address could not be opened.",
        )),
    }
}

/// A name to suggest for a file: no folders, no control characters, not too long.
fn file_name(typed: &str) -> String {
    let plain: String = typed
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\'))
        .collect();
    let name = js::cut(js::trim(&plain), 120);
    if name.chars().all(|c| c == '.') {
        "brooklet.txt".to_string()
    } else {
        name.to_string()
    }
}

/// Saves text as a file through the system's own "save" window. The answer says only whether it was saved.
async fn desktop_save(app: &Arc<App>, body: &Value) -> Res<Value> {
    let Some(desktop) = app.desktop.clone() else {
        return Err(not_desktop());
    };
    let Some(text) = js::at(body, "text").as_str().map(str::to_string) else {
        return Err(Fail::new(400, "There is nothing to save."));
    };
    let name = file_name(js::at(body, "name").as_str().unwrap_or(""));
    let saved =
        tokio::task::spawn_blocking(move || desktop.save_file(&name, text.as_bytes())).await;
    match saved {
        Ok(Ok(place)) => Ok(json!({ "saved": place.is_some() })),
        Ok(Err(said)) => Err(desktop_failed(said, "The file could not be saved.")),
        Err(_) => Err(desktop_failed(
            String::new(),
            "The file could not be saved.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pages_own_files_are_served() {
        assert_eq!(
            page("/").map(|(_, kind)| kind),
            Some("text/html; charset=utf-8")
        );
        assert_eq!(
            page("/index.html").map(|(_, kind)| kind),
            Some("text/html; charset=utf-8")
        );
        assert_eq!(
            page("/app.js").map(|(_, kind)| kind),
            Some("text/javascript; charset=utf-8")
        );
        assert_eq!(
            page("/styles.css").map(|(_, kind)| kind),
            Some("text/css; charset=utf-8")
        );
        assert_eq!(
            page("/icon.svg").map(|(_, kind)| kind),
            Some("image/svg+xml")
        );
        for path in [
            "/../server.js",
            "/server.js",
            "/.env",
            "/data/settings.json",
            "/package.json",
            "/APP.JS",
            "/app.js/",
            "//app.js",
            "/..\\app.js",
            "/app.js\0",
            "",
        ] {
            assert!(page(path).is_none(), "{path}");
        }
    }

    #[test]
    fn a_suggested_file_name_cannot_point_anywhere() {
        assert_eq!(file_name("brooklet-backup.json"), "brooklet-backup.json");
        assert_eq!(file_name("../../etc/passwd"), "....etcpasswd");
        assert_eq!(file_name("a\\b\u{7}.csv"), "ab.csv");
        assert_eq!(file_name("  "), "brooklet.txt");
        assert_eq!(file_name(".."), "brooklet.txt");
        assert_eq!(file_name(&"x".repeat(200)).len(), 120);
    }

    #[test]
    fn changes_must_come_from_this_page() {
        let with = |pairs: &[(&'static str, &'static str)]| {
            let mut headers = HeaderMap::new();
            for (name, value) in pairs {
                headers.append(*name, value.parse().unwrap());
            }
            headers
        };
        assert!(from_this_page(
            &with(&[("x-requested-with", "local-app")]),
            4319
        ));
        assert!(from_this_page(
            &with(&[
                ("x-requested-with", "local-app"),
                ("origin", "http://localhost:4319")
            ]),
            4319
        ));
        assert!(from_this_page(
            &with(&[
                ("x-requested-with", "local-app"),
                ("origin", "http://127.0.0.1:4319")
            ]),
            4319
        ));
        assert!(!from_this_page(
            &with(&[
                ("x-requested-with", "local-app"),
                ("origin", "http://localhost:4320")
            ]),
            4319
        ));
        assert!(!from_this_page(
            &with(&[
                ("x-requested-with", "local-app"),
                ("origin", "https://example.com")
            ]),
            4319
        ));
        assert!(!from_this_page(
            &with(&[("origin", "http://localhost:4319")]),
            4319
        ));
        assert!(!from_this_page(
            &with(&[
                ("x-requested-with", "local-app"),
                ("x-requested-with", "local-app")
            ]),
            4319
        ));
        assert!(!from_this_page(&with(&[]), 4319));
    }
}
