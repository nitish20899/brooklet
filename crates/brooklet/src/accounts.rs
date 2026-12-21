//! Accounts that are not a bank connection: the sample data, a bank's CSV export, and transactions typed
//! in by hand. Also a name of your own for any account, and the tidying up after one is removed.

use serde_json::{Map, Value, json};

use crate::app::{Core, random_id};
use crate::error::{Fail, Res};
use crate::plaid::tidy_name;
use crate::{csv, js, sample};

fn id_of(item: &Value) -> &str {
    js::at(item, "item_id").as_str().unwrap_or("")
}

/// Letters and digits only, with dashes between: the name an imported account is kept under.
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let cut = js::cut(out.trim_matches('-'), 40);
    if cut.is_empty() {
        "account".to_string()
    } else {
        cut.to_string()
    }
}

impl Core {
    /// What you chose or changed for transactions that are no longer here goes with them.
    pub fn drop_orphans(&mut self) -> Res<()> {
        let all = self.store.map("transactions.json")?;
        let here = |id: &str| all.get(id).is_some_and(js::truthy);
        let mut choices = self.store.map("choices.json")?;
        let before = choices.len();
        choices.retain(|k, _| !k.strip_prefix("id:").is_some_and(|id| !here(id)));
        if choices.len() != before {
            self.store.write_map("choices.json", choices)?;
        }
        let mut edits = self.store.map("edits.json")?;
        let before = edits.len();
        edits.retain(|k, _| here(k));
        if edits.len() != before {
            self.store.write_map("edits.json", edits)?;
        }
        Ok(())
    }

    /// Made-up transactions for trying the app out: added and removed like any other account.
    pub fn set_sample(&mut self, on: bool) -> Res<Value> {
        let mut items: Vec<Value> = self
            .store
            .list("items.json")?
            .into_iter()
            .filter(|i| id_of(i) != sample::ITEM)
            .collect();
        let mut all = self.store.map("transactions.json")?;
        all.retain(|_, t| js::at(t, "item").as_str() != Some(sample::ITEM));
        if on {
            let now = js::now_iso();
            for t in sample::sample_transactions(chrono::Local::now().date_naive()) {
                all.insert(js::string(js::get(&t, "id")), t);
            }
            items.push(json!({ "item_id": sample::ITEM, "source": "sample", "institution": "Sample data", "cursor": null, "accounts": sample::accounts(), "added_at": now, "last_sync": now, "error": null }));
        }
        self.store.write_map("transactions.json", all)?;
        self.store.write_list("items.json", items)?;
        if !on {
            self.drop_orphans()?;
        }
        Ok(json!({ "on": on }))
    }

