//! The groups and categories the chart shows, and how Plaid's personal finance categories map onto them.
//! These are the defaults: a person renames, regroups and adds categories in Settings > Categories, which
//! is kept in their own data folder and laid over these tables by `build`. Several codes may share one
//! label: they show as one category.

use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::js;
use crate::jsre::re;

pub struct Group {
    pub id: &'static str,
    pub label: &'static str,
    pub color: &'static str,
    pub side: &'static str,
}

/// (id, label, colour, which side of the chart)
const GROUP_TABLE: &[(&str, &str, &str, &str)] = &[
    ("income", "Income", "#00b894", "in"),
    ("housing", "Housing", "#257de0", "out"),
    ("financial", "Financial", "#55c2d8", "out"),
    ("food", "Food & Dining", "#f47230", "out"),
    ("shopping", "Shopping", "#ee7fac", "out"),
    ("bills", "Bills & Utilities", "#f2a600", "out"),
    ("travel", "Travel & Lifestyle", "#6a4ce2", "out"),
    ("transport", "Auto & Transport", "#008a17", "out"),
    ("health", "Health & Wellness", "#ec4647", "out"),
    ("gifts", "Gifts & Donations", "#c58be0", "out"),
    ("business", "Business", "#8c6239", "out"),
    ("other", "Other", "#8b93a1", "out"),
    ("transfer", "Transfers", "#8b93a1", "none"),
];

pub static GROUPS: LazyLock<Vec<Group>> = LazyLock::new(|| {
    GROUP_TABLE
        .iter()
        .map(|g| Group {
            id: g.0,
            label: g.1,
            color: g.2,
            side: g.3,
        })
        .collect()
});

pub fn group(id: &str) -> Option<&'static Group> {
    GROUPS.iter().find(|g| g.id == id)
}

/// The groups as the page reads them: { id: { label, color, side } }.
pub fn groups_json() -> Value {
    let mut out = Map::new();
    for g in GROUPS.iter() {
        out.insert(
            g.id.to_string(),
            json!({ "label": g.label, "color": g.color, "side": g.side }),
        );
    }
    Value::Object(out)
}

/// Plaid primary category -> default group and icon.
const PRIMARY: &[(&str, &str, &str)] = &[
    ("INCOME", "income", "💰"),
    ("TRANSFER_IN", "transfer", "🔁"),
    ("TRANSFER_OUT", "transfer", "🔁"),
    ("LOAN_PAYMENTS", "financial", "💰"),
    ("BANK_FEES", "financial", "🏦"),
    ("ENTERTAINMENT", "travel", "🎥"),
    ("FOOD_AND_DRINK", "food", "🍽"),
    ("GENERAL_MERCHANDISE", "shopping", "🛍"),
    ("HOME_IMPROVEMENT", "housing", "🔨"),
    ("MEDICAL", "health", "💊"),
    ("PERSONAL_CARE", "travel", "💇"),
    ("GENERAL_SERVICES", "other", "💲"),
    ("GOVERNMENT_AND_NON_PROFIT", "financial", "🗄"),
    ("TRANSPORTATION", "transport", "🚗"),
    ("TRAVEL", "travel", "✈️"),
    ("RENT_AND_UTILITIES", "bills", "💡"),
];

/// One row of the table below: code, label, icon, and a group or kind where it differs from the primary's.
type Detailed = (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
);

