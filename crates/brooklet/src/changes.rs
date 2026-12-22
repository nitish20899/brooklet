//! The changes a person makes to what the bank sent: a category for a merchant or for single
//! transactions, a date, a deletion, monthly budgets, categories and rules of their own. All of it
//! stays on this computer, kept apart from the bank's data, so a sync never undoes it and nothing is
//! changed at the bank. The assistant's proposals, once approved, go through the same functions.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::app::{Core, random_hex};
use crate::assistant;
use crate::categories::{self, Category};
use crate::data::{is_deleted, merchant_of};
use crate::error::{Fail, Res};
use crate::myrules::{self, Matcher, Rule};
use crate::{budgets, js};

fn unknown_category() -> Fail {
    Fail::new(400, "Unknown category.")
}

impl Core {
    /// Remembers a category you picked; an empty code goes back to automatic.
    /// With `id` the choice is for that transaction's merchant, so it covers every transaction from it.
    /// With `ids` (Edit multiple) the choice is for exactly those transactions, and wins over the merchant's.
    pub fn categorize(
        &mut self,
        id: Option<&Value>,
        ids: Option<&Value>,
        code: Option<&Value>,
    ) -> Res<Value> {
        let code = js::string_or_empty(code);
        if !code.is_empty() && !Core::known_category(self.cats()?.catalog(), &code) {
            return Err(unknown_category());
        }
        let all = self.store.map("transactions.json")?;
        let mut choices = self.store.map("choices.json")?;
        let put = |choices: &mut Map<String, Value>, key: String| {
            if code.is_empty() {
                choices.shift_remove(&key);
            } else {
                choices.insert(key, json!(code));
            }
        };
        if let Some(ids) = ids.and_then(Value::as_array) {
            if ids.is_empty() || ids.len() > 5000 {
                return Err(Fail::new(400, "Pick at least one transaction."));
            }
            let known: Vec<String> = ids
                .iter()
                .map(|x| js::string(Some(x)))
                .filter(|x| all.get(x).is_some_and(js::truthy))
                .collect();
            if known.is_empty() {
                return Err(Fail::new(404, "Those transactions were not found."));
            }
            for x in &known {
                put(&mut choices, format!("id:{x}"));
            }
            self.store.write_map("choices.json", choices)?;
            return Ok(json!({ "count": known.len() }));
        }
        let Some(t) = all.get(&js::string(id)).filter(|t| js::truthy(t)) else {
            return Err(Fail::new(404, "That transaction was not found."));
        };
        let key = merchant_of(t);
        if key.is_empty() {
            return Err(Fail::new(
                400,
                "This transaction has no description to remember a category for.",
            ));
        }
        put(&mut choices, key.clone());
        choices.shift_remove(&format!("id:{}", js::string(js::get(t, "id")))); // the merchant's category now applies to this one too
        self.store.write_map("choices.json", choices)?;
        let mut out = Map::new();
        js::put(&mut out, "merchant", js::get(t, "name").cloned());
        out.insert(
            "count".into(),
            json!(all.values().filter(|x| merchant_of(x) == key).count()),
        );
        Ok(Value::Object(out))
    }

    pub fn set_date(&mut self, id: Option<&Value>, date: Option<&Value>) -> Res<Value> {
        let all = self.store.map("transactions.json")?;
        let Some(t) = all.get(&js::string(id)).filter(|t| js::truthy(t)) else {
            return Err(Fail::new(404, "That transaction was not found."));
        };
        // Nothing given, or an empty date, puts the bank's own date back.
        let date = date.filter(|d| !d.is_null());
        let cleared = date.is_none_or(|d| d.as_str() == Some(""));
        if !cleared && !date.and_then(Value::as_str).is_some_and(js::valid_day) {
            return Err(Fail::new(400, "That is not a valid date."));
        }
        let mut edits = self.store.map("edits.json")?;
        let key = js::string(js::get(t, "id"));
        let mut mine = edits
            .get(&key)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        match date.filter(|d| !cleared && Some(*d) != js::get(t, "date")) {
            Some(date) => mine.insert("date".into(), date.clone()),
            None => mine.shift_remove("date"),
        };
        let shown = js::either(&[mine.get("date"), js::get(t, "date")]).cloned();
        if mine.is_empty() {
            edits.shift_remove(&key);
        } else {
            edits.insert(key, Value::Object(mine));
        }
        self.store.write_map("edits.json", edits)?;
        let mut out = Map::new();
        js::put(&mut out, "name", js::get(t, "name").cloned());
        js::put(&mut out, "date", shown);
        js::put(&mut out, "original", js::get(t, "date").cloned());
        Ok(Value::Object(out))
    }

