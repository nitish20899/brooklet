//! What you choose in Settings: saving it, and everything the Settings page shows.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::ai::{self, KeyNeed, Saved};
use crate::app::{COUNTRIES, CURRENCIES, Core, REPO};
use crate::assistant::{self, Custom};
use crate::error::{Fail, Res};
use crate::js;
use crate::jsre::re;

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| re(r"^https?:\/\/[^\s/]+(\/\S*)?$", "i"));
static PLAID_KEY: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Za-z0-9_-]{8,128}$", ""));
const EFFORTS: [&str; 7] = ["", "none", "low", "medium", "high", "xhigh", "max"];

/// Whether new merchants are filed with AI, and how hard the model is asked to think about it.
pub struct AutoSettings {
    pub on: bool,
    pub effort: String,
}

impl AutoSettings {
    pub fn to_json(&self) -> Value {
        json!({ "on": self.on, "effort": self.effort })
    }
}

// Long text someone typed: line breaks and tabs stay, other control characters go.
fn long_text(v: Option<&Value>, max: usize) -> String {
    let Some(text) = v.and_then(Value::as_str) else {
        return String::new();
    };
    let kept: String = text
        .chars()
        .filter(|c| !matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}'))
        .collect();
    js::cut(js::trim(&kept), max).to_string()
}