/// Category code -> label, icon and, where it differs from the primary, group or kind.
/// kind 'transfer' keeps money that only moves between your own accounts out of the chart.
/// Most codes are Plaid's detailed categories; a few (rental income, charging, subscriptions…) are this app's own.
const DETAILED: &[Detailed] = &[
    ("INCOME_WAGES", "Paychecks", "💵", None, None),
    ("INCOME_RENTAL_INCOME", "Rental Income", "🏘", None, None),
    ("INCOME_OTHER_INCOME", "Other Income", "💰", None, None),
    ("INCOME_INTEREST_EARNED", "Interest", "💸", None, None),
    (
        "INCOME_DIVIDENDS",
        "Dividends & Capital Gains",
        "📈",
        None,
        None,
    ),
    ("INCOME_RETIREMENT_PENSION", "Pension", "🏖️", None, None),
    ("INCOME_TAX_REFUND", "Tax Refund", "🧾", None, None),
    ("INCOME_UNEMPLOYMENT", "Unemployment", "📄", None, None),
    ("TRANSFER_IN_ACCOUNT_TRANSFER", "Transfer", "🔁", None, None),
    (
        "TRANSFER_OUT_ACCOUNT_TRANSFER",
        "Transfer",
        "🔁",
        None,
        None,
    ),
    (
        "LOAN_PAYMENTS_CREDIT_CARD_PAYMENT",
        "Credit Card Payment",
        "💳",
        Some("transfer"),
        Some("transfer"),
    ),
    (
        "LOAN_PAYMENTS_MORTGAGE_PAYMENT",
        "Mortgage",
        "🏠",
        Some("housing"),
        None,
    ),
    (
        "RENT_AND_UTILITIES_RENT",
        "Rent",
        "🏠",
        Some("housing"),
        None,
    ),
    (
        "HOME_IMPROVEMENT_HARDWARE",
        "Home Improvement",
        "🔨",
        None,
        None,
    ),
    (
        "HOME_IMPROVEMENT_FURNITURE",
        "Furniture & Housewares",
        "🛋",
        Some("shopping"),
        None,
    ),
    (
        "LOAN_PAYMENTS_PERSONAL_LOAN_PAYMENT",
        "Loan Repayment",
        "💰",
        None,
        None,
    ),
    (
        "LOAN_PAYMENTS_OTHER_PAYMENT",
        "Loan Repayment",
        "💰",
        None,
        None,
    ),
    (
        "LOAN_PAYMENTS_STUDENT_LOAN_PAYMENT",
        "Student Loans",
        "🎓",
        Some("other"),
        None,
    ),
    (
        "LOAN_PAYMENTS_CAR_PAYMENT",
        "Auto Payment",
        "🚗",
        Some("transport"),
        None,
    ),
    (
        "GOVERNMENT_AND_NON_PROFIT_TAX_PAYMENT",
        "Taxes",
        "🏛️",
        None,
        None,
    ),
    (
        "GENERAL_SERVICES_INSURANCE",
        "Insurance",
        "☂️",
        Some("financial"),
        None,
    ),
    (
        "GENERAL_SERVICES_ACCOUNTING_AND_FINANCIAL_PLANNING",
        "Financial & Legal Services",
        "🗄",
        Some("financial"),
        None,
    ),
    (
        "GOVERNMENT_AND_NON_PROFIT_GOVERNMENT_DEPARTMENTS_AND_AGENCIES",
        "Financial & Legal Services",
        "🗄",
        Some("financial"),
        None,
    ),
    (
        "BANK_FEES_OTHER_BANK_FEES",
        "Financial Fees",
        "🏦",
        None,
        None,
    ),
    ("BANK_FEES_ATM_FEES", "Financial Fees", "🏦", None, None),
    (
        "BANK_FEES_OVERDRAFT_FEES",
        "Financial Fees",
        "🏦",
        None,
        None,
    ),
    (
        "BANK_FEES_FOREIGN_TRANSACTION_FEES",
        "Financial Fees",
        "🏦",
        None,
        None,
    ),
    (
        "BANK_FEES_INTEREST_CHARGE",
        "Financial Fees",
        "🏦",
        None,
        None,
    ),
    (
        "TRANSFER_OUT_WITHDRAWAL",
        "Cash & ATM",
        "🏧",
        Some("financial"),
        Some("expense"),
    ),
    ("FOOD_AND_DRINK_GROCERIES", "Groceries", "🍏", None, None),
    (
        "FOOD_AND_DRINK_RESTAURANT",
        "Restaurants & Bars",
        "🍽",
        None,
        None,
    ),
    (
        "FOOD_AND_DRINK_FAST_FOOD",
        "Restaurants & Bars",
        "🍽",
        None,
        None,
    ),
    (
        "FOOD_AND_DRINK_BEER_WINE_AND_LIQUOR",
        "Restaurants & Bars",
        "🍽",
        None,
        None,
    ),
    ("FOOD_AND_DRINK_COFFEE", "Coffee Shops", "☕️", None, None),
    (
        "GENERAL_MERCHANDISE_OTHER_GENERAL_MERCHANDISE",
        "Shopping",
        "🛍",
        None,
        None,
    ),
    (
        "GENERAL_MERCHANDISE_ONLINE_MARKETPLACES",
        "Shopping",
        "🛍",
        None,
        None,
    ),
    (
        "GENERAL_MERCHANDISE_SUPERSTORES",
        "Shopping",
        "🛍",
        None,
        None,
    ),
    (
        "GENERAL_MERCHANDISE_DISCOUNT_STORES",
        "Shopping",
        "🛍",
        None,
        None,
    ),
    (
        "GENERAL_MERCHANDISE_DEPARTMENT_STORES",
        "Shopping",
        "🛍",
        None,
        None,
    ),
    (
        "GENERAL_MERCHANDISE_CLOTHING_AND_ACCESSORIES",
        "Clothing",
        "👕",
        None,
        None,
    ),
    (
        "GENERAL_MERCHANDISE_ELECTRONICS",
        "Electronics",
        "🖥",
        None,
        None,
    ),
    (
        "GENERAL_MERCHANDISE_PET_SUPPLIES",
        "Pets",
        "🐶",
        Some("travel"),
        None,
    ),
    (
        "RENT_AND_UTILITIES_GAS_AND_ELECTRICITY",
        "Gas & Electric",
        "⚡️",
        None,
        None,
    ),
    (
        "RENT_AND_UTILITIES_INTERNET_AND_CABLE",
        "Internet & Cable",
        "🌐",
        None,
        None,
    ),
    ("RENT_AND_UTILITIES_TELEPHONE", "Phone", "📱", None, None),
    ("RENT_AND_UTILITIES_WATER", "Water", "💧", None, None),
    (
        "RENT_AND_UTILITIES_SEWAGE_AND_WASTE_MANAGEMENT",
        "Garbage",
        "🗑",
        None,
        None,
    ),
    (
        "TRANSPORTATION_EV_CHARGING",
        "EV Charging",
        "🔌",
        None,
        None,
    ),
    (
        "ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS",
        "Entertainment & Recreation",
        "🎥",
        None,
        None,
    ),
    (
        "ENTERTAINMENT_TV_AND_MOVIES",
        "Entertainment & Recreation",
        "🎥",
        None,
        None,
    ),
    (
        "ENTERTAINMENT_MUSIC_AND_AUDIO",
        "Entertainment & Recreation",
        "🎥",
        None,
        None,
    ),
    (
        "ENTERTAINMENT_VIDEO_GAMES",
        "Entertainment & Recreation",
        "🎥",
        None,
        None,
    ),
    (
        "ENTERTAINMENT_OTHER_ENTERTAINMENT",
        "Entertainment & Recreation",
        "🎥",
        None,
        None,
    ),
    ("TRAVEL_FLIGHTS", "Travel & Vacation", "✈️", None, None),
    ("TRAVEL_LODGING", "Travel & Vacation", "✈️", None, None),
    ("TRAVEL_RENTAL_CARS", "Travel & Vacation", "✈️", None, None),
    ("TRAVEL_OTHER_TRAVEL", "Travel & Vacation", "✈️", None, None),
    (
        "PERSONAL_CARE_HAIR_AND_BEAUTY",
        "Personal",
        "💇",
        None,
        None,
    ),
    (
        "TRANSPORTATION_PUBLIC_TRANSIT",
        "Public Transit",
        "🚃",
        None,
        None,
    ),
    (
        "TRANSPORTATION_TAXIS_AND_RIDE_SHARES",
        "Taxi & Ride Shares",
        "🚕",
        None,
        None,
    ),
    ("TRANSPORTATION_GAS", "Gas", "⛽️", None, None),
    (
        "TRANSPORTATION_PARKING",
        "Parking & Tolls",
        "🏢",
        None,
        None,
    ),
    ("TRANSPORTATION_TOLLS", "Parking & Tolls", "🏢", None, None),
    (
        "GENERAL_SERVICES_AUTOMOTIVE",
        "Auto Maintenance",
        "🔧",
        Some("transport"),
        None,
    ),
    ("MEDICAL_OTHER_MEDICAL", "Medical", "💊", None, None),
    (
        "MEDICAL_PHARMACIES_AND_SUPPLEMENTS",
        "Medical",
        "💊",
        None,
        None,
    ),
    ("MEDICAL_EYE_CARE", "Medical", "💊", None, None),
    ("MEDICAL_PRIMARY_CARE", "Medical", "💊", None, None),
    (
        "MEDICAL_VETERINARY_SERVICES",
        "Pets",
        "🐶",
        Some("travel"),
        None,
    ),
    ("MEDICAL_DENTAL_CARE", "Dentist", "🦷", None, None),
    (
        "PERSONAL_CARE_GYMS_AND_FITNESS_CENTERS",
        "Fitness",
        "💪",
        Some("health"),
        None,
    ),
    (
        "GENERAL_MERCHANDISE_GIFTS_AND_NOVELTIES",
        "Gifts",
        "🎁",
        Some("gifts"),
        None,
    ),
    (
        "GOVERNMENT_AND_NON_PROFIT_DONATIONS",
        "Charity",
        "🎗",
        Some("gifts"),
        None,
    ),
    (
        "GENERAL_SERVICES_BUSINESS_UTILITIES",
        "Business Utilities & Communication",
        "📞",
        Some("business"),
        None,
    ),
    (
        "GENERAL_MERCHANDISE_DIGITAL_PURCHASES",
        "Subscriptions",
        "🔔",
        Some("bills"),
        None,
    ),
    (
        "GENERAL_MERCHANDISE_TOBACCO_AND_VAPE",
        "Tobacco & Vape",
        "🚬",
        Some("shopping"),
        None,
    ),
    (
        "GENERAL_SERVICES_OTHER_GENERAL_SERVICES",
        "Miscellaneous",
        "💲",
        None,
        None,
    ),
    (
        "GENERAL_SERVICES_POSTAGE_AND_SHIPPING",
        "Miscellaneous",
        "💲",
        None,
        None,
    ),
    ("GENERAL_SERVICES_EDUCATION", "Education", "🎓", None, None),
];