    pub fn set_deleted(&mut self, ids: Option<&Value>, deleted: bool) -> Res<Value> {
        let all = self.store.map("transactions.json")?;
        let mut edits = self.store.map("edits.json")?;
        let here = |id: &str| all.get(id).is_some_and(js::truthy);
        let marked = |e: Option<&Value>| e.is_some_and(|e| js::truthy_opt(js::get(e, "deleted")));
        // With no list, restore everything that was deleted.
        let list: Vec<String> = match ids.and_then(Value::as_array) {
            Some(ids) => ids.iter().map(|x| js::string(Some(x))).collect(),
            None if deleted => Vec::new(),
            None => edits
                .iter()
                .filter(|(_, e)| marked(Some(e)))
                .map(|(k, _)| k.clone())
                .collect(),
        };
        if list.is_empty() || list.len() > 5000 {
            return Err(Fail::new(
                400,
                if deleted {
                    "Pick at least one transaction."
                } else {
                    "Nothing to restore."
                },
            ));
        }
        let mut count = 0;
        for id in &list {
            if deleted && !here(id) {
                continue;
            }
            if marked(edits.get(id)) == deleted {
                continue;
            }
            let mut mine = edits
                .get(id)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if deleted {
                mine.insert("deleted".into(), json!(true));
            } else {
                mine.shift_remove("deleted");
            }
            if mine.is_empty() {
                edits.shift_remove(id);
            } else {
                edits.insert(id.clone(), Value::Object(mine));
            }
            count += 1;
        }
        if deleted && count == 0 && !list.iter().any(|id| here(id)) {
            return Err(Fail::new(404, "Those transactions were not found."));
        }
        self.store.write_map("edits.json", edits)?;
        Ok(json!({ "count": count }))
    }

    // ---------- budgets ----------

    /// A monthly cap per spending category, kept in data/budgets.json. caps: { code: dollars, or null to remove }.
    pub fn set_budgets(&mut self, caps: Option<&Value>, replace: bool) -> Res<Value> {
        let cats = self.cats()?;
        let changes = budgets::clean(caps, cats.catalog());
        if !replace && changes.is_empty() {
            return Err(Fail::new(
                400,
                "No budget to save: give a spending category and an amount.",
            ));
        }
        let mut file = if replace {
            Map::new()
        } else {
            self.store.map("budgets.json")?
        };
        let mut kept = file
            .get("caps")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut count = 0;
        for (code, change) in changes {
            match change {
                None => {
                    if kept.shift_remove(&code).is_some() {
                        count += 1;
                    }
                }
                Some(cap) => {
                    if !kept
                        .get(&code)
                        .is_some_and(|now| now.is_number() && now.as_f64() == Some(cap))
                    {
                        kept.insert(code, js::num(cap));
                        count += 1;
                    }
                }
            }
        }
        file.insert("caps".into(), Value::Object(kept.clone()));
        self.store.write_map("budgets.json", file)?;
        Ok(json!({ "budgets": kept, "changed": count }))
    }

    // ---------- your own categories ----------

