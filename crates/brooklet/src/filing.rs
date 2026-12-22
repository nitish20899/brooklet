//! Filing new merchants with AI. When this is on, a merchant the app has not seen before is sent to
//! the model once, with its description and amount, and filed under the category it picks. The result is
//! kept in data/auto.json, apart from your own choices, which always win. Merchants already here when
//! this was first switched on are left exactly as they are.

use std::sync::Arc;

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use crate::ai::{self, count};
use crate::app::{App, Core, warn};
use crate::assistant::{self, Pending};
use crate::categories::UNCATEGORIZED;
use crate::data::{is_deleted, merchant_of, newest_first, own_class};
use crate::error::{Fail, Res};
use crate::myrules::{self, Matcher};
use crate::{js, rules, sample};

/// Which merchants to look at: only new ones, also those with no category that nobody has asked the
/// model about yet, or every merchant with no category.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    New,
    Unfiled,
    All,
}

// Is this key marked in one of the lists auto.json keeps (seen, filed, tried, undone)?
fn marked(st: &Map<String, Value>, list: &str, key: &str) -> bool {
    st.get(list)
        .filter(|l| js::truthy(l))
        .and_then(|l| js::get(l, key))
        .is_some_and(js::truthy)
}

// One of those lists, made if it is not there yet.
fn list_in<'a>(st: &'a mut Map<String, Value>, list: &str) -> &'a mut Map<String, Value> {
    if !st.get(list).is_some_and(Value::is_object) {
        st.insert(list.to_string(), js::object());
    }
    st.get_mut(list)
        .and_then(Value::as_object_mut)
        .expect("made above")
}

impl Core {
    /// The merchants waiting to be filed. The first call only notes which merchants are already here, so a
    /// bank's own categories are never second-guessed in bulk. Merchants that have no category at all can be
    /// included too, however long they have been here: with `Unfiled` (after a file is imported) those
    /// nobody has asked the model about yet, and with `All` ("Check now") every one of them. A filing
    /// you undid is never asked about again.
    pub fn auto_pending(&mut self, mode: Mode) -> Res<Vec<Pending>> {
        let loose = mode != Mode::New;
        let all: Vec<Value> = self
            .store
            .map("transactions.json")?
            .into_iter()
            .map(|(_, t)| t)
            .filter(|t| js::at(t, "item").as_str() != Some(sample::ITEM))
            .collect();
        let mut st = match self.store.read("auto.json")? {
            Some(Value::Object(st)) if js::truthy_opt(st.get("seen")) => st,
            _ => {
                if all.is_empty() {
                    return Ok(Vec::new());
                }
                let mut seen = Map::new();
                for t in &all {
                    let k = merchant_of(t);
                    if !k.is_empty() {
                        seen.insert(k, json!(1));
                    }
                }
                let mut st = Map::new();
                st.insert("since".into(), json!(js::now_iso()));
                st.insert("seen".into(), Value::Object(seen));
                st.insert("filed".into(), js::object());
                st.insert("last".into(), Value::Null);
                self.store.write_map("auto.json", st.clone())?;
                if !loose {
                    return Ok(Vec::new());
                }
                st
            }
        };
        let edits = self.store.map("edits.json")?;
        let overlay = self.overlay()?;
        let choices = self.store.map("choices.json")?;
        let mine = self.rules()?;
        let rule_for = Matcher::new(&mine);
        let cats = self.cats()?;
        let chosen = |k: &str| js::truthy_opt(choices.get(k));
        let unfiled = |t: &Value| {
            !js::truthy_opt(js::get(t, "detailed"))
                && rules::guess(
                    &myrules::described(t),
                    js::get(t, "legacy"),
                    js::number(js::get(t, "amount")),
                )
                .is_none()
        };
        let mut groups: IndexMap<String, Vec<&Value>> = IndexMap::new();
        for t in &all {
            if is_deleted(&edits, t) {
                continue;
            }
            let k = merchant_of(t);
            if k.is_empty() || marked(&st, "filed", &k) {
                continue;
            }
            if marked(&st, "seen", &k)
                && !(loose
                    && !chosen(&k)
                    && unfiled(t)
                    && !marked(&st, "undone", &k)
                    && (mode == Mode::All || !marked(&st, "tried", &k)))
            {
                continue;
            }
            groups.entry(k).or_default().push(t);
        }
        let mut list = Vec::new();
        let mut touched = false;
        for (k, mut rows) in groups {
            newest_first(&mut rows, |t| js::get(t, "date"));
            let t = rows[0];
            // Your own category for this merchant, or a rule of yours, already covers it.
            if chosen(&k) || rule_for.find(&overlay.shown(t)).is_some() {
                list_in(&mut st, "seen").insert(k, json!(1));
                touched = true;
                continue;
            }
            // What the app would file it under by itself (the bank's category, or the keyword rules) goes
            // along as a first guess: the model keeps it when it fits and corrects it when it does not.
            let first = own_class(&cats, t, js::number(js::get(&overlay.shown(t), "amount")));
            let hint = match js::get(t, "detailed").filter(|d| js::truthy(d)) {
                Some(detailed) => js::string(Some(detailed)),
                None => js::at(t, "legacy")
                    .as_array()
                    .map(|l| {
                        l.iter()
                            .map(|x| js::string_or_blank(Some(x)))
                            .collect::<Vec<_>>()
                            .join(" > ")
                    })
                    .unwrap_or_default(),
            };
            list.push(Pending {
                key: k,
                name: js::string_or_blank(js::get(t, "name")),
                amount: js::number(js::get(t, "amount")),
                count: rows.len(),
                guess: if first.cat == UNCATEGORIZED {
                    String::new()
                } else {
                    first.cat
                },
                hint,
            });
        }
        if touched {
            self.store.write_map("auto.json", st)?;
        }
        Ok(list)
    }