pub const UNCATEGORIZED: &str = "UNCATEGORIZED";
static ADDED_CODE: LazyLock<Regex> = LazyLock::new(|| re(r"^X_[A-Z0-9]{1,40}$", ""));
static TRANSFER_ACCOUNT: LazyLock<Regex> = LazyLock::new(|| re(r"^TRANSFER_(IN|OUT)_ACCOUNT", ""));
static CONTROL: LazyLock<Regex> = LazyLock::new(|| re(r"[\u0000-\u001f<>]", ""));

fn primary(code: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    PRIMARY.iter().find(|p| p.0 == code)
}

fn detailed(code: &str) -> Option<&'static Detailed> {
    DETAILED.iter().find(|d| d.0 == code)
}

/// Is this one of the bank's own category codes?
pub fn is_built_in(code: &str) -> bool {
    detailed(code).is_some()
}

pub fn is_added_code(code: &str) -> bool {
    ADDED_CODE.is_match(code)
}

fn primary_of(code: &str) -> Option<&'static str> {
    // The longest primary the code starts with, so TRANSFER_OUT_… is not taken for something shorter.
    let mut best: Option<&'static str> = None;
    for p in PRIMARY {
        if code.starts_with(&format!("{}_", p.0)) && best.is_none_or(|b| p.0.len() > b.len()) {
            best = Some(p.0);
        }
    }
    best
}

