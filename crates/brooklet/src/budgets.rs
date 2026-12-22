//! Month-by-month spending per category. The Budgets page, the AI budget suggestions and the chat all
//! read the same figures from here, so they can never disagree.

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use crate::categories::Category;
use crate::js;

pub use crate::js::round2 as round;

/// What the figures are worked out from: one transaction as the app shows it.
pub struct Row<'a> {
    pub date: &'a str,
    pub amount: f64,
    pub kind: &'a str,
    pub cat: &'a str,
    pub label: &'a str,
    pub emoji: &'a str,
    pub group: &'a str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Month {
    pub key: String,
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatSpend {
    pub code: String,
    pub label: String,
    pub emoji: String,
    pub group: String,
    pub months: IndexMap<String, f64>,
    pub avg: f64,
    pub high: f64,
    pub now: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Income {
    pub months: IndexMap<String, f64>,
    pub avg: f64,
    pub now: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spending {
    pub months: Vec<Month>,
    pub current: String,
    pub basis: Vec<String>,
    pub exact: bool,
    pub cats: Vec<CatSpend>,
    pub income: Income,
}

fn months_json(months: &IndexMap<String, f64>) -> Value {
    Value::Object(
        months
            .iter()
            .map(|(k, v)| (k.clone(), js::num(*v)))
            .collect::<Map<_, _>>(),
    )
}

/// How many months the setup guide looks at when it helps with a first set of budgets.
const RECENT: usize = 2;

impl Spending {
    /// The last `n` whole months. Where there are not that many yet, the last `n` of any kind, each still
    /// marked as whole or not.
    pub fn last(&self, n: usize) -> Vec<Month> {
        let whole: Vec<Month> = self.months.iter().filter(|m| !m.partial).cloned().collect();
        let from = if whole.len() >= n {
            whole
        } else {
            self.months.clone()
        };
        from[from.len().saturating_sub(n)..].to_vec()
    }

    pub fn to_json(&self) -> Value {
        json!({
            "recent": self.last(RECENT).iter().map(|m| json!({ "key": m.key, "partial": m.partial })).collect::<Vec<_>>(),
            "months": self.months.iter().map(|m| json!({ "key": m.key, "partial": m.partial })).collect::<Vec<_>>(),
            "current": self.current,
            "basis": self.basis,
            "exact": self.exact,
            "cats": self.cats.iter().map(|c| json!({
                "code": c.code, "label": c.label, "emoji": c.emoji, "group": c.group, "months": months_json(&c.months),
                "avg": js::num(c.avg), "high": js::num(c.high), "now": js::num(c.now)
            })).collect::<Vec<_>>(),
            "income": { "months": months_json(&self.income.months), "avg": js::num(self.income.avg), "now": js::num(self.income.now) }
        })
    }
}

// The first `n` characters of a date, by position: a date is plain digits and dashes.
fn part(s: &str, from: usize, to: usize) -> &str {
    s.get(from..to.min(s.len())).unwrap_or("")
}

/// rows: the app's transactions (amount positive = money in). today: YYYY-MM-DD.
pub fn spending(rows: &[Row<'_>], today: &str) -> Spending {
    let cur = part(today, 0, 7).to_string();
    let mut cats: IndexMap<String, CatSpend> = IndexMap::new();
    let mut income: IndexMap<String, f64> = IndexMap::new();
    let mut first: Option<&str> = None;
    for t in rows {
        if t.kind == "transfer" || t.date.is_empty() {
            continue;
        }
        if first.is_none_or(|f| t.date < f) {
            first = Some(t.date);
        }
        let m = part(t.date, 0, 7).to_string();
        if t.kind == "income" {
            *income.entry(m).or_insert(0.0) += t.amount;
            continue;
        }
        let c = cats.entry(t.cat.to_string()).or_insert_with(|| CatSpend {
            code: t.cat.to_string(),
            label: t.label.to_string(),
            emoji: t.emoji.to_string(),
            group: t.group.to_string(),
            months: IndexMap::new(),
            avg: 0.0,
            high: 0.0,
            now: 0.0,
        });
        *c.months.entry(m).or_insert(0.0) -= t.amount; // refunds net against the category they came from
    }

    let mut keys: Vec<String> = Vec::new();
    let start = first.unwrap_or(&cur);
    let (mut y, mut mo) = (
        js::str_to_number(part(start, 0, 4)),
        js::str_to_number(part(start, 5, 7)),
    );
    for _ in 0..240 {
        let month = js::num_str(mo);
        let k = format!(
            "{}-{}{}",
            js::num_str(y),
            if js::len(&month) < 2 { "0" } else { "" },
            month
        );
        if k > cur {
            break;
        }
        keys.push(k);
        mo += 1.0;
        if mo > 12.0 {
            mo = 1.0;
            y += 1.0;
        }
    }
    if keys.is_empty() {
        keys.push(cur.clone());
    }
    // A month only counts as "typical" when the bank sent all of it: not the one in progress, and not the
    // first one if the history starts part-way through it.
    let late_start = first.is_some_and(|f| js::str_to_number(part(f, 8, 10)) > 3.0);
    let months: Vec<Month> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| Month {
            key: k.clone(),
            partial: *k == cur || (i == 0 && late_start),
        })
        .collect();
    let whole: Vec<String> = months
        .iter()
        .filter(|m| !m.partial)
        .map(|m| m.key.clone())
        .collect();
    let past: Vec<String> = keys.iter().filter(|k| **k != cur).cloned().collect();
    let exact = !whole.is_empty();
    let from = if !whole.is_empty() {
        whole
    } else if !past.is_empty() {
        past
    } else {
        keys
    };
    let basis: Vec<String> = from[from.len().saturating_sub(3)..].to_vec();
    let mean = |list: &[f64]| {
        if list.is_empty() {
            0.0
        } else {
            list.iter().sum::<f64>() / list.len() as f64
        }
    };

    let list: Vec<CatSpend> = cats
        .into_values()
        .map(|mut c| {
            let vals: Vec<f64> = basis
                .iter()
                .map(|m| c.months.get(m).copied().unwrap_or(0.0))
                .collect();
            c.months.values_mut().for_each(|v| *v = round(*v));
            c.avg = round(mean(&vals));
            c.high = round(vals.iter().copied().fold(0.0, f64::max));
            c.now = round(c.months.get(&cur).copied().unwrap_or(0.0));
            c
        })
        .collect();
    income.values_mut().for_each(|v| *v = round(*v));
    let income_avg = round(mean(
        &basis
            .iter()
            .map(|m| income.get(m).copied().unwrap_or(0.0))
            .collect::<Vec<_>>(),
    ));
    let income_now = round(income.get(&cur).copied().unwrap_or(0.0));
    Spending {
        months,
        current: cur,
        basis,
        exact,
        cats: list,
        income: Income {
            months: income,
            avg: income_avg,
            now: income_now,
        },
    }
}

/// Checks a set of caps coming from the page or the assistant. caps: { code: dollars a month, or null to remove }.
/// In the answer `None` means "remove this cap".
pub fn clean(caps: Option<&Value>, categories: &[Category]) -> IndexMap<String, Option<f64>> {
    let mut out = IndexMap::new();
    let Some(caps) = caps.and_then(Value::as_object) else {
        return out;
    };
    for (code, raw) in caps.iter().take(500) {
        let Some(c) = categories.iter().find(|x| x.code == *code) else {
            continue;
        };
        if c.kind != "expense" {
            continue;
        }
        let gone = match raw {
            Value::Null => true,
            Value::String(s) => s.is_empty() || s == "0",
            Value::Number(n) => n.as_f64() == Some(0.0),
            _ => false,
        };
        if gone {
            out.insert(code.clone(), None);
            continue;
        }
        let v = round(js::number(Some(raw)));
        if v.is_finite() && v > 0.0 && v <= 1_000_000.0 {
            out.insert(code.clone(), Some(v));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(date: &'a str, amount: f64, cat: &'a str, kind: &'a str) -> Row<'a> {
        Row {
            date,
            amount,
            kind,
            cat,
            label: cat,
            emoji: "",
            group: "food",
        }
    }

    #[test]
    fn an_average_month_leaves_out_months_the_bank_only_sent_part_of() {
        let rows = [
            row("2026-09-13", -40.0, "G", "expense"),
            row("2026-10-02", -100.0, "G", "expense"),
            row("2026-10-20", 20.0, "G", "expense"),
            row("2026-11-05", -150.0, "G", "expense"),
            row("2026-12-03", -30.0, "G", "expense"),
            row("2026-11-09", -60.0, "R", "expense"),
            row("2026-10-15", 3000.0, "PAY", "income"),
            row("2026-11-15", 3200.0, "PAY", "income"),
            row("2026-11-16", -500.0, "MOVE", "transfer"),
        ];
        let sp = spending(&rows, "2026-12-20");
        let months: Vec<(&str, bool)> = sp
            .months
            .iter()
            .map(|m| (m.key.as_str(), m.partial))
            .collect();
        assert_eq!(
            months,
            [
                ("2026-09", true),
                ("2026-10", false),
                ("2026-11", false),
                ("2026-12", true)
            ]
        );
        assert_eq!(
            (sp.current.as_str(), sp.basis.clone(), sp.exact),
            (
                "2026-12",
                vec!["2026-10".to_string(), "2026-11".to_string()],
                true
            )
        );
        let g = sp.cats.iter().find(|c| c.code == "G").unwrap();
        let r = sp.cats.iter().find(|c| c.code == "R").unwrap();
        assert_eq!(
            g.months
                .iter()
                .map(|(k, v)| (k.as_str(), *v))
                .collect::<Vec<_>>(),
            [
                ("2026-09", 40.0),
                ("2026-10", 80.0),
                ("2026-11", 150.0),
                ("2026-12", 30.0)
            ]
        );
        assert_eq!((g.avg, g.high, g.now), (115.0, 150.0, 30.0));
        assert_eq!((r.avg, r.high, r.now), (30.0, 60.0, 0.0));
        assert_eq!((sp.income.avg, sp.cats.len()), (3100.0, 2));
        let empty = spending(&[], "2026-12-20");
        assert_eq!(
            empty.months,
            [Month {
                key: "2026-12".into(),
                partial: true
            }]
        );
    }

    #[test]
    fn the_last_two_months_are_whole_ones_where_there_are_two() {
        let last = |rows: &[Row<'_>]| -> Vec<(String, bool)> {
            spending(rows, "2026-12-20")
                .last(2)
                .into_iter()
                .map(|m| (m.key, m.partial))
                .collect()
        };
        let on = |date| row(date, -10.0, "G", "expense");
        let two = |a: (&str, bool), b: (&str, bool)| vec![(a.0.into(), a.1), (b.0.into(), b.1)];
        assert_eq!(
            last(&[on("2026-08-02"), on("2026-12-03")]),
            two(("2026-10", false), ("2026-11", false))
        );
        // Thirty days, which is what a bank sends first: neither month is whole, and both say so.
        assert_eq!(
            last(&[on("2026-11-20"), on("2026-12-03")]),
            two(("2026-11", true), ("2026-12", true))
        );
        assert_eq!(
            last(&[on("2026-11-01"), on("2026-12-03")]),
            two(("2026-11", false), ("2026-12", true))
        );
        assert_eq!(
            last(&[on("2026-12-03")]),
            vec![("2026-12".to_string(), true)]
        );
    }

    #[test]
    fn caps_are_kept_for_spending_categories_only() {
        let cats = crate::categories::build(None);
        let caps = serde_json::json!({ "FOOD_AND_DRINK_GROCERIES": 400, "FOOD_AND_DRINK_COFFEE": "25.50", "INCOME_WAGES": 100, "TRANSFER": 50, "NOPE": 5, "TRAVEL_FLIGHTS": -3, "MEDICAL_DENTAL_CARE": null, "GENERAL_SERVICES_INSURANCE": "0" });
        let out = clean(Some(&caps), cats.catalog());
        assert_eq!(
            out.into_iter().collect::<Vec<_>>(),
            [
                ("FOOD_AND_DRINK_GROCERIES".to_string(), Some(400.0)),
                ("FOOD_AND_DRINK_COFFEE".to_string(), Some(25.5)),
                ("MEDICAL_DENTAL_CARE".to_string(), None),
                ("GENERAL_SERVICES_INSURANCE".to_string(), None)
            ]
        );
        assert!(clean(Some(&serde_json::json!([1, 2])), cats.catalog()).is_empty());
        assert!(clean(None, cats.catalog()).is_empty());
    }
}
