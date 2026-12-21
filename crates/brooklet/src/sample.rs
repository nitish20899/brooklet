//! Made-up transactions for trying the app without a bank: the last four months up to today, for an
//! invented household. Every merchant here is fictional. They are stored like any other account, so
//! categories, budgets and the assistant all work on them, and removing the sample account removes them.

use chrono::{Datelike, NaiveDate};
use serde_json::{Value, json};

use crate::js;

/// (day, name, category, amount (+ in / - out), account, how much it varies month to month (0 = a fixed bill))
const MONTH: &[(u32, &str, &str, f64, &str, f64)] = &[
    (
        1,
        "Maple Court Apartments",
        "RENT_AND_UTILITIES_RENT",
        -1850.0,
        "chq",
        0.0,
    ),
    (
        1,
        "Payroll - Northwind Studio",
        "INCOME_WAGES",
        2640.0,
        "chq",
        0.0,
    ),
    (
        2,
        "Greenleaf Market",
        "FOOD_AND_DRINK_GROCERIES",
        -86.4,
        "cc",
        0.2,
    ),
    (
        3,
        "Corner Coffee Co",
        "FOOD_AND_DRINK_COFFEE",
        -4.85,
        "cc",
        0.25,
    ),
    (
        3,
        "City Transit Monthly Pass",
        "TRANSPORTATION_PUBLIC_TRANSIT",
        -118.0,
        "cc",
        0.0,
    ),
    (
        5,
        "Streamly",
        "ENTERTAINMENT_TV_AND_MOVIES",
        -17.99,
        "cc",
        0.0,
    ),
    (
        6,
        "Greenleaf Market",
        "FOOD_AND_DRINK_GROCERIES",
        -54.15,
        "cc",
        0.25,
    ),
    (
        7,
        "Hail Ride",
        "TRANSPORTATION_TAXIS_AND_RIDE_SHARES",
        -18.6,
        "cc",
        0.4,
    ),
    (
        8,
        "Noodle House",
        "FOOD_AND_DRINK_RESTAURANT",
        -31.4,
        "cc",
        0.35,
    ),
    (
        9,
        "Corner Coffee Co",
        "FOOD_AND_DRINK_COFFEE",
        -5.4,
        "cc",
        0.25,
    ),
    (
        10,
        "Brightline Mobile",
        "RENT_AND_UTILITIES_TELEPHONE",
        -55.0,
        "chq",
        0.0,
    ),
    (
        11,
        "Tunewave Music",
        "ENTERTAINMENT_MUSIC_AND_AUDIO",
        -10.99,
        "cc",
        0.0,
    ),
    (
        12,
        "Harbor Online Store",
        "GENERAL_MERCHANDISE_ONLINE_MARKETPLACES",
        -47.8,
        "cc",
        0.6,
    ),
    (
        13,
        "Fibernest Internet",
        "RENT_AND_UTILITIES_INTERNET_AND_CABLE",
        -69.95,
        "chq",
        0.0,
    ),
    (
        14,
        "Farmstand Grocers",
        "FOOD_AND_DRINK_GROCERIES",
        -72.3,
        "cc",
        0.25,
    ),
    (
        15,
        "Payroll - Northwind Studio",
        "INCOME_WAGES",
        2640.0,
        "chq",
        0.0,
    ),
    (
        15,
        "Peak Fitness Club",
        "PERSONAL_CARE_GYMS_AND_FITNESS_CENTERS",
        -39.0,
        "cc",
        0.0,
    ),
    (
        16,
        "Corner Coffee Co",
        "FOOD_AND_DRINK_COFFEE",
        -6.1,
        "cc",
        0.25,
    ),
    (
        16,
        "Starlight Cinema",
        "ENTERTAINMENT_TV_AND_MOVIES",
        -27.5,
        "cc",
        0.3,
    ),
    (
        18,
        "Riverside Power & Light",
        "RENT_AND_UTILITIES_GAS_AND_ELECTRICITY",
        -61.2,
        "chq",
        0.2,
    ),
    (
        19,
        "Juniper & Thread",
        "GENERAL_MERCHANDISE_CLOTHING_AND_ACCESSORIES",
        -64.9,
        "cc",
        0.7,
    ),
    (
        20,
        "Tandoor Kitchen",
        "FOOD_AND_DRINK_RESTAURANT",
        -42.75,
        "cc",
        0.35,
    ),
    (
        21,
        "Greenleaf Market",
        "FOOD_AND_DRINK_GROCERIES",
        -91.05,
        "cc",
        0.2,
    ),
    (
        22,
        "Card payment",
        "LOAN_PAYMENTS_CREDIT_CARD_PAYMENT",
        -820.0,
        "chq",
        0.1,
    ),
    (
        22,
        "Card payment received",
        "LOAN_PAYMENTS_CREDIT_CARD_PAYMENT",
        820.0,
        "cc",
        0.1,
    ),
    (
        23,
        "Hail Ride",
        "TRANSPORTATION_TAXIS_AND_RIDE_SHARES",
        -22.15,
        "cc",
        0.4,
    ),
    (
        24,
        "Wellspring Pharmacy",
        "MEDICAL_PHARMACIES_AND_SUPPLEMENTS",
        -23.6,
        "cc",
        0.5,
    ),
    (
        25,
        "Farmstand Grocers",
        "FOOD_AND_DRINK_GROCERIES",
        -48.9,
        "cc",
        0.25,
    ),
    (
        26,
        "Quick Bite Burgers",
        "FOOD_AND_DRINK_FAST_FOOD",
        -14.75,
        "cc",
        0.3,
    ),
    (27, "Summit Fuel", "TRANSPORTATION_GAS", -52.1, "cc", 0.25),
    (
        28,
        "Interest earned",
        "INCOME_INTEREST_EARNED",
        9.84,
        "chq",
        0.15,
    ),
    (
        28,
        "Cloudbox Storage",
        "GENERAL_MERCHANDISE_DIGITAL_PURCHASES",
        -3.99,
        "cc",
        0.0,
    ),
];