fn title_from(code: &str, primary: &str) -> String {
    let rest = code.strip_prefix(&format!("{primary}_")).unwrap_or(code);
    rest.to_lowercase()
        .split('_')
        .map(|w| {
            if w == "and" {
                "&".to_string()
            } else {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A label or an icon as typed: no control characters or angle brackets, tidy spaces, a sensible length.
fn text(v: Option<&Value>, max: usize) -> String {
    let s = js::string_or_blank(v);
    let s = CONTROL.replace_all(&s, "");
    js::cut(js::trim(&js::squash(&s)), max).to_string()
}

fn spend_group(g: Option<&Value>) -> Option<&str> {
    g.and_then(Value::as_str)
        .filter(|g| *g != "transfer" && group(g).is_some())
}

/// What a person changed about a built-in category.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edit {
    pub label: Option<String>,
    pub emoji: Option<String>,
    pub group: Option<String>,
}

impl Edit {
    fn is_empty(&self) -> bool {
        self.label.is_none() && self.emoji.is_none() && self.group.is_none()
    }

    /// Lays `over` on top of this one, as the later of two changes.
    pub fn with(&self, over: &Edit) -> Edit {
        Edit {
            label: over.label.clone().or_else(|| self.label.clone()),
            emoji: over.emoji.clone().or_else(|| self.emoji.clone()),
            group: over.group.clone().or_else(|| self.group.clone()),
        }
    }
}

/// A category of a person's own.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub label: String,
    pub emoji: String,
    pub group: String,
    pub kind: String,
}

impl Added {
    pub fn to_json(&self) -> Value {
        json!({ "label": self.label, "emoji": self.emoji, "group": self.group, "kind": self.kind })
    }
}

/// A person's own changes: { edits: { CODE: { label, emoji, group } }, added: { X_CODE: { label, emoji, group, kind } } }.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Custom {
    pub edits: IndexMap<String, Edit>,
    pub added: IndexMap<String, Added>,
}

impl Custom {
    pub fn to_json(&self) -> Value {
        let mut edits = Map::new();
        for (code, e) in &self.edits {
            let mut kept = Map::new();
            if let Some(v) = &e.label {
                kept.insert("label".into(), json!(v));
            }
            if let Some(v) = &e.emoji {
                kept.insert("emoji".into(), json!(v));
            }
            if let Some(v) = &e.group {
                kept.insert("group".into(), json!(v));
            }
            edits.insert(code.clone(), Value::Object(kept));
        }
        let mut added = Map::new();
        for (code, a) in &self.added {
            added.insert(code.clone(), a.to_json());
        }
        json!({ "edits": edits, "added": added })
    }
}

/// One change to a built-in category, checked: only what is usable is kept.
pub fn clean_edit(e: &Value) -> Edit {
    let mut kept = Edit::default();
    if !e.is_object() {
        return kept;
    }
    let label = text(js::get(e, "label"), 40);
    if !label.is_empty() {
        kept.label = Some(label);
    }
    let emoji = text(js::get(e, "emoji"), 8);
    if !emoji.is_empty() {
        kept.emoji = Some(emoji);
    }
    if let Some(g) = spend_group(js::get(e, "group")) {
        kept.group = Some(g.to_string());
    }
    kept
}

/// One category of a person's own, checked. `None` when it has no name or no group.
pub fn clean_added(a: &Value) -> Option<Added> {
    if !a.is_object() {
        return None;
    }
    let label = text(js::get(a, "label"), 40);
    let group = spend_group(js::get(a, "group"))?;
    if label.is_empty() {
        return None;
    }
    let emoji = text(js::get(a, "emoji"), 8);
    Some(Added {
        label,
        emoji: if emoji.is_empty() {
            "🏷".to_string()
        } else {
            emoji
        },
        group: group.to_string(),
        kind: if group == "income" {
            "income"
        } else {
            "expense"
        }
        .to_string(),
    })
}

/// Checks what a person changed in Settings > Categories before it is saved or used.
/// edits lay a new name, icon or group over a built-in category; added are categories of their own.
pub fn clean_custom(custom: Option<&Value>) -> Custom {
    let mut out = Custom::default();
    let Some(custom) = custom.filter(|c| c.is_object()) else {
        return out;
    };
    if let Some(edits) = js::at(custom, "edits").as_object() {
        for (code, e) in edits.iter().take(400) {
            if detailed(code).is_none() {
                continue;
            }
            let kept = clean_edit(e);
            if !kept.is_empty() {
                out.edits.insert(code.clone(), kept);
            }
        }
    }
    if let Some(added) = js::at(custom, "added").as_object() {
        for (code, a) in added.iter().take(200) {
            if !is_added_code(code) {
                continue;
            }
            if let Some(one) = clean_added(a) {
                out.added.insert(code.clone(), one);
            }
        }
    }
    out
}

/// What a transaction shows as: which side of the chart, which group, and the category itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub kind: String,
    pub group: String,
    pub cat: String,
    pub label: String,
    pub emoji: String,
}