    /// Sets an AI filing aside, so the merchant goes back to the bank's own category.
    pub fn auto_forget(&mut self, key: Option<&Value>) -> Res<Value> {
        let key = js::string(key);
        let mut st = match self.store.read("auto.json")? {
            Some(Value::Object(st)) if marked(&st, "filed", &key) => st,
            _ => return Err(Fail::new(404, "That filing was not found.")),
        };
        list_in(&mut st, "filed").shift_remove(&key);
        if !js::truthy_opt(st.get("undone")) {
            st.insert("undone".into(), js::object());
        }
        list_in(&mut st, "undone").insert(key, json!(1));
        self.store.write_map("auto.json", st)?;
        Ok(json!({ "ok": true }))
    }
}

// Says the run is over when it ends, however it ends.
struct Running(Arc<App>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.tick_now(|core| core.auto_running = false);
    }
}

enum Go {
    Done(Value),
    Start(String, Running),
}

// The part that needs no waiting: whether there is anything to do, and the note that a run has begun.
async fn begin(app: &Arc<App>, manual: bool) -> Res<Go> {
    let effort = app
        .tick(move |core| {
            if core.auto_running {
                return Ok(Err(json!({ "running": true })));
            }
            let cfg = core.auto_settings()?;
            if (!cfg.on && !manual)
                || !core.ai_available()?
                || core.store.list("items.json")?.is_empty()
            {
                return Ok(Err(json!({ "asked": 0, "filed": 0, "off": !cfg.on })));
            }
            core.auto_running = true;
            Ok(Ok(cfg.effort))
        })
        .await?;
    Ok(match effort {
        Ok(effort) => Go::Start(effort, Running(app.clone())),
        Err(done) => Go::Done(done),
    })
}