    /// body: { edit: { code, label, emoji, group } } | { add: { label, emoji, group } } | { remove: code } | { reset: code }
    /// Returns the code of the category that was changed.
    pub fn set_category(&mut self, body: &Value) -> Res<String> {
        let built = self.cats()?;
        let mut custom = built.custom.clone();
        let list = built.catalog();
        let taken = |label: &str, group: &str| {
            list.iter().any(|c: &Category| {
                c.group == group && c.label.to_lowercase() == label.to_lowercase()
            })
        };
        let nameless = || Fail::new(400, "Give the category a name and a group.");
        let code: String;
        if let Some(add) = js::get(body, "add").filter(|a| js::is_object(Some(a))) {
            let one = categories::clean_added(add).ok_or_else(nameless)?;
            if taken(&one.label, &one.group) {
                return Err(Fail::new(
                    409,
                    format!(
                        "There is already a category called \"{}\" in that group.",
                        one.label
                    ),
                ));
            }
            code = loop {
                let made = format!("X_{}", random_hex(5).to_uppercase());
                if !custom.added.contains_key(&made) {
                    break made;
                }
            };
            custom.added.insert(code.clone(), one);
        } else if let Some(edit) = js::get(body, "edit").filter(|e| js::is_object(Some(e))) {
            let wanted = js::at(edit, "code").as_str();
            let Some(target) = list
                .iter()
                .find(|c| Some(c.code.as_str()) == wanted)
                .filter(|c| !c.fixed)
            else {
                return Err(Fail::new(404, "That category cannot be changed."));
            };
            code = target.code.clone();
            if target.added {
                // What was there, with what was sent laid over it.
                let mut merged = custom
                    .added
                    .get(&code)
                    .map(|a| a.to_json())
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default();
                if let Some(sent) = edit.as_object() {
                    merged.extend(sent.clone());
                }
                let one = categories::clean_added(&Value::Object(merged)).ok_or_else(nameless)?;
                custom.added.insert(code.clone(), one);
            } else {
                let patch = categories::clean_edit(edit);
                if patch == categories::Edit::default() || !categories::is_built_in(&code) {
                    return Err(Fail::new(400, "Nothing to change."));
                }
                // Several of the bank's codes can show as this one category: the change covers all of them.
                for c in built.same_as(&code) {
                    let merged = custom
                        .edits
                        .get(&c)
                        .cloned()
                        .unwrap_or_default()
                        .with(&patch);
                    custom.edits.insert(c, merged);
                }
            }
        } else if let Some(remove) = js::at(body, "remove").as_str() {
            if custom.added.shift_remove(remove).is_none() {
                return Err(Fail::new(404, "Only categories you added can be removed."));
            }
            code = remove.to_string();
            // Transactions filed under it go back to automatic, and its budget goes with it.
            let mut choices = self.store.map("choices.json")?;
            choices.retain(|_, chosen| chosen.as_str() != Some(&code));
            self.store.write_map("choices.json", choices)?;
            let mut file = self.store.read_or("budgets.json", json!({ "caps": {} }))?;
            if let Some(caps) = file.get_mut("caps").and_then(Value::as_object_mut)
                && caps.shift_remove(&code).is_some()
            {
                self.store.write("budgets.json", &file)?;
            }
        } else if let Some(reset) = js::at(body, "reset").as_str() {
            code = reset.to_string();
            for c in built.same_as(&code) {
                custom.edits.shift_remove(&c);
            }
        } else {
            return Err(Fail::new(400, "Nothing to change."));
        }
        let checked = categories::clean_custom(Some(&custom.to_json()));
        self.store.write("categories.json", &checked.to_json())?;
        Ok(code)
    }

    // ---------- rules of your own ----------
    // "When the description contains this, file it under that." Kept in data/rules.json (see myrules.rs).

    /// body: { add: { text, category, when } } | { remove: id } | { preview: { text, when } }
    pub fn set_rule(&mut self, body: &Value) -> Res<Value> {
        let mut list = self.rules()?;
        let save = |core: &Core, list: &[Rule]| {
            core.store
                .write_list("rules.json", list.iter().map(Rule::to_json).collect())
        };
        if let Some(preview) = js::get(body, "preview").filter(|p| js::is_object(Some(p))) {
            // How many transactions a rule would catch, and a few of them, before it is saved.
            let text = myrules::clean_text(js::get(preview, "text"));
            if js::len(&text) < 2 {
                return Ok(json!({ "count": 0, "examples": [] }));
            }
            let trial = [Rule {
                id: "preview".into(),
                text,
                when: myrules::direction(js::get(preview, "when")).to_string(),
                category: String::new(),
            }];
            let hit = Matcher::new(&trial);
            let edits = self.store.map("edits.json")?;
            let mut examples: Vec<Value> = Vec::new();
            let mut count = 0;
            let overlay = self.overlay()?;
            for t in self.store.map("transactions.json")?.values() {
                let now = overlay.shown(t);
                if is_deleted(&edits, t) || hit.find(&now).is_none() {
                    continue;
                }
                count += 1;
                let name = js::get(&now, "name").cloned().unwrap_or(Value::Null);
                if examples.len() < 5 && !examples.contains(&name) {
                    examples.push(name);
                }
            }
            return Ok(json!({ "count": count, "examples": examples }));
        }
        if let Some(add) = js::get(body, "add").filter(|a| js::is_object(Some(a))) {
            let text = myrules::clean_text(js::get(add, "text"));
            let when = myrules::direction(js::get(add, "when"));
            let code = js::string_or_empty(js::get(add, "category"));
            if js::len(&text) < 2 {
                return Err(Fail::new(
                    400,
                    "Type at least two letters of the description to look for.",
                ));
            }
            if !Core::known_category(self.cats()?.catalog(), &code) {
                return Err(unknown_category());
            }
            // The same words and direction again replace the rule that was there.
            let same = list
                .iter()
                .position(|r| r.text.to_lowercase() == text.to_lowercase() && r.when == when);
            if same.is_none() && list.len() >= myrules::MAX {
                return Err(Fail::new(
                    400,
                    format!(
                        "That is as many rules as the app keeps ({}). Remove one first.",
                        myrules::MAX
                    ),
                ));
            }
            let rule = Rule {
                id: same.map_or_else(|| format!("r{}", random_hex(6)), |at| list[at].id.clone()),
                text,
                when: when.to_string(),
                category: code,
            };
            let id = rule.id.clone();
            match same {
                Some(at) => list[at] = rule,
                None => list.push(rule),
            }
            save(self, &list)?;
            return Ok(json!({ "id": id, "replaced": same.is_some() }));
        }
        if let Some(remove) = js::at(body, "remove").as_str() {
            if !list.iter().any(|r| r.id == remove) {
                return Err(Fail::new(404, "That rule was not found."));
            }
            list.retain(|r| r.id != remove);
            save(self, &list)?;
            return Ok(json!({ "removed": true }));
        }
        Err(Fail::new(400, "Nothing to change."))
    }