/// One entry of the list of categories the pickers, the budgets and Settings show.
#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub code: String,
    pub label: String,
    pub emoji: String,
    pub group: String,
    pub kind: String,
    pub edited: bool,
    pub added: bool,
    pub fixed: bool,
}

impl Category {
    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("code".into(), json!(self.code));
        o.insert("label".into(), json!(self.label));
        o.insert("emoji".into(), json!(self.emoji));
        o.insert("group".into(), json!(self.group));
        o.insert("kind".into(), json!(self.kind));
        if self.edited {
            o.insert("edited".into(), json!(true));
        }
        if self.added {
            o.insert("added".into(), json!(true));
        }
        if self.fixed {
            o.insert("fixed".into(), json!(true));
        }
        Value::Object(o)
    }
}

/// The categories as one person sees them: the defaults above with their own changes laid over.
#[derive(Debug, Clone)]
pub struct Categories {
    pub custom: Custom,
    // Codes that share a label show as one category: the first code listed stands for all of them.
    shared: IndexMap<String, String>,
    members: IndexMap<String, Vec<String>>,
    catalog: Vec<Category>,
}

fn uncategorized() -> Class {
    Class {
        kind: "expense".into(),
        group: "other".into(),
        cat: UNCATEGORIZED.into(),
        label: "Uncategorized".into(),
        emoji: "❓".into(),
    }
}