/// Files the merchants that are waiting. `manual` is the "Check now" button, which looks at every
/// merchant without a category and reports what went wrong; `loose` follows an imported file.
pub async fn auto_file(app: &Arc<App>, manual: bool, loose: bool) -> Res<Value> {
    match begin(app, manual).await? {
        Go::Done(done) => Ok(done),
        Go::Start(effort, running) => carry_on(app, manual, loose, effort, running).await,
    }
}

/// The same after a sync or an import: it starts now and carries on after the answer is sent.
pub async fn auto_file_later(app: &Arc<App>, loose: bool) {
    let problem = |e: Fail| warn(&format!("Filing new merchants: {}", e.message));
    match begin(app, false).await {
        Ok(Go::Done(_)) => {}
        Ok(Go::Start(effort, running)) => {
            let app = app.clone();
            tokio::spawn(async move {
                if let Err(e) = carry_on(&app, false, loose, effort, running).await {
                    problem(e);
                }
            });
        }
        Err(e) => problem(e),
    }
}

async fn carry_on(
    app: &Arc<App>,
    manual: bool,
    loose: bool,
    effort: String,
    _running: Running,
) -> Res<Value> {
    let (mut asked, mut left) = (0, 0);
    let mode = if manual {
        Mode::All
    } else if loose {
        Mode::Unfiled
    } else {
        Mode::New
    };
    match run(
        app,
        mode,
        if effort.is_empty() { "low" } else { &effort },
        &mut asked,
        &mut left,
    )
    .await
    {
        Ok(done) => Ok(done),
        Err(e) => {
            // Nothing is marked as seen, so the same merchants are tried again on the next sync.
            let (message, code) = (e.message.clone(), e.code.clone());
            app.once(move |core| {
                if let Some(Value::Object(mut st)) = core.store.read("auto.json")? {
                    st.insert("last".into(), json!({ "at": js::now_iso(), "asked": asked, "filed": 0, "left": left + asked, "error": if message.is_empty() { "The run failed." } else { &message }, "code": code }));
                    core.store.write_map("auto.json", st)?;
                }
                Ok(())
            })
            .await?;
            if manual {
                return Err(e);
            }
            Ok(json!({ "asked": asked, "filed": 0, "error": e.message }))
        }
    }
}

async fn run(
    app: &Arc<App>,
    mode: Mode,
    effort: &str,
    asked: &mut usize,
    left: &mut usize,
) -> Res<Value> {
    let mut batch = app.once(move |core| core.auto_pending(mode)).await?;
    if batch.is_empty() {
        return Ok(json!({ "asked": 0, "filed": 0 }));
    }
    *left = batch.len().saturating_sub(40);
    batch.truncate(40);
    *asked = batch.len();
    ai::status(app, false).await?; // so the provider's model list, and its small model, are known
    let (data, custom) = app
        .tick(|core| Ok((core.build_data()?, core.ai_custom()?)))
        .await?;
    let r = assistant::categorise(app, &batch, &data, &custom, effort).await?;
    let (asked, left) = (*asked, *left);
    app.once(move |core| {
        let mut st = match core.store.read("auto.json")? {
            Some(Value::Object(st)) => st,
            _ => Map::new(),
        };
        let at = js::now_iso();
        let mut done = 0;
        list_in(&mut st, "seen");
        list_in(&mut st, "filed");
        list_in(&mut st, "tried");
        for (key, name, code) in r.filed {
            list_in(&mut st, "seen").insert(key.clone(), json!(1));
            let tried = list_in(&mut st, "tried");
            let times = count(tried.get(&key)) + 1.0;
            tried.insert(key.clone(), js::num(times));
            if let Some(code) = code {
                list_in(&mut st, "filed").insert(key, json!({ "code": code, "name": name, "at": at }));
                done += 1;
            }
        }
        st.insert("last".into(), json!({ "at": at, "asked": asked, "filed": done, "left": left, "model": r.model, "effort": r.effort, "error": null }));
        core.store.write_map("auto.json", st)?;
        Ok(json!({ "asked": asked, "filed": done, "left": left }))
    })
    .await
}