/// Things that happen once: (months ago, day, name, category, amount, account)
const ONCE: &[(i32, u32, &str, &str, f64, &str)] = &[
    (
        3,
        12,
        "Freelance design invoice",
        "INCOME_OTHER_INCOME",
        640.0,
        "chq",
    ),
    (
        3,
        17,
        "Brightside Dental",
        "MEDICAL_DENTAL_CARE",
        -185.0,
        "cc",
    ),
    (2, 9, "Skyway Airlines", "TRAVEL_FLIGHTS", -412.6, "cc"),
    (2, 20, "Harbourview Hotel", "TRAVEL_LODGING", -268.0, "cc"),
    (
        1,
        6,
        "Freelance design invoice",
        "INCOME_OTHER_INCOME",
        480.0,
        "chq",
    ),
    (
        1,
        18,
        "Voltmart Electronics",
        "GENERAL_MERCHANDISE_ELECTRONICS",
        -229.99,
        "cc",
    ),
    (
        1,
        24,
        "Birthday gift - Paper Lantern Shop",
        "GENERAL_MERCHANDISE_GIFTS_AND_NOVELTIES",
        -58.0,
        "cc",
    ),
    (
        0,
        4,
        "Annual bike tune-up",
        "GENERAL_SERVICES_OTHER_GENERAL_SERVICES",
        -95.0,
        "cc",
    ),
    (0, 11, "Tax refund", "INCOME_TAX_REFUND", 312.4, "chq"),
];

pub const ITEM: &str = "sample";

pub fn accounts() -> Value {
    json!([
        { "id": "sample-chq", "name": "Everyday Chequing", "mask": "0418", "type": "checking" },
        { "id": "sample-cc", "name": "Rewards Card", "mask": "7911", "type": "credit card" }
    ])
}

// The same "random" wobble every time for the same month and row, so the sample never changes under you.
fn wobble(seed: i64) -> f64 {
    let mut x = (seed as u64).wrapping_mul(2_654_435_761) as u32;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    f64::from(x % 2001) / 1000.0 - 1.0 // -1 … 1
}