pub fn build(custom: Option<&Value>) -> Categories {
    let mut built = Categories {
        custom: clean_custom(custom),
        shared: IndexMap::new(),
        members: IndexMap::new(),
        catalog: Vec::new(),
    };
    for d in DETAILED {
        let Some(c) = built.describe(Some(d.0), None) else {
            continue;
        };
        let key = format!("{}|{}|{}", c.kind, c.group, c.label);
        let first = built
            .shared
            .entry(key)
            .or_insert_with(|| d.0.to_string())
            .clone();
        built
            .members
            .entry(first)
            .or_default()
            .push(d.0.to_string());
    }
    built.catalog = built.make_catalog();
    built
}

impl Categories {
    fn describe(&self, code: Option<&str>, prim: Option<&str>) -> Option<Class> {
        if let Some(a) = code.and_then(|c| self.custom.added.get(c)) {
            return Some(Class {
                kind: a.kind.clone(),
                group: a.group.clone(),
                cat: code.unwrap_or_default().to_string(),
                label: a.label.clone(),
                emoji: a.emoji.clone(),
            });
        }
        let code = code.filter(|c| !c.is_empty())?;
        let prim = prim
            .filter(|p| primary(p).is_some())
            .or_else(|| primary_of(code))?;
        let p = primary(prim)?;
        let d = detailed(code);
        let e = self.custom.edits.get(code);
        let group = e
            .and_then(|e| e.group.clone())
            .or_else(|| d.and_then(|d| d.3.map(str::to_string)))
            .unwrap_or_else(|| p.1.to_string());
        // Moving a category into or out of the Income group changes which side of the chart it is on.
        let kind = d.and_then(|d| d.4).unwrap_or(if group == "transfer" {
            "transfer"
        } else if group == "income" {
            "income"
        } else {
            "expense"
        });
        let named = e
            .and_then(|e| e.label.clone())
            .or_else(|| d.map(|d| d.1.to_string()));
        let label = match named {
            Some(l) => l,
            None => {
                let l = title_from(code, prim);
                if l.starts_with("Other ") {
                    format!("{} (other)", group_label(&group))
                } else {
                    l
                }
            }
        };
        let emoji = e
            .and_then(|e| e.emoji.clone())
            .or_else(|| d.map(|d| d.2.to_string()))
            .unwrap_or_else(|| p.2.to_string());
        Some(Class {
            kind: kind.to_string(),
            group,
            cat: code.to_string(),
            label,
            emoji,
        })
    }

