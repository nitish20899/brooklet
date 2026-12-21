//! Rules of your own: "when the description contains this, file it under that". They are kept in
//! data/rules.json. A rule wins over the bank's category and over what the AI filed, and gives way to a
//! category you picked for one merchant or one transaction. When several rules match, the one with the
//! longest text wins: the most specific rule is the one you most likely meant. Between two with the same
//! text, the one for only money in, or only money out, wins over the one for both.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use crate::js;
use crate::jsre::re;

/// any money, only money in, only money out
pub const WHEN: [&str; 3] = ["any", "in", "out"];
pub const MAX: usize = 300;

static ID: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Za-z0-9_-]{1,40}$", ""));

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: String,
    pub text: String,
    pub when: String,
    pub category: String,
}

impl Rule {
    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "text": self.text, "when": self.when, "category": self.category })
    }
}

/// The words of a rule as typed: no control characters or angle brackets, tidy spaces, at most 80 long.
pub fn clean_text(v: Option<&Value>) -> String {
    js::tidy(v, 80)
}

/// The direction a rule applies to, with anything unknown read as "any".
pub fn direction(v: Option<&Value>) -> &'static str {
    v.and_then(Value::as_str)
        .and_then(|s| WHEN.iter().find(|w| **w == s))
        .copied()
        .unwrap_or("any")
}

/// Keeps only well-formed rules whose category still exists. known(code) says whether a category does.
pub fn clean(list: Option<&Value>, known: impl Fn(&str) -> bool) -> Vec<Rule> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for r in list
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
    {
        if !r.is_object() || out.len() >= MAX {
            continue;
        }
        let text = clean_text(js::get(r, "text"));
        let when = direction(js::get(r, "when"));
        let key = format!("{}|{when}", text.to_lowercase());
        let (Some(id), Some(category)) = (js::at(r, "id").as_str(), js::at(r, "category").as_str())
        else {
            continue;
        };
        if !ID.is_match(id) || js::len(&text) < 2 || !known(category) || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        out.push(Rule {
            id: id.to_string(),
            text,
            when: when.to_string(),
            category: category.to_string(),
        });
    }
    out
}

/// What a rule is tried against: what the bank wrote and the tidied merchant name, in small letters.
/// It is tidied the same way as a rule's text, so a rule typed as the description appears on the page
/// always finds it (a bank may send two spaces where the page shows one).
pub fn haystack(t: &Value) -> String {
    js::trim(&js::squash(&js::no_markup(&described(t)))).to_lowercase()
}

/// A transaction's description as the rules read it: the bank's own text, then the merchant's name.
pub fn described(t: &Value) -> String {
    [js::get(t, "text"), js::get(t, "name")]
        .into_iter()
        .filter(|v| js::truthy_opt(*v))
        .map(js::string)
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Finds the rule that files a transaction: the longest text that its description contains.
pub struct Matcher<'a> {
    list: Vec<(&'a Rule, String)>,
}

impl<'a> Matcher<'a> {
    pub fn new(rules: &'a [Rule]) -> Self {
        let mut list: Vec<(&Rule, String)> =
            rules.iter().map(|r| (r, r.text.to_lowercase())).collect();
        list.sort_by_key(|(rule, needle)| (std::cmp::Reverse(js::len(needle)), rule.when == "any"));
        Matcher { list }
    }

    /// The rule that files this transaction, or `None`.
    pub fn find(&self, t: &Value) -> Option<&'a Rule> {
        if self.list.is_empty() {
            return None;
        }
        let hay = haystack(t);
        let amount = js::number(js::get(t, "amount"));
        self.list
            .iter()
            .find(|(rule, needle)| {
                !(rule.when == "in" && js::not_above_zero(amount))
                    && !(rule.when == "out" && js::not_below_zero(amount))
                    && hay.contains(needle.as_str())
            })
            .map(|(rule, _)| *rule)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &str, text: &str, when: &str, category: &str) -> Value {
        json!({ "id": id, "text": text, "when": when, "category": category })
    }

    #[test]
    fn only_well_formed_rules_are_kept() {
        let list = json!([
            rule("r1", "  Corner   SHOP ", "out", "A"),
            rule("r2", "corner shop", "out", "A"),
            rule("r3", "corner shop", "sideways", "A"),
            rule("r4", "x", "any", "A"),
            rule("bad id", "coffee", "any", "A"),
            rule("r6", "coffee", "any", "GONE"),
            { "id": 7, "text": "tea", "category": "A" },
            null,
            "words"
        ]);
        let kept = clean(Some(&list), |code| code == "A");
        assert_eq!(
            kept.iter()
                .map(|r| (r.id.as_str(), r.text.as_str(), r.when.as_str()))
                .collect::<Vec<_>>(),
            [("r1", "Corner SHOP", "out"), ("r3", "corner shop", "any")]
        );
        assert!(clean(Some(&json!({})), |_| true).is_empty());
        assert!(clean(None, |_| true).is_empty());
    }

    #[test]
    fn the_longest_text_that_fits_wins_and_direction_counts() {
        let rules = clean(
            Some(&json!([
                rule("a", "shop", "any", "S"),
                rule("b", "corner shop", "out", "G"),
                rule("c", "corner shop 77", "in", "S")
            ])),
            |_| true,
        );
        let find = Matcher::new(&rules);
        let spent =
            json!({ "name": "Corner Shop 77", "text": "CORNER SHOP 77 PURCHASE", "amount": -12.5 });
        let paid = json!({ "name": "Corner Shop 77", "amount": 12.5 });
        let other = json!({ "name": "Tea Room", "amount": -3 });
        assert_eq!(find.find(&spent).map(|r| r.id.as_str()), Some("b"));
        assert_eq!(find.find(&paid).map(|r| r.id.as_str()), Some("c"));
        assert_eq!(find.find(&other), None);
        assert_eq!(
            described(&spent),
            "CORNER SHOP 77 PURCHASE / Corner Shop 77"
        );
        assert_eq!(Matcher::new(&[]).find(&spent), None);
    }

    #[test]
    fn a_description_is_tidied_like_a_rule_and_one_direction_beats_both() {
        let rules = clean(
            Some(&json!([
                rule("both", "card payment", "any", "S"),
                rule("out", "card payment", "out", "T")
            ])),
            |_| true,
        );
        let find = Matcher::new(&rules);
        // The bank sent two spaces and a stray tab; the rule was typed the way the page shows it.
        let sent = json!({ "name": "CARD  \tPAYMENT", "amount": -900 });
        let back = json!({ "name": "Card <Payment>", "amount": 20 });
        assert_eq!(haystack(&sent), "card payment");
        assert_eq!(find.find(&sent).map(|r| r.id.as_str()), Some("out"));
        assert_eq!(find.find(&back).map(|r| r.id.as_str()), Some("both"));
    }
}