    /// A bank's CSV export. With commit false this only reports what was read, for the page to show first.
    /// The second value is how many new transactions were saved.
    pub fn import_csv(&mut self, body: &Value) -> Res<(Value, usize)> {
        let text = js::at(body, "text").as_str().unwrap_or("");
        if js::trim(text).is_empty() {
            return Err(Fail::new(400, "That file is empty."));
        }
        let parsed = csv::parse(text);
        if parsed.rows.is_empty() {
            return Err(Fail::new(400, "No rows were found in that file."));
        }
        let found = csv::detect(&parsed.rows);
        let given = js::get(body, "options").filter(|o| js::is_object(Some(o)));
        let given_columns = given
            .and_then(|g| js::get(g, "columns"))
            .filter(|c| js::truthy(c));
        let col = |key: &str, detected: i64| -> i64 {
            let v = given_columns
                .and_then(|c| js::get(c, key))
                .and_then(Value::as_f64);
            match v {
                Some(v) if v.fract() == 0.0 && v >= -1.0 && v < found.width as f64 => v as i64,
                _ => detected,
            }
        };
        let flag = |key: &str, detected: bool| {
            given
                .and_then(|g| js::get(g, key))
                .and_then(Value::as_bool)
                .unwrap_or(detected)
        };
        let c = found.columns;
        let options = csv::Options {
            header: flag("header", found.header),
            columns: csv::Columns {
                date: col("date", c.date),
                description: col("description", c.description),
                amount: col("amount", c.amount),
                debit: col("debit", c.debit),
                credit: col("credit", c.credit),
                category: col("category", c.category),
            },
            day_first: flag("dayFirst", found.day_first.unwrap_or(false)),
            flip: flag("flip", found.flip),
        };
        let result = csv::read(&parsed.rows, &options);
        let name = js::tidy(
            Some(&json!(js::string_or_empty(js::get(body, "account")))),
            60,
        );
        let name = if name.is_empty() {
            "Imported account".to_string()
        } else {
            name
        };
        // A file goes into the imported account that already goes by this name, whether that is the name it
        // was first imported under or one you gave it since. Otherwise it starts a new account.
        let goes_by = |n: Option<&Value>| {
            n.and_then(Value::as_str)
                .is_some_and(|n| !n.is_empty() && n.to_lowercase() == name.to_lowercase())
        };
        let same = self.store.list("items.json")?.into_iter().find(|i| {
            js::at(i, "source").as_str() == Some("csv")
                && (goes_by(js::get(i, "label")) || goes_by(js::get(i, "institution")))
        });
        let item_id = match &same {
            Some(same) => id_of(same).to_string(),
            None => format!("csv-{}", slug(&name)),
        };
        let rows = csv::with_ids(&item_id, result.rows);
        let mut all = self.store.map("transactions.json")?;
        let fresh: Vec<&csv::Row> = rows
            .iter()
            .filter(|r| !all.get(&r.id).is_some_and(js::truthy))
            .collect();
        let from = usize::from(found.header);
        let mut report = Map::new();
        let shown = same
            .as_ref()
            .and_then(|same| js::either(&[js::get(same, "label"), js::get(same, "institution")]))
            .cloned();
        report.insert(
            "account".into(),
            if same.is_some() {
                shown.unwrap_or(Value::Null)
            } else {
                json!(name)
            },
        );
        report.insert("headers".into(), json!(found.headers));
        report.insert("options".into(), json!({ "header": options.header, "columns": options.columns.to_json(), "dayFirst": options.day_first, "flip": options.flip }));
        report.insert("unsure".into(), json!(found.day_first.is_none()));
        report.insert("read".into(), json!(rows.len()));
        report.insert("fresh".into(), json!(fresh.len()));
        report.insert("duplicates".into(), json!(rows.len() - fresh.len()));
        report.insert("skipped".into(), json!(result.skipped.len()));
        report.insert(
            "skippedLines".into(),
            json!(result.skipped.iter().take(8).collect::<Vec<_>>()),
        );
        report.insert(
            "preview".into(),
            Value::Array(
                rows.iter()
                    .take(6)
                    .map(|r| json!({ "date": r.date, "name": r.name, "amount": js::num(r.amount) }))
                    .collect(),
            ),
        );
        report.insert(
            "sample".into(),
            json!(parsed.rows.iter().skip(from).take(3).collect::<Vec<_>>()),
        );
        if !js::truthy_opt(js::get(body, "commit")) {
            return Ok((Value::Object(report), 0));
        }
        if rows.is_empty() {
            return Err(Fail::new(
                400,
                "No transactions could be read from that file. Check which columns hold the date, the description and the amount.",
            ));
        }
        let imported = fresh.len();
        for r in fresh {
            let legacy: Vec<&str> = if r.category.is_empty() {
                Vec::new()
            } else {
                vec![&r.category]
            };
            let row = json!({
                "id": r.id, "item": item_id, "account": item_id, "date": r.date, "name": tidy_name(Some(&json!(r.name))), "text": r.name, "logo": null,
                "amount": js::num(r.amount), "primary": null, "detailed": null, "legacy": legacy, "pending": false
            });
            all.insert(r.id.clone(), row);
        }
        self.store.write_map("transactions.json", all)?;
        let mut items = self.store.list("items.json")?;
        let now = js::now_iso();
        if !items.iter().any(|i| id_of(i) == item_id) {
            items.push(json!({ "item_id": item_id, "source": "csv", "institution": name, "cursor": null, "accounts": [{ "id": item_id, "name": name, "mask": "", "type": "" }], "added_at": now, "last_sync": now, "error": null }));
        }
        if let Some(item) = items
            .iter_mut()
            .find(|i| id_of(i) == item_id)
            .and_then(Value::as_object_mut)
        {
            item.insert("last_sync".into(), json!(now));
        }
        self.store.write_list("items.json", items)?;
        report.insert("imported".into(), json!(imported));
        Ok((Value::Object(report), imported))
    }