    /// amount: positive = money in, negative = money out.
    pub fn classify(&self, code: Option<&str>, prim: Option<&str>, amount: f64) -> Class {
        match self.describe(code, prim) {
            None => {
                // No category from the bank: money in counts as other income, money out as uncategorized spending.
                if amount > 0.0 {
                    self.classify(Some("INCOME_OTHER_INCOME"), None, 1.0)
                } else {
                    uncategorized()
                }
            }
            Some(mut c) => {
                if let Some(first) = self
                    .shared
                    .get(&format!("{}|{}|{}", c.kind, c.group, c.label))
                {
                    c.cat = first.clone();
                }
                c
            }
        }
    }

    /// A category chosen by a rule, by the AI or by the person, rather than sent by Plaid. Two codes are not
    /// Plaid's: TRANSFER (money between your own accounts, either direction) and UNCATEGORIZED.
    pub fn resolve(&self, code: Option<&str>, amount: f64) -> Class {
        match code {
            Some("TRANSFER") => Class {
                kind: "transfer".into(),
                group: "transfer".into(),
                cat: "TRANSFER".into(),
                label: "Transfer".into(),
                emoji: "🔁".into(),
            },
            Some(UNCATEGORIZED) => uncategorized(),
            None | Some("") => self.classify(None, None, amount),
            code => self.classify(code, None, amount),
        }
    }

    /// Every category the app can show, for the pickers, the budgets and Settings.
    pub fn catalog(&self) -> &[Category] {
        &self.catalog
    }

    fn make_catalog(&self) -> Vec<Category> {
        let mut list: Vec<Category> = Vec::new();
        for d in DETAILED.iter().filter(|d| !TRANSFER_ACCOUNT.is_match(d.0)) {
            let c = self.classify(Some(d.0), None, -1.0);
            if list.iter().any(|o| o.code == c.cat) {
                continue;
            }
            list.push(Category {
                code: c.cat,
                label: c.label,
                emoji: c.emoji,
                group: c.group,
                kind: c.kind,
                edited: false,
                added: false,
                fixed: false,
            });
        }
        for c in &mut list {
            if self
                .members
                .get(&c.code)
                .is_some_and(|m| m.iter().any(|code| self.custom.edits.contains_key(code)))
            {
                c.edited = true;
            }
        }
        for (code, a) in &self.custom.added {
            list.push(Category {
                code: code.clone(),
                label: a.label.clone(),
                emoji: a.emoji.clone(),
                group: a.group.clone(),
                kind: a.kind.clone(),
                edited: false,
                added: true,
                fixed: false,
            });
        }
        list.push(Category {
            code: "TRANSFER".into(),
            label: "Transfer".into(),
            emoji: "🔁".into(),
            group: "transfer".into(),
            kind: "transfer".into(),
            edited: false,
            added: false,
            fixed: true,
        });
        list.push(Category {
            code: UNCATEGORIZED.into(),
            label: "Uncategorized".into(),
            emoji: "❓".into(),
            group: "other".into(),
            kind: "expense".into(),
            edited: false,
            added: false,
            fixed: true,
        });
        list
    }

    /// Every code that shows as the same category as this one, so a rename covers all of them.
    pub fn same_as(&self, code: &str) -> Vec<String> {
        match self.members.get(code) {
            Some(m) => m.clone(),
            None if detailed(code).is_some() => vec![code.to_string()],
            None => Vec::new(),
        }
    }
}