fn object_of(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn text_in<'a>(v: Option<&'a Value>, key: &str) -> &'a str {
    v.and_then(|v| js::get(v, key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

impl Core {
    /// What the AI engine needs to know about the provider chosen in Settings. Each provider keeps its own
    /// address and model choices, so switching back and forth loses nothing.
    pub fn ai_settings(&self) -> Res<Saved> {
        self.ai_settings_for(None)
    }

    /// The same for a provider that need not be the chosen one.
    pub fn ai_settings_for(&self, id: Option<&str>) -> Res<Saved> {
        let st = self.settings()?;
        let a = st.get("ai").filter(|a| js::truthy(a));
        let id = id.unwrap_or_else(|| text_in(a, "provider"));
        let models = a
            .and_then(|a| js::get(a, "models"))
            .and_then(|m| js::get(m, id))
            .filter(|m| js::truthy(m));
        Ok(Saved {
            provider: id.to_string(),
            base_url: text_in(a.and_then(|a| js::get(a, "urls")), id).to_string(),
            model: text_in(models, "model").to_string(),
            small_model: text_in(models, "small").to_string(),
            cli_path: text_in(a, "cliPath").to_string(),
        })
    }

    /// What the person wrote for the AI in Settings: notes about themselves, and their own wording of the
    /// instructions for each of its three jobs (empty means the app's own wording).
    pub fn ai_custom(&self) -> Res<Custom> {
        let st = self.settings()?;
        let p = st.get("aiPrompts").filter(|p| js::is_object(Some(p)));
        let prompt = |key: &str| long_text(p.and_then(|p| js::get(p, key)), 8000);
        Ok(Custom {
            notes: long_text(st.get("aiNotes"), 2000),
            chat: prompt("chat"),
            filing: prompt("filing"),
            budgets: prompt("budgets"),
        })
    }

    pub fn auto_settings(&self) -> Res<AutoSettings> {
        let s = self.settings()?;
        Ok(AutoSettings {
            on: s.get("autoCat") != Some(&Value::Bool(false)),
            effort: s
                .get("autoEffort")
                .and_then(Value::as_str)
                .unwrap_or("low")
                .to_string(),
        })
    }

    pub fn save_settings(&mut self, body: &Value) -> Res<Value> {
        let mut st = self.settings()?;
        if js::at(body, "aiNotes").is_string() {
            st.insert(
                "aiNotes".into(),
                json!(long_text(js::get(body, "aiNotes"), 2000)),
            );
        }
        if let Some(given) = js::get(body, "aiPrompts").filter(|p| js::is_object(Some(p))) {
            let mut p = object_of(st.get("aiPrompts"));
            for k in ["chat", "filing", "budgets"] {
                if !js::at(given, k).is_string() {
                    continue;
                }
                let text = long_text(js::get(given, k), 8000);
                // The app's own wording, saved back unchanged, is the same as no wording of your own.
                if !text.is_empty() && text != assistant::default_prompt(k) {
                    p.insert(k.into(), json!(text));
                } else {
                    p.shift_remove(k);
                }
            }
            st.insert("aiPrompts".into(), Value::Object(p));
        }
        for flag in ["logos", "autoCat"] {
            if let Some(on) = js::at(body, flag).as_bool() {
                st.insert(flag.into(), json!(on));
            }
        }
        if let Some(effort) = js::at(body, "autoEffort").as_str() {
            if !EFFORTS.contains(&effort) {
                return Err(Fail::new(400, "That thinking effort is not valid."));
            }
            st.insert("autoEffort".into(), json!(effort));
        }
        if let Some(currency) = js::at(body, "currency").as_str() {
            if !CURRENCIES.contains(&currency) {
                return Err(Fail::new(400, "That currency is not on the list."));
            }
            st.insert("currency".into(), json!(currency));
        }
        // Set by the setup guide: the welcome has been seen, and AI and budgets have been asked about.
        for flag in ["welcomed", "aiAsked", "budgetsAsked"] {
            if let Some(yes) = js::at(body, flag).as_bool() {
                st.insert(flag.into(), json!(yes));
            }
        }

        if let Some(a) = js::get(body, "ai").filter(|a| js::is_object(Some(a))) {
            let mut ai = object_of(st.get("ai"));
            let mut urls = object_of(ai.get("urls"));
            let mut models = object_of(ai.get("models"));
            // Both are there from the start, so a new entry in the file keeps the order it always had.
            ai.insert("urls".into(), Value::Object(urls.clone()));
            ai.insert("models".into(), Value::Object(models.clone()));
            let id = match js::at(a, "provider").as_str() {
                Some(id) => id.to_string(),
                None => match ai.get("provider").filter(|p| js::truthy(p)) {
                    Some(saved) => js::string(Some(saved)),
                    None => self.ai_describe()?.id,
                },
            };
            let Some(p) = ai::by_id(&id) else {
                return Err(Fail::new(400, "That AI provider is not on the list."));
            };
            ai.insert("provider".into(), json!(id));
            if let Some(typed) = js::at(a, "baseUrl").as_str().filter(|_| p.url) {
                let u = js::trim(typed);
                if !u.is_empty() && !ADDRESS.is_match(u) {
                    return Err(Fail::new(
                        400,
                        "The address should start with http:// or https://.",
                    ));
                }
                if u.is_empty() {
                    urls.shift_remove(&id);
                } else {
                    urls.insert(id.clone(), json!(u.trim_end_matches('/')));
                }
            }
            let model = |v: &str| -> Res<Value> {
                let t = js::trim(v);
                if !t.is_empty() && !ai::MODEL.is_match(t) {
                    return Err(Fail::new(400, "That model name is not valid."));
                }
                Ok(json!(t))
            };
            let mut mine = object_of(models.get(&id));
            if let Some(v) = js::at(a, "model").as_str() {
                mine.insert("model".into(), model(v)?);
            }
            if let Some(v) = js::at(a, "smallModel").as_str() {
                mine.insert("small".into(), model(v)?);
            }
            models.insert(id.clone(), Value::Object(mine));
            ai.insert("urls".into(), Value::Object(urls));
            ai.insert("models".into(), Value::Object(models));
            if let Some(path) = js::at(a, "cliPath").as_str() {
                ai.insert("cliPath".into(), json!(js::cut(js::trim(path), 500)));
            }
            // A key is only ever written: an empty one removes it, and nothing here reads it back to the page.
            if let Some(key) = js::at(a, "key").as_str().filter(|_| p.key != KeyNeed::No) {
                self.store
                    .set_secret(&format!("ai_key_{id}"), js::cut(key, 400))?;
            }
            st.insert("ai".into(), Value::Object(ai));
            self.ai_forget();
        }

        if let Some(b) = js::get(body, "plaid").filter(|b| js::is_object(Some(b))) {
            let mut pl = object_of(st.get("plaid"));
            if let Some(env) = js::at(b, "env").as_str() {
                if env != "production" && env != "sandbox" {
                    return Err(Fail::new(
                        400,
                        "Plaid has two environments: production and sandbox.",
                    ));
                }
                pl.insert("env".into(), json!(env));
            }
            if let Some(countries) = js::at(b, "countries").as_array() {
                let mut list: Vec<String> = Vec::new();
                for c in countries.iter().map(|c| js::string(Some(c)).to_uppercase()) {
                    if COUNTRIES.contains(&c.as_str()) && !list.contains(&c) {
                        list.push(c);
                    }
                }
                if list.is_empty() {
                    return Err(Fail::new(400, "Pick at least one country."));
                }
                pl.insert("countries".into(), json!(list));
            }
            if js::get(b, "forget") == Some(&Value::Bool(true)) {
                self.store.set_secret("plaid_client_id", "")?;
                self.store.set_secret("plaid_secret", "")?;
            } else if js::at(b, "clientId").is_string() || js::at(b, "secret").is_string() {
                let id = js::string_or_empty(js::get(b, "clientId"));
                let secret = js::string_or_empty(js::get(b, "secret"));
                let (id, secret) = (js::trim(&id), js::trim(&secret));
                if !PLAID_KEY.is_match(id) || !PLAID_KEY.is_match(secret) {
                    return Err(Fail::new(
                        400,
                        "Paste both the client ID and the secret from your Plaid dashboard. Each is one run of letters and numbers, with no spaces.",
                    ));
                }
                self.store.set_secret("plaid_client_id", id)?;
                self.store.set_secret("plaid_secret", secret)?;
            }
            st.insert("plaid".into(), Value::Object(pl));
        }
        self.store.write_map("settings.json", st)?;
        self.settings_view()
    }

    /// Everything the Settings page shows. Keys are reported only as "saved" or not.
    pub fn settings_view(&self) -> Res<Value> {
        let st = self.settings()?;
        let a = st.get("ai").filter(|a| js::truthy(a));
        let plaid = self.plaid_config()?;
        let now = self.ai_describe()?;
        let mut has_key = Map::new();
        for p in ai::PROVIDERS.iter().filter(|p| p.key != KeyNeed::No) {
            has_key.insert(
                p.id.to_string(),
                json!(self.store.has_secret(&format!("ai_key_{}", p.id))?),
            );
        }
        let logos = js::truthy_opt(st.get("logos"));
        let auto = self.auto_settings()?.to_json();
        let custom = self.ai_custom()?;
        // The command-line tool is offered only where this computer has one, or it was already chosen.
        let show_cli = now.id == "cli" || self.ai_has_cli()?;
        let providers: Vec<Value> = ai::catalog()
            .into_iter()
            .filter(|p| show_cli || p["id"] != "cli")
            .collect();
        let saved = |key: &str, empty: Value| {
            a.and_then(|a| js::get(a, key))
                .filter(|v| js::truthy(v))
                .cloned()
                .unwrap_or(empty)
        };
        Ok(json!({
            "app": { "name": crate::NAME, "version": crate::VERSION, "dataDir": self.data_dir.to_string_lossy(), "encrypted": self.store.encrypted(), "desktop": self.desktop, "repo": REPO },
            "general": { "currency": self.currency()?, "currencies": CURRENCIES, "logos": logos },
            "ai": {
                "provider": now.id, "chosen": a.is_some_and(|a| js::at(a, "provider").is_string()), "providers": providers,
                "urls": saved("urls", js::object()), "models": saved("models", js::object()), "cliPath": saved("cliPath", json!("")), "hasKey": has_key,
                "auto": auto, "notes": custom.notes, "prompts": custom.prompts_json(), "defaults": assistant::defaults_json()
            },
            "plaid": { "configured": plaid.configured, "source": plaid.source, "env": plaid.env, "countries": plaid.countries, "allCountries": COUNTRIES },
            "logos": logos, "auto": auto
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_keeps_its_lines_and_loses_stray_control_characters() {
        assert_eq!(
            long_text(
                Some(&json!(
                    "  I am paid twice a month.\nThe corner\tshop\u{1} is groceries.  "
                )),
                2000
            ),
            "I am paid twice a month.\nThe corner\tshop is groceries."
        );
        assert_eq!(long_text(Some(&json!("abcdef")), 3), "abc");
        assert_eq!(long_text(Some(&json!(5)), 10), "");
        assert_eq!(long_text(None, 10), "");
    }
}