    /// A transaction typed in by hand, for cash and anything no bank knows about.
    pub fn add_manual(&mut self, body: &Value) -> Res<Value> {
        let date = js::string_or_empty(js::get(body, "date"));
        if !js::valid_day(&date) {
            return Err(Fail::new(400, "That is not a valid date."));
        }
        let name = js::tidy(
            Some(&json!(js::string_or_empty(js::get(body, "name")))),
            140,
        );
        if name.is_empty() {
            return Err(Fail::new(400, "Give the transaction a description."));
        }
        let value = js::round2(js::number(js::get(body, "amount")));
        if !value.is_finite() || value == 0.0 || value.abs() > 100_000_000.0 {
            return Err(Fail::new(
                400,
                "Give an amount: negative for money out, positive for money in.",
            ));
        }
        let code = js::string_or_empty(js::get(body, "category"));
        if !code.is_empty() && !Core::known_category(self.cats()?.catalog(), &code) {
            return Err(Fail::new(400, "Unknown category."));
        }
        let mut items = self.store.list("items.json")?;
        let now = js::now_iso();
        if !items.iter().any(|i| id_of(i) == "manual") {
            items.push(json!({ "item_id": "manual", "source": "manual", "institution": "Added by hand", "cursor": null, "accounts": [{ "id": "manual", "name": "Cash", "mask": "", "type": "" }], "added_at": now, "last_sync": now, "error": null }));
            self.store.write_list("items.json", items)?;
        }
        let mut all = self.store.map("transactions.json")?;
        let id = format!("manual-{}", random_id());
        all.insert(id.clone(), json!({ "id": id, "item": "manual", "account": "manual", "date": date, "name": name, "text": name, "logo": null, "amount": js::num(value), "primary": null, "detailed": null, "legacy": [], "pending": false }));
        self.store.write_map("transactions.json", all)?;
        if !code.is_empty() {
            let mut choices = self.store.map("choices.json")?;
            choices.insert(format!("id:{id}"), json!(code));
            self.store.write_map("choices.json", choices)?;
        }
        Ok(json!({ "id": id }))
    }

    /// A name of your own for an account, shown instead of the bank's. An empty name goes back to the bank's.
    pub fn rename_item(&mut self, item_id: Option<&Value>, name: Option<&Value>) -> Res<Value> {
        let mut items = self.store.list("items.json")?;
        let Some(item) = items
            .iter_mut()
            .find(|i| item_id.is_some_and(|id| id.is_string() && js::get(i, "item_id") == Some(id)))
            .and_then(Value::as_object_mut)
        else {
            return Err(Fail::new(404, "That connection was not found."));
        };
        let label = js::tidy(name, 60);
        if !label.is_empty() && item.get("institution").and_then(Value::as_str) != Some(&label) {
            item.insert("label".into(), json!(label));
        } else {
            item.shift_remove("label");
        }
        let shown = js::either(&[item.get("label"), item.get("institution")]).cloned();
        self.store.write_list("items.json", items)?;
        let mut out = Map::new();
        js::put(&mut out, "name", shown);
        Ok(Value::Object(out))
    }
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn an_imported_account_gets_a_plain_name_to_be_kept_under() {
        assert_eq!(slug("My Bank"), "my-bank");
        assert_eq!(slug("  Crédit — Épargne (2) "), "cr-dit-pargne-2");
        assert_eq!(slug("!!!"), "account");
        assert_eq!(slug(&"a".repeat(60)), "a".repeat(40));
    }
}