fn group_label(id: &str) -> &str {
    group(id).map_or(id, |g| g.label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_show_each_shared_label_once() {
        let cats = build(None);
        let list = cats.catalog();
        assert!(list.len() > 40);
        assert_eq!(
            list.iter()
                .filter(|c| c.label == "Restaurants & Bars")
                .count(),
            1
        );
        assert!(list.iter().all(|c| group(&c.group).is_some()));
        assert_eq!(list[list.len() - 2].code, "TRANSFER");
        assert_eq!(list[list.len() - 1].code, UNCATEGORIZED);
        assert!(
            !list
                .iter()
                .any(|c| c.code.starts_with("TRANSFER_IN_ACCOUNT"))
        );
        // Fast food shows as the restaurant category, the first code with that label.
        let fast = cats.classify(Some("FOOD_AND_DRINK_FAST_FOOD"), None, -5.0);
        assert_eq!(
            (fast.cat.as_str(), fast.label.as_str(), fast.group.as_str()),
            ("FOOD_AND_DRINK_RESTAURANT", "Restaurants & Bars", "food")
        );
        assert_eq!(cats.same_as("FOOD_AND_DRINK_RESTAURANT").len(), 3);
    }

    #[test]
    fn codes_the_tables_do_not_list_are_named_from_the_code() {
        let cats = build(None);
        let c = cats.classify(Some("FOOD_AND_DRINK_VENDING_MACHINES"), None, -2.0);
        assert_eq!(
            (c.label.as_str(), c.group.as_str(), c.emoji.as_str()),
            ("Vending Machines", "food", "🍽")
        );
        let other = cats.classify(Some("TRAVEL_OTHER_SOMETHING"), None, -2.0);
        assert_eq!(other.label, "Travel & Lifestyle (other)");
        let and = cats.classify(Some("MEDICAL_NURSING_AND_CARE"), None, -2.0);
        assert_eq!(and.label, "Nursing & Care");
        assert_eq!(cats.classify(None, None, 10.0).label, "Other Income");
        assert_eq!(cats.classify(None, None, -10.0).cat, UNCATEGORIZED);
        assert_eq!(cats.resolve(Some("TRANSFER"), -1.0).kind, "transfer");
        assert_eq!(
            cats.classify(Some("LOAN_PAYMENTS_CREDIT_CARD_PAYMENT"), None, -1.0)
                .kind,
            "transfer"
        );
        assert_eq!(
            cats.classify(Some("TRANSFER_OUT_WITHDRAWAL"), None, -1.0)
                .kind,
            "expense"
        );
    }

    #[test]
    fn a_persons_own_changes_are_checked_and_laid_over() {
        let custom = json!({
            "edits": { "FOOD_AND_DRINK_RESTAURANT": { "label": "  Eating <b>out</b> ", "emoji": "🍜", "group": "transfer" }, "NOPE": { "label": "x" }, "TRAVEL_FLIGHTS": {} },
            "added": { "X_AB12": { "label": "Hobbies", "group": "travel" }, "bad": { "label": "x", "group": "travel" }, "X_CD34": { "label": "", "group": "travel" }, "X_EF56": { "label": "Side work", "emoji": "💼", "group": "income" } }
        });
        let cats = build(Some(&custom));
        assert_eq!(cats.custom.edits.len(), 1);
        assert_eq!(
            cats.custom.edits["FOOD_AND_DRINK_RESTAURANT"],
            Edit {
                label: Some("Eating bout/b".into()),
                emoji: Some("🍜".into()),
                group: None
            }
        );
        assert_eq!(
            cats.custom.added.keys().collect::<Vec<_>>(),
            ["X_AB12", "X_EF56"]
        );
        assert_eq!(cats.custom.added["X_AB12"].emoji, "🏷");
        assert_eq!(cats.custom.added["X_EF56"].kind, "income");
        let eat = cats
            .catalog()
            .iter()
            .find(|c| c.code == "FOOD_AND_DRINK_RESTAURANT")
            .unwrap();
        assert!(eat.edited);
        assert_eq!(cats.resolve(Some("X_AB12"), -1.0).label, "Hobbies");
        assert_eq!(
            cats.custom.to_json()["added"]["X_AB12"],
            json!({ "label": "Hobbies", "emoji": "🏷", "group": "travel", "kind": "expense" })
        );
    }
}
