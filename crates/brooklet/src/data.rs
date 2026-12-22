//! What the page reads: every transaction as it is shown (with its category worked out), the accounts,
//! the budgets and the month-by-month totals, all in one answer.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use crate::app::{CURRENCIES, Core, today};
use crate::budgets::{self, Spending};
use crate::categories::{self, Categories, Class};
use crate::error::Res;
use crate::myrules::{self, Matcher};
use crate::{icons, js, rules};

/// One transaction as the app shows it. The fields are what the rest of the server works with; `json`
/// is what the page gets.
pub struct Tx {
    pub id: String,
    pub date: String,
    pub name: String,
    pub amount: f64,
    pub account: String,
    pub kind: String,
    pub group: String,
    pub cat: String,
    pub label: String,
    pub emoji: String,
    /// Who filed it: "you", "rule", "ai" or "auto".
    pub by: &'static str,
    pub json: Value,
}

/// A rule of the person's own, with the category it files under and how many transactions it catches.
pub struct RuleView {
    pub id: String,
    pub text: String,
    pub when: String,
    pub code: String,
    pub label: String,
    pub emoji: String,
    pub count: usize,
}

pub struct Data {
    pub live: bool,
    pub today: String,
    pub currency: String,
    pub categories: Arc<Categories>,
    /// The monthly caps that are set, by category code.
    pub budgets: IndexMap<String, f64>,
    pub rules: Vec<RuleView>,
    pub spending: Spending,
    pub transactions: Vec<Tx>,
    /// Whether an AI provider is set up.
    pub ai_available: bool,
    // The parts only the page reads.
    app: Value,
    sample: bool,
    plaid: Value,
    items: Vec<Value>,
    settings: Value,
    deleted: usize,
    ai: Value,
    auto: Value,
}

impl Data {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("app".into(), self.app.clone());
        out.insert(
            "mode".into(),
            json!(if self.live { "live" } else { "empty" }),
        );
        out.insert("sample".into(), json!(self.sample));
        out.insert("today".into(), json!(self.today));
        out.insert("currency".into(), json!(self.currency));
        out.insert("currencies".into(), json!(CURRENCIES));
        out.insert("plaid".into(), self.plaid.clone());
        out.insert("items".into(), Value::Array(self.items.clone()));
        out.insert("groups".into(), categories::groups_json());
        out.insert(
            "categories".into(),
            Value::Array(
                self.categories
                    .catalog()
                    .iter()
                    .map(|c| c.to_json())
                    .collect(),
            ),
        );
        out.insert("settings".into(), self.settings.clone());
        out.insert("deleted".into(), json!(self.deleted));
        out.insert(
            "budgets".into(),
            Value::Object(
                self.budgets
                    .iter()
                    .map(|(k, v)| (k.clone(), js::num(*v)))
                    .collect(),
            ),
        );
        out.insert(
            "rules".into(),
            Value::Array(self.rules.iter().map(|r| json!({ "id": r.id, "text": r.text, "when": r.when, "code": r.code, "label": r.label, "emoji": r.emoji, "count": r.count })).collect()),
        );
        out.insert("spending".into(), self.spending.to_json());
        out.insert("ai".into(), self.ai.clone());
        out.insert("auto".into(), self.auto.clone());
        out.insert(
            "transactions".into(),
            Value::Array(self.transactions.iter().map(|t| t.json.clone()).collect()),
        );
        Value::Object(out)
    }
}

/// `a < b` as JavaScript compares two values that are both text or both numbers.
fn less(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::String(a)), Some(Value::String(b))) => js::cmp_text(a, b).is_lt(),
        _ => js::number(a) < js::number(b),
    }
}

