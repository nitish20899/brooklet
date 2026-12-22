//! What a person changed about a transaction, laid over what the bank sent. The bank's own values stay
//! as they are in transactions.json: a sync never undoes a change, and every change can be taken back.
//! edits.json holds the changes to single transactions, and names.json the names given to a merchant,
//! which cover every transaction from it.

use std::borrow::Cow;

use serde_json::{Map, Value, json};

use crate::app::{CURRENCIES, Core};
use crate::data::merchant_of;
use crate::error::{Fail, Res};
use crate::{js, myrules};

const NAME_MAX: usize = 140;
const AMOUNT_MAX: f64 = 100_000_000.0;

pub struct Overlay {
    edits: Map<String, Value>,
    names: Map<String, Value>,
}

impl Overlay {
    /// The transaction as the app shows it: the bank's, with your name, amount and date in their place.
    /// Its `text` keeps the bank's own wording, so a rule finds it by either.
    pub fn shown<'a>(&self, t: &'a Value) -> Cow<'a, Value> {
        let mine = self.edits.get(&js::string(js::get(t, "id")));
        let own = |field: &str| {
            mine.and_then(|e| js::get(e, field))
                .filter(|v| js::truthy(v))
        };
        let name = own("name").or_else(|| {
            let key = merchant_of(t);
            self.names.get(&key).filter(|v| js::truthy(v))
        });
        let name = name.filter(|n| Some(*n) != js::get(t, "name"));
        let (amount, date) = (own("amount"), own("date"));
        if name.is_none() && amount.is_none() && date.is_none() {
            return Cow::Borrowed(t);
        }
        let mut out = t.clone();
        if let Some(name) = name {
            out["text"] = json!(myrules::described(t));
            out["name"] = name.clone();
        }
        if let Some(amount) = amount {
            out["amount"] = amount.clone();
        }
        if let Some(date) = date {
            out["date"] = date.clone();
        }
        Cow::Owned(out)
    }

    /// What was paid in another currency, where you said so: { amount, currency }.
    pub fn foreign(&self, t: &Value) -> Option<&Value> {
        self.edits
            .get(&js::string(js::get(t, "id")))
            .and_then(|e| js::get(e, "foreign"))
            .filter(|f| js::is_object(Some(f)))
    }
}

impl Core {
    pub fn overlay(&self) -> Res<Overlay> {
        Ok(Overlay {
            edits: self.store.map("edits.json")?,
            names: self.store.map("names.json")?,
        })
    }

    /// Changes any part of one transaction, all in one go: everything is checked before anything is
    /// saved. body: { id, name, amount (money out is negative), foreign: { amount, currency } or null,
    /// date, category, all }. What is left out stays as it is, and giving the bank's own value back takes
    /// the change away. With `all`, the name and the category are for every transaction from the same
    /// merchant, now and in future; the amount and the date are only ever this one's.
    pub fn edit_transaction(&mut self, body: &Value) -> Res<Value> {
        let all = self.store.map("transactions.json")?;
        let id = js::string(js::get(body, "id"));
        let Some(t) = all.get(&id).filter(|t| js::truthy(t)) else {
            return Err(Fail::new(404, "That transaction was not found."));
        };
        let merchant = merchant_of(t);
        let every = js::truthy_opt(js::get(body, "all")) && !merchant.is_empty();
        let mut edits = self.store.map("edits.json")?;
        let mut names = self.store.map("names.json")?;
        let mut choices = self.store.map("choices.json")?;
        let mut mine = edits
            .get(&id)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut touched = false;

        if let Some(given) = js::get(body, "name") {
            touched = true;
            let name = js::tidy(Some(given), NAME_MAX);
            if name.is_empty() {
                return Err(Fail::new(400, "Give the transaction a name."));
            }
            let bank = js::string_or_blank(js::get(t, "name"));
            if every {
                if name == bank {
                    names.shift_remove(&merchant);
                } else {
                    names.insert(merchant.clone(), json!(name));
                }
                mine.shift_remove("name");
            } else {
                let usual = names.get(&merchant).and_then(Value::as_str);
                if name == usual.unwrap_or(&bank) {
                    mine.shift_remove("name");
                } else {
                    mine.insert("name".into(), json!(name));
                }
            }
        }

        // Left out, what was paid in another currency stays as it was; null takes it away.
        let given_foreign = js::get(body, "foreign");
        let foreign = given_foreign.filter(|f| !f.is_null());
        if let Some(given) = js::get(body, "amount") {
            touched = true;
            let amount = js::round2(js::number(Some(given)));
            if !amount.is_finite() || amount == 0.0 || amount.abs() > AMOUNT_MAX {
                return Err(Fail::new(400, "Give an amount, such as 25.00."));
            }
            if amount == js::number(js::get(t, "amount")) {
                mine.shift_remove("amount");
            } else {
                mine.insert("amount".into(), js::num(amount));
            }
            match foreign {
                Some(f) => {
                    let currency = js::at(f, "currency").as_str().unwrap_or("");
                    let paid = js::round2(js::number(js::get(f, "amount")).abs());
                    if !CURRENCIES.contains(&currency) || currency == self.currency()? {
                        return Err(Fail::new(400, "That currency is not on the list."));
                    }
                    if !paid.is_finite() || paid == 0.0 || paid > AMOUNT_MAX {
                        return Err(Fail::new(400, "Give an amount, such as 25.00."));
                    }
                    mine.insert(
                        "foreign".into(),
                        json!({ "amount": js::num(paid), "currency": currency }),
                    );
                }
                None if given_foreign.is_some() => {
                    mine.shift_remove("foreign");
                }
                None => {}
            }
        } else if foreign.is_some() {
            return Err(Fail::new(
                400,
                "Say what it came to in your own currency as well.",
            ));
        }

        if let Some(given) = js::get(body, "date") {
            touched = true;
            if !given.as_str().is_some_and(js::valid_day) {
                return Err(Fail::new(400, "That is not a valid date."));
            }
            if Some(given) == js::get(t, "date") {
                mine.shift_remove("date");
            } else {
                mine.insert("date".into(), given.clone());
            }
        }

        if let Some(given) = js::get(body, "category") {
            touched = true;
            let code = js::string_or_empty(Some(given));
            if !code.is_empty() && !Core::known_category(self.cats()?.catalog(), &code) {
                return Err(Fail::new(400, "Unknown category."));
            }
            let own = format!("id:{id}");
            if every {
                choices.shift_remove(&own);
            }
            let key = if every { merchant.clone() } else { own };
            if code.is_empty() {
                choices.shift_remove(&key);
            } else {
                choices.insert(key, json!(code));
            }
        }

        if !touched {
            return Err(Fail::new(400, "Nothing to change."));
        }
        if mine.is_empty() {
            edits.shift_remove(&id);
        } else {
            edits.insert(id, Value::Object(mine));
        }
        let count = if every {
            all.values().filter(|x| merchant_of(x) == merchant).count()
        } else {
            1
        };
        for (file, map) in [
            ("edits.json", edits),
            ("names.json", names),
            ("choices.json", choices),
        ] {
            if self.store.map(file)? != map {
                self.store.write_map(file, map)?;
            }
        }
        let now = self.overlay()?;
        let now = now.shown(t);
        let mut out = Map::new();
        js::put(&mut out, "name", js::get(&now, "name").cloned());
        js::put(&mut out, "date", js::get(&now, "date").cloned());
        js::put(&mut out, "amount", js::get(&now, "amount").cloned());
        out.insert("count".into(), json!(count));
        Ok(Value::Object(out))
    }