// The first day of the month `ago` months before the one `year`/`month0` names (month0: January is 0).
fn first_of(year: i32, month0: i32, ago: i32) -> NaiveDate {
    let months = year * 12 + month0 - ago;
    NaiveDate::from_ymd_opt(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1)
        .expect("a first of the month")
}

fn days_in(first: NaiveDate) -> u32 {
    let next = if first.month() == 12 {
        NaiveDate::from_ymd_opt(first.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1)
    };
    next.and_then(|n| n.pred_opt()).map_or(28, |d| d.day())
}

/// The sample account's transactions as of `now`, in the form they are stored in.
pub fn sample_transactions(now: NaiveDate) -> Vec<Value> {
    let (y, m, today) = (now.year(), now.month0() as i32, now.day());
    let mut out = Vec::new();
    let mut add = |ago: i32,
                   day: u32,
                   name: &str,
                   cat: &str,
                   amount: f64,
                   acct: &str,
                   key: String| {
        let first = first_of(y, m, ago);
        let d = day.min(days_in(first));
        if ago == 0 && d > today {
            return;
        }
        let date = format!("{}-{:02}-{:02}", first.year(), first.month(), d);
        out.push(json!({
            "id": format!("sample-{date}-{key}"), "item": ITEM, "account": format!("sample-{acct}"), "date": date, "name": name, "logo": null,
            "amount": js::num(js::round2(amount)), "primary": null, "detailed": cat, "pending": false
        }));
    };
    for ago in (0..=3).rev() {
        let stamp = i64::from(y * 12 + m - ago);
        for (i, r) in MONTH.iter().enumerate() {
            let amount = if r.5 != 0.0 {
                r.3 * (1.0 + r.5 * wobble(stamp * 97 + i as i64) * 0.5)
            } else {
                r.3
            };
            add(ago, r.0, r.1, r.2, amount, r.4, format!("m{i}"));
        }
    }
    for (i, r) in ONCE.iter().enumerate() {
        add(r.0, r.1, r.2, r.3, r.4, r.5, format!("o{i}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_is_the_same_every_time_and_stops_at_today() {
        let rows = sample_transactions(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap());
        // What the original produces for 20 December 2026.
        assert_eq!(rows.len(), 127);
        assert_eq!(
            sample_transactions(NaiveDate::from_ymd_opt(2027, 3, 5).unwrap()).len(),
            110
        );
        assert_eq!(
            rows[0],
            json!({ "id": "sample-2026-09-01-m0", "item": "sample", "account": "sample-chq", "date": "2026-09-01", "name": "Maple Court Apartments", "logo": null, "amount": -1850, "primary": null, "detailed": "RENT_AND_UTILITIES_RENT", "pending": false })
        );
        assert_eq!(rows[2]["amount"], json!(-85.48));
        assert_eq!(rows[3]["amount"], json!(-4.85));
        let greenleaf: Vec<f64> = rows
            .iter()
            .filter(|r| r["id"].as_str().unwrap().ends_with("-m2"))
            .map(|r| r["amount"].as_f64().unwrap())
            .collect();
        assert_eq!(greenleaf, [-85.48, -78.73, -94.48, -87.41]);
        let total: f64 = rows.iter().map(|r| r["amount"].as_f64().unwrap()).sum();
        assert_eq!(js::round2(total), 9881.69);
        assert!(
            rows.iter()
                .all(|r| r["date"].as_str().unwrap() <= "2026-12-20")
        );
        assert_eq!(rows.last().unwrap()["id"], "sample-2026-12-11-o8");
        // February is shorter: a bill on the 30th moves to the last day.
        let feb = sample_transactions(NaiveDate::from_ymd_opt(2027, 3, 5).unwrap());
        assert!(feb.iter().any(|r| r["date"] == "2027-02-28"));
        assert!(
            feb.iter()
                .all(|r| r["date"].as_str().unwrap() != "2027-02-29")
        );
    }
}