    /// Applies changes the assistant proposed and you approved. Each one is checked again against the
    /// current data, then goes through the same functions the page's own controls use.
    pub fn apply_actions(&mut self, list: Option<&Value>) -> Res<Value> {
        // Categories the assistant asked to create come first, so the changes after them can use them.
        let all: Vec<&Value> = list
            .and_then(Value::as_array)
            .map(|l| l.iter().filter(|a| js::is_object(Some(a))).collect())
            .unwrap_or_default();
        let is_create = |a: &Value| js::at(a, "type").as_str() == Some("create_category");
        let mut made: HashMap<String, String> = HashMap::new();
        let mut created = 0;
        let to_create: Vec<Value> = all
            .iter()
            .filter(|a| is_create(a))
            .map(|a| (*a).clone())
            .collect();
        let (creations, _) = assistant::check_actions(&to_create, &self.build_data()?, None);
        for a in creations {
            let name = js::at(&a, "name").as_str().unwrap_or("").to_string();
            let code = self.set_category(
                &json!({ "add": { "label": name, "emoji": a["emoji"], "group": a["group"] } }),
            )?;
            made.insert(name.to_lowercase(), code);
            created += 1;
        }
        let rest: Vec<Value> = all
            .iter()
            .filter(|a| !is_create(a))
            .map(|a| {
                let mut a = (*a).clone();
                if let Some(named) = js::at(&a, "category")
                    .as_str()
                    .and_then(|c| c.strip_prefix(assistant::NEW))
                    .map(str::to_string)
                {
                    a["category"] =
                        json!(made.get(&named.to_lowercase()).cloned().unwrap_or(named));
                }
                a
            })
            .collect();
        let (checked, skipped) = assistant::check_actions(&rest, &self.build_data()?, None);
        if checked.is_empty() && created > 0 {
            return Ok(
                json!({ "applied": created, "changed": 0, "created": created, "deleted": [], "skipped": skipped }),
            );
        }
        if checked.is_empty() {
            return Err(Fail::new(
                400,
                "None of those changes can be applied any more.",
            ));
        }
        let mut deleted: Vec<Value> = Vec::new();
        let mut caps = Map::new();
        let (mut changed, mut rules) = (0, 0);
        let count = |r: Value| r["count"].as_u64().unwrap_or(0);
        for a in &checked {
            match js::at(a, "type").as_str().unwrap_or("") {
                "set_category" => {
                    changed +=
                        count(self.categorize(None, js::get(a, "ids"), js::get(a, "category"))?)
                }
                "set_category_for_merchant" => {
                    changed +=
                        count(self.categorize(js::get(a, "id"), None, js::get(a, "category"))?)
                }
                "set_date" => {
                    self.set_date(js::get(a, "id"), js::get(a, "date"))?;
                    changed += 1;
                }
                "rename" => {
                    changed += count(self.edit_transaction(
                        &json!({ "id": a["id"], "name": a["name"], "all": a["all"] }),
                    )?);
                }
                "set_amount" => {
                    let paid = js::number(js::get(a, "amount"));
                    let amount = if a["money"] == "in" { paid } else { -paid };
                    self.edit_transaction(&json!({ "id": a["id"], "amount": js::num(amount) }))?;
                    changed += 1;
                }
                "delete" => {
                    changed += count(self.set_deleted(js::get(a, "ids"), true)?);
                    deleted.extend(js::at(a, "ids").as_array().cloned().unwrap_or_default());
                }
                "create_rule" => {
                    self.set_rule(&json!({ "add": { "text": a["text"], "category": a["category"], "when": a["when"] } }))?;
                    rules += 1;
                }
                "set_budget" => {
                    caps.insert(js::string(js::get(a, "category")), a["amount"].clone());
                }
                "remove_budget" => {
                    caps.insert(js::string(js::get(a, "category")), Value::Null);
                }
                _ => {}
            }
        }
        if !caps.is_empty() {
            let n = caps.len() as u64;
            self.set_budgets(Some(&Value::Object(caps)), false)?;
            changed += n;
        }
        Ok(
            json!({ "applied": checked.len() + created, "changed": changed, "created": created, "rules": rules, "deleted": deleted, "skipped": skipped }),
        )
    }
}