/// Sorts the way `list.sort((a, b) => (a.key < b.key ? 1 : -1))` does: the largest first, and among
/// equals the later one first.
pub fn newest_first<T>(list: &mut [T], key: impl Fn(&T) -> Option<&Value>) {
    list.reverse();
    list.sort_by(|a, b| {
        if less(key(a), key(b)) {
            std::cmp::Ordering::Greater
        } else if less(key(b), key(a)) {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    });
}

fn text_of(v: Option<&Value>) -> Option<String> {
    v.filter(|v| js::truthy(v)).map(|v| js::string(Some(v)))
}

/// What the app would file a transaction under by itself: the bank's category, or the description rules.
/// Both go by what the bank sent, so a name of your own never moves it. `amount` says which way it went.
pub fn own_class(cats: &Categories, t: &Value, amount: f64) -> Class {
    match text_of(js::get(t, "detailed")) {
        Some(detailed) => cats.classify(
            Some(&detailed),
            text_of(js::get(t, "primary")).as_deref(),
            amount,
        ),
        None => cats.resolve(
            rules::guess(&myrules::described(t), js::get(t, "legacy"), amount),
            amount,
        ),
    }
}

/// The key a transaction's merchant is remembered under.
pub fn merchant_of(t: &Value) -> String {
    rules::merchant_key(&js::string_or_empty(js::get(t, "name")))
}

/// Is this transaction marked as deleted here?
pub fn is_deleted(edits: &Map<String, Value>, t: &Value) -> bool {
    edits
        .get(&js::string(js::get(t, "id")))
        .is_some_and(|e| js::truthy(e) && js::truthy_opt(js::get(e, "deleted")))
}

impl Core {
    pub fn build_data(&mut self) -> Res<Data> {
        let items = self.store.list("items.json")?;
        let live = !items.is_empty();
        let choices = self.store.map("choices.json")?;
        let st = self.settings()?;
        let logos_on = js::truthy_opt(st.get("logos"));
        let own_logos = if logos_on {
            Some(self.store.read_or("logos.json", js::object())?)
        } else {
            None
        }; // a person's own merchant logos, if they keep any
        let edits = self.store.map("edits.json")?;
        let overlay = self.overlay()?;
        let auto_state = self.store.read("auto.json")?.filter(js::truthy);
        let no_filings = Map::new();
        let filed = auto_state
            .as_ref()
            .and_then(|a| js::get(a, "filed"))
            .and_then(Value::as_object)
            .unwrap_or(&no_filings);
        let cats = self.cats()?;
        let catalog = cats.catalog();
        let budget_file = self.store.read_or("budgets.json", json!({ "caps": {} }))?;
        let caps = budgets::clean(js::get(&budget_file, "caps"), catalog);
        let mut names: HashMap<String, String> = HashMap::new();
        for i in &items {
            for a in js::at(i, "accounts")
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
            {
                let mask = text_of(js::get(a, "mask"))
                    .map(|m| format!(" (…{m})"))
                    .unwrap_or_default();
                names.insert(
                    js::string(js::get(a, "id")),
                    format!("{}{mask}", js::string(js::get(a, "name"))),
                );
            }
        }
        let mut deleted = 0;
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut rule_hits: HashMap<String, usize> = HashMap::new();
        let mut ruled: HashSet<String> = HashSet::new(); // merchants a rule of yours files
        let mine = self.rules()?;
        let rule_for = Matcher::new(&mine);
        let all = self.store.map("transactions.json")?;
        let mut list: Vec<Tx> = Vec::with_capacity(all.len());
        for t in all.values() {
            if is_deleted(&edits, t) {
                deleted += 1;
                continue;
            }
            let now = overlay.shown(t); // with your own name, amount and date in place of the bank's
            let now = now.as_ref();
            let amount = js::number(js::get(now, "amount"));
            if !js::truthy_opt(js::get(now, "date")) || !amount.is_finite() {
                continue;
            }
            // Your own choice for this transaction or its merchant wins; then a rule of yours; then what the AI
            // filed it under; then the bank's category; then the built-in description rules.
            let id = js::string(js::get(t, "id"));
            let key = merchant_of(t);
            let chosen =
                text_of(choices.get(&format!("id:{id}"))).or_else(|| text_of(choices.get(&key)));
            let rule = if chosen.is_some() {
                None
            } else {
                rule_for.find(now)
            };
            if let Some(rule) = rule {
                *rule_hits.entry(rule.id.clone()).or_insert(0) += 1;
                ruled.insert(key.clone());
            }
            let auto = if chosen.is_none() && rule.is_none() {
                filed
                    .get(&key)
                    .filter(|f| js::truthy(f))
                    .and_then(|f| js::at(f, "code").as_str())
                    .filter(|code| Core::known_category(catalog, code))
            } else {
                None
            };
            let c = if let Some(code) = &chosen {
                cats.resolve(Some(code), amount)
            } else if let Some(rule) = rule {
                cats.resolve(Some(&rule.category), amount)
            } else if let Some(code) = auto {
                cats.resolve(Some(code), amount)
            } else {
                own_class(&cats, t, amount)
            };
            let logo = match js::get(t, "logo").filter(|l| js::truthy(l)) {
                Some(logo) => logo.clone(),
                None if logos_on => icons::icon_for(
                    &format!(
                        "{} {}",
                        js::string_or_empty(js::get(now, "text")),
                        js::string(js::get(now, "name"))
                    ),
                    own_logos.as_ref(),
                )
                .map_or(Value::Null, Value::String),
                None => Value::Null,
            };
            // What the bank sent, for each part you changed.
            let mut bank = Map::new();
            for field in ["name", "amount", "date"] {
                if js::get(now, field) != js::get(t, field) {
                    js::put(&mut bank, field, js::get(t, field).cloned());
                }
            }
            let item = js::get(t, "item");
            *counts.entry(js::string(item)).or_insert(0) += 1;
            let account = names
                .get(&js::string(js::get(t, "account")))
                .filter(|n| !n.is_empty())
                .cloned()
                .unwrap_or_else(|| "Account".to_string());
            let by = if chosen.is_some() {
                "you"
            } else if rule.is_some() {
                "rule"
            } else if auto.is_some() {
                "ai"
            } else {
                "auto"
            };
            let mut row = Map::new();
            js::put(&mut row, "id", js::get(t, "id").cloned());
            js::put(&mut row, "item", item.cloned());
            js::put(&mut row, "accountId", js::get(t, "account").cloned());
            js::put(&mut row, "date", js::get(now, "date").cloned());
            row.insert(
                "bankDate".into(),
                bank.get("date").cloned().unwrap_or(Value::Null),
            );
            js::put(&mut row, "name", js::get(now, "name").cloned());
            row.insert("logo".into(), logo);
            js::put(&mut row, "amount", js::get(now, "amount").cloned());
            row.insert("account".into(), json!(account));
            row.insert(
                "pending".into(),
                json!(js::truthy_opt(js::get(t, "pending"))),
            );
            row.insert("kind".into(), json!(c.kind));
            row.insert("group".into(), json!(c.group));
            row.insert("cat".into(), json!(c.cat));
            row.insert("label".into(), json!(c.label));
            row.insert("emoji".into(), json!(c.emoji));
            row.insert("chosen".into(), json!(chosen.is_some()));
            row.insert("by".into(), json!(by));
            if item.and_then(Value::as_str) == Some("manual") {
                row.insert("manual".into(), json!(true));
            }
            row.insert("merchant".into(), json!(key));
            if !bank.is_empty() {
                row.insert("bank".into(), Value::Object(bank));
            }
            js::put(&mut row, "foreign", overlay.foreign(t).cloned());
            list.push(Tx {
                id,
                date: js::string(js::get(now, "date")),
                name: js::string_or_blank(js::get(now, "name")),
                amount,
                account,
                kind: c.kind,
                group: c.group,
                cat: c.cat,
                label: c.label,
                emoji: c.emoji,
                by,
                json: Value::Object(row),
            });
        }

        let mut recent: Vec<Value> = filed
            .iter()
            .filter_map(|(k, f)| {
                let c = catalog
                    .iter()
                    .find(|c| Some(c.code.as_str()) == js::at(f, "code").as_str())?;
                let mut entry = Map::new();
                entry.insert("key".into(), json!(k));
                js::put(&mut entry, "name", js::get(f, "name").cloned());
                js::put(&mut entry, "at", js::get(f, "at").cloned());
                entry.insert("code".into(), json!(c.code));
                entry.insert("label".into(), json!(c.label));
                entry.insert("emoji".into(), json!(c.emoji));
                entry.insert(
                    "overruled".into(),
                    json!(js::truthy_opt(choices.get(k)) || ruled.contains(k)),
                );
                Some(Value::Object(entry))
            })
            .collect();
        newest_first(&mut recent, |entry| js::get(entry, "at"));

        let plaid = self.plaid_config()?;
        let provider = self.ai_describe()?;
        let available = self.ai_available()?;
        let today = today();
        let rows: Vec<budgets::Row<'_>> = list
            .iter()
            .map(|t| budgets::Row {
                date: &t.date,
                amount: t.amount,
                kind: &t.kind,
                cat: &t.cat,
                label: &t.label,
                emoji: &t.emoji,
                group: &t.group,
            })
            .collect();
        let spending = budgets::spending(&rows, &today);
        drop(rows);

        let shown_items = items
            .iter()
            .map(|i| {
                let accounts = js::at(i, "accounts")
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let or_empty = |v: Option<&Value>| {
                    v.filter(|v| js::truthy(v))
                        .cloned()
                        .unwrap_or_else(|| json!(""))
                };
                let mut entry = Map::new();
                js::put(&mut entry, "id", js::get(i, "item_id").cloned());
                js::put(
                    &mut entry,
                    "institution",
                    js::either(&[js::get(i, "label"), js::get(i, "institution")]).cloned(),
                );
                js::put(&mut entry, "bank", js::get(i, "institution").cloned());
                entry.insert(
                    "source".into(),
                    js::get(i, "source")
                        .filter(|s| js::truthy(s))
                        .cloned()
                        .unwrap_or_else(|| json!("plaid")),
                );
                entry.insert("accounts".into(), json!(accounts.len()));
                entry.insert(
                    "accountList".into(),
                    Value::Array(
                        accounts
                            .iter()
                            .map(|x| {
                                let mut a = Map::new();
                                js::put(&mut a, "id", js::get(x, "id").cloned());
                                js::put(&mut a, "name", js::get(x, "name").cloned());
                                a.insert("mask".into(), or_empty(js::get(x, "mask")));
                                a.insert("type".into(), or_empty(js::get(x, "type")));
                                Value::Object(a)
                            })
                            .collect(),
                    ),
                );
                entry.insert(
                    "transactions".into(),
                    json!(
                        counts
                            .get(&js::string(js::get(i, "item_id")))
                            .copied()
                            .unwrap_or(0)
                    ),
                );
                entry.insert(
                    "addedAt".into(),
                    js::get(i, "added_at")
                        .filter(|v| js::truthy(v))
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                js::put(&mut entry, "lastSync", js::get(i, "last_sync").cloned());
                entry.insert(
                    "error".into(),
                    js::get(i, "error")
                        .filter(|v| js::truthy(v))
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                Value::Object(entry)
            })
            .collect();

        let mut auto = self.auto_settings()?.to_json();
        if let Some(fields) = auto.as_object_mut() {
            fields.insert("available".into(), json!(available));
            fields.insert("running".into(), json!(self.auto_running));
            fields.insert("count".into(), json!(recent.len()));
            fields.insert(
                "recent".into(),
                Value::Array(recent.into_iter().take(12).collect()),
            );
            fields.insert(
                "last".into(),
                auto_state
                    .as_ref()
                    .and_then(|a| js::get(a, "last"))
                    .filter(|l| js::truthy(l))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
        }
        Ok(Data {
            live,
            currency: self.currency()?.to_string(),
            budgets: caps
                .into_iter()
                .filter_map(|(k, v)| v.filter(|v| *v > 0.0).map(|v| (k, v)))
                .collect(),
            rules: mine
                .iter()
                .filter_map(|r| {
                    let c = catalog.iter().find(|c| c.code == r.category)?;
                    Some(RuleView {
                        id: r.id.clone(),
                        text: r.text.clone(),
                        when: r.when.clone(),
                        code: r.category.clone(),
                        label: c.label.clone(),
                        emoji: c.emoji.clone(),
                        count: rule_hits.get(&r.id).copied().unwrap_or(0),
                    })
                })
                .collect(),
            spending,
            transactions: list,
            ai_available: available,
            app: json!({ "name": crate::NAME, "version": crate::VERSION, "desktop": self.desktop }),
            sample: items
                .iter()
                .any(|i| js::at(i, "source").as_str() == Some("sample")),
            plaid: json!({ "configured": plaid.configured, "env": plaid.env, "toolLinks": self.tool_links }),
            items: shown_items,
            settings: json!({ "logos": logos_on, "welcomed": js::truthy_opt(st.get("welcomed")), "aiAsked": js::truthy_opt(st.get("aiAsked")), "budgetsAsked": js::truthy_opt(st.get("budgetsAsked")) }),
            deleted,
            ai: json!({ "provider": provider.id, "label": provider.label, "local": provider.local, "available": available }),
            auto,
            today,
            categories: cats.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_comes_first_and_ties_go_to_the_later_one() {
        let mut list = vec![
            json!({ "at": "b", "n": 1 }),
            json!({ "at": "c", "n": 2 }),
            json!({ "at": "b", "n": 3 }),
            json!({ "at": "a", "n": 4 }),
            json!({ "at": "c", "n": 5 }),
        ];
        newest_first(&mut list, |entry| js::get(entry, "at"));
        assert_eq!(
            list.iter()
                .map(|e| e["n"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [5, 2, 3, 1, 4]
        );
    }
}