    /// A purchase gets a new id from the bank when it stops being pending. What you had changed about it
    /// moves along. `rows` are transactions as Plaid sends them.
    pub fn follow_settled(&mut self, rows: &[&Value]) -> Res<()> {
        let mut edits = self.store.map("edits.json")?;
        let mut choices = self.store.map("choices.json")?;
        let (mut moved_edits, mut moved_choices) = (false, false);
        for t in rows {
            let id = |key: &str| {
                js::at(t, key)
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };
            let (Some(was), Some(now)) = (id("pending_transaction_id"), id("transaction_id"))
            else {
                continue;
            };
            if !edits.contains_key(&now)
                && let Some(mine) = edits.shift_remove(&was)
            {
                edits.insert(now.clone(), mine);
                moved_edits = true;
            }
            let (was, now) = (format!("id:{was}"), format!("id:{now}"));
            if !choices.contains_key(&now)
                && let Some(code) = choices.shift_remove(&was)
            {
                choices.insert(now, code);
                moved_choices = true;
            }
        }
        if moved_edits {
            self.store.write_map("edits.json", edits)?;
        }
        if moved_choices {
            self.store.write_map("choices.json", choices)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn over(edits: Value, names: Value) -> Overlay {
        let map = |v: Value| v.as_object().cloned().unwrap();
        Overlay {
            edits: map(edits),
            names: map(names),
        }
    }

    #[test]
    fn your_values_stand_in_for_the_banks_and_rules_still_find_the_banks_wording() {
        let t = json!({ "id": "t1", "name": "SQ *CRNR 0042", "text": "SQ *CRNR 0042 TORONTO", "amount": -12.5, "date": "2026-12-03" });
        assert!(matches!(
            over(json!({}), json!({})).shown(&t),
            Cow::Borrowed(_)
        ));
        let o = over(
            json!({ "t1": { "name": "Corner Shop", "amount": -20, "date": "2026-12-01", "foreign": { "amount": 14.5, "currency": "EUR" } } }),
            json!({}),
        );
        let s = o.shown(&t);
        assert_eq!(
            (&s["name"], &s["amount"], &s["date"]),
            (&json!("Corner Shop"), &json!(-20), &json!("2026-12-01"))
        );
        let hay = myrules::haystack(&s);
        assert!(hay.contains("crnr 0042 toronto") && hay.contains("corner shop"));
        assert_eq!(
            o.foreign(&t),
            Some(&json!({ "amount": 14.5, "currency": "EUR" }))
        );
    }

    #[test]
    fn a_name_for_the_merchant_gives_way_to_one_for_the_transaction() {
        let t = json!({ "id": "t1", "name": "Corner Shop", "amount": -5, "date": "2026-12-03" });
        let names = json!({ merchant_of(&t): "The corner" });
        assert_eq!(
            over(json!({}), names.clone()).shown(&t)["name"],
            "The corner"
        );
        assert_eq!(
            over(json!({ "t1": { "name": "Snacks" } }), names.clone()).shown(&t)["name"],
            "Snacks"
        );
        // The bank's own name, chosen for this one alone.
        assert_eq!(
            over(json!({ "t1": { "name": "Corner Shop" } }), names).shown(&t)["name"],
            "Corner Shop"
        );
    }
}
