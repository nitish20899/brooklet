//! Works out a category from a transaction's description, for transactions that arrive without one of
//! Plaid's personal finance categories: rows from an imported file, rows typed in by hand, and rows read
//! through the Plaid command-line tool (which only passes on Plaid's older, coarser labels).
//! Each rule is (pattern, category code, whether it only applies to money coming in); the first match wins.
//! The list leans towards merchants in Canada and the US, in English and French. Add your own to RULES:
//! a pull request with merchants from your country is welcome. A category you pick in the app always
//! wins over these rules, and so does one the AI filed for you.
//!
//! The patterns are written as they would be in JavaScript (see jsre.rs) and are tried against the
//! description in small letters.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::js;
use crate::jsre::re;

const RULES: &[(&str, &str, bool)] = &[
    (
        r#"credit card payment|paiement.*carte de cr[ée]dit"#,
        "LOAN_PAYMENTS_CREDIT_CARD_PAYMENT",
        false,
    ),
    (
        r#"^transfer (in|out)\b|^virement (entrant|sortant)\b|prepaid card"#,
        "TRANSFER",
        false,
    ),
    (
        r#"property tax|tax(e|es) (municipale|fonci[èe]re|scolaire)s?|school tax"#,
        "GOVERNMENT_AND_NON_PROFIT_TAX_PAYMENT",
        false,
    ),
    (
        r#"mortgage|hypoth[èe]que"#,
        "LOAN_PAYMENTS_MORTGAGE_PAYMENT",
        false,
    ),
    (r#"\brent\b|\bloyer\b"#, "RENT_AND_UTILITIES_RENT", false),
    (
        r#"loan (pymt|payment)|\bpr[êe]t\b|student loan"#,
        "LOAN_PAYMENTS_PERSONAL_LOAN_PAYMENT",
        false,
    ),
    (
        r#"electricity|[ée]lectricit[ée]|hydro|[ée]nergir|enbridge|fortis|gaz m[ée]tro"#,
        "RENT_AND_UTILITIES_GAS_AND_ELECTRICITY",
        false,
    ),
    (r#"e-transfer|interac|virement"#, "TRANSFER", false),
    (r#"payroll|\bpaie\b|salary|salaire"#, "INCOME_WAGES", false),
    (
        r#"^interest\b|^int[ée]r[êe]ts?\b|interest (paid|earned)"#,
        "INCOME_INTEREST_EARNED",
        false,
    ),
    (r#"dividend"#, "INCOME_DIVIDENDS", false),
    (
        r#"canada life|sun life|manulife|great-west|beneva"#,
        "INCOME_OTHER_INCOME",
        true,
    ),
    (
        r#"reimbursement|remboursement|cash ?back|rewards?\b"#,
        "INCOME_OTHER_INCOME",
        true,
    ),
    (
        r#"tax refund|canada revenue|revenu qu[ée]bec|\bcra\b|gst\/hst|climate action"#,
        "INCOME_TAX_REFUND",
        true,
    ),
    (r#"direct deposit|d[ée]p[ôo]t direct"#, "INCOME_WAGES", true),
    (
        r#"la personnelle|la person\b|intact|belair|desjardins assur|td insurance|aviva|promutuel|allstate|assurance|insurance|canada life|sun life|manulife"#,
        "GENERAL_SERVICES_INSURANCE",
        false,
    ),
    (
        r#"virgin plus|videotron|vid[ée]otron|ebox|teksavvy|cogeco|\bbell\b|oxio|starlink|distributel"#,
        "RENT_AND_UTILITIES_INTERNET_AND_CABLE",
        false,
    ),
    (
        r#"virgin mobile|fido|koodo|telus|rogers|freedom mobile|public mobile|chatr|lucky mobile"#,
        "RENT_AND_UTILITIES_TELEPHONE",
        false,
    ),
    (
        r#"evduty|elmec|electric circuit|supercharg|chargepoint|electrify|circuit [ée]lectrique|\bflo\b|ev charg"#,
        "TRANSPORTATION_EV_CHARGING",
        false,
    ),
    (
        r#"petro-?canada|\besso\b|\bshell\b|ultramar|irving|harnois|pioneer|chevron|costco gas|\bgas bar\b"#,
        "TRANSPORTATION_GAS",
        false,
    ),
    (
        r#"agence de mobilit[ée] durabl"#,
        "TRANSPORTATION_PARKING",
        false,
    ),
    (
        r#"\btransit\b(?! ?#?\d)|bus pass|railway|amtrak|greyhound|\bstm\b|\bexo\b|\brtc\b|opus|presto|\bttc\b|translink|via rail|bixi|go transit|oc transpo"#,
        "TRANSPORTATION_PUBLIC_TRANSIT",
        false,
    ),
    (
        r#"impark|indigo park|blinkay|parking|stationnement|\bspaq\b|greenp|parkmobile|honk|407 ?etr|\ba25\b|\ba30\b|toll|p[ée]age"#,
        "TRANSPORTATION_PARKING",
        false,
    ),
    (
        r#"\buber\b(?! ?eats)|\blyft\b|taxi"#,
        "TRANSPORTATION_TAXIS_AND_RIDE_SHARES",
        false,
    ),
    (
        r#"car registration|vehicle registration|immatriculation|\bsaaq\b|mr\.? lube|midas|garage|pneus|tire (shop|change)"#,
        "GENERAL_SERVICES_AUTOMOTIVE",
        false,
    ),
    (
        r#"cineplex|cin[ée]ma|cinema|galaxy cinemas|arcade|karting|bowling|quilles|escape|laser|trampoline|mini-?putt|zoo|mus[ée]e|museum|\bski\b|golf|billet|ticketmaster|ubisoft|steam|playstation|nintendo|xbox|epic games"#,
        "ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS",
        false,
    ),
    (
        r#"\bgym\b|fitness|[ée]nergie cardio|nautilus|goodlife|yoga|crossfit|centre sportif|piscine|ar[ée]na"#,
        "PERSONAL_CARE_GYMS_AND_FITNESS_CENTERS",
        false,
    ),
    (
        r#"apple\.com\/bill|icloud|google ?\*|google one|youtube|netflix|disney|crave|prime video|illico|tou\.tv|paramount|spotify|apple music|audible|microsoft|adobe|openai|chatgpt|claude\.ai|anthropic|dropbox|notion|github|patreon"#,
        "GENERAL_MERCHANDISE_DIGITAL_PURCHASES",
        false,
    ),
    (
        r#"super c\b|\bmaxi\b|provigo|\biga\b|\bmetro\b|loblaws|no frills|costco|bulk barn|adonis|t&t|farm boy|sobeys|safeway|food basics|freshco|superstore|tigre g[ée]ant|giant tiger|supermarket|supermarch[ée]|[ée]picerie|grocer|\bmarket\b|\bmarch[ée]\b|laiterie|fromagerie|boucherie|butcher"#,
        "FOOD_AND_DRINK_GROCERIES",
        false,
    ),
    (
        r#"tim hortons|starbucks|second cup|van houtte|caf[ée]\b|coffee"#,
        "FOOD_AND_DRINK_COFFEE",
        false,
    ),
    (
        r#"mcdonald|a&w|subway|burger king|wendy|\bkfc\b|popeyes|harvey|domino|pizza|five guys|taco bell|dairy queen|chick-fil|ashton|valentine|la belle province|uber ?eats|doordash|skip ?the ?dishes|restaurant|\bresto\b|grill|sushi|\bpho\b|bistro|\bpub\b|kitchen|cuisine|r[ôo]tisserie|st-hubert|bbq|buffet|shawarma|ramen|thai|tandoor|biryani|diner|boulangerie|bakery|p[âa]tisserie|cr[èe]merie|ice cream|\bsaq\b|\blcbo\b|beer store|brasserie"#,
        "FOOD_AND_DRINK_RESTAURANT",
        false,
    ),
    (
        r#"sqdc|cannabis|vape|tabagie"#,
        "GENERAL_MERCHANDISE_TOBACCO_AND_VAPE",
        false,
    ),
    (
        r#"chaussures|shoes|footwear|\bh&m\b|\bzara\b|uniqlo|old navy|simons|\bgap\b|aritzia|sport ?chek|decathlon|sports experts|lululemon|nike|adidas|\baldo\b|v[êe]tements"#,
        "GENERAL_MERCHANDISE_CLOTHING_AND_ACCESSORIES",
        false,
    ),
    (
        r#"best buy|the source|canada computers|memory express|newegg"#,
        "GENERAL_MERCHANDISE_ELECTRONICS",
        false,
    ),
    (
        r#"home depot|r[ôo]na|lowe'?s|home hardware|\bbmr\b|patrick morin|canac"#,
        "HOME_IMPROVEMENT_HARDWARE",
        false,
    ),
    (
        r#"ikea|structube|wayfair|bouclair|brault|l[ée]on"#,
        "HOME_IMPROVEMENT_FURNITURE",
        false,
    ),
    (
        r#"dollarama|dollar tree|walmart|amazon|amzn|canadian tire|homesense|winners|marshalls|aliexpress|temu|ebay|etsy|costco wholesale"#,
        "GENERAL_MERCHANDISE_OTHER_GENERAL_MERCHANDISE",
        false,
    ),
    (
        r#"pharmaprix|jean coutu|shoppers drug|uniprix|familiprix|brunet|proxim|pharma|kits\.ca|clearly|lenscrafters|optom|optique|eyewear|lunett|clinique|clinic"#,
        "MEDICAL_OTHER_MEDICAL",
        false,
    ),
    (r#"dentist|dentaire|dental"#, "MEDICAL_DENTAL_CARE", false),
    (
        r#"immigration|\bircc\b|passport|passeport|service canada|\bcic\b|notaire|notary|avocat"#,
        "GOVERNMENT_AND_NON_PROFIT_GOVERNMENT_DEPARTMENTS_AND_AGENCIES",
        false,
    ),
    (
        r#"air canada|westjet|porter|air transat|flair|airlines?\b|airbnb|hotel|h[ôo]tel|marriott|hilton|booking\.com|expedia|motel|auberge"#,
        "TRAVEL_FLIGHTS",
        false,
    ),
];

/// The older Plaid labels that are specific enough to trust when no rule above matched.
const LEGACY: &[(&str, &str)] = &[
    ("Payroll", "INCOME_WAGES"),
    ("Supermarkets and Groceries", "FOOD_AND_DRINK_GROCERIES"),
    ("Food and Beverage Store", "FOOD_AND_DRINK_GROCERIES"),
    ("Coffee Shop", "FOOD_AND_DRINK_COFFEE"),
    ("Fast Food", "FOOD_AND_DRINK_RESTAURANT"),
    ("Restaurants", "FOOD_AND_DRINK_RESTAURANT"),
    ("Bar", "FOOD_AND_DRINK_RESTAURANT"),
    (
        "Discount Stores",
        "GENERAL_MERCHANDISE_OTHER_GENERAL_MERCHANDISE",
    ),
    (
        "Department Stores",
        "GENERAL_MERCHANDISE_OTHER_GENERAL_MERCHANDISE",
    ),
    ("Digital Purchase", "GENERAL_MERCHANDISE_DIGITAL_PURCHASES"),
    (
        "Clothing and Accessories",
        "GENERAL_MERCHANDISE_CLOTHING_AND_ACCESSORIES",
    ),
    (
        "Computers and Electronics",
        "GENERAL_MERCHANDISE_ELECTRONICS",
    ),
    ("Furniture and Home Decor", "HOME_IMPROVEMENT_FURNITURE"),
    ("Hardware Store", "HOME_IMPROVEMENT_HARDWARE"),
    ("Pharmacies", "MEDICAL_OTHER_MEDICAL"),
    (
        "Gyms and Fitness Centers",
        "PERSONAL_CARE_GYMS_AND_FITNESS_CENTERS",
    ),
    (
        "Arts and Entertainment",
        "ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS",
    ),
    ("Parking", "TRANSPORTATION_PARKING"),
    ("Gas Stations", "TRANSPORTATION_GAS"),
    (
        "Public Transportation Services",
        "TRANSPORTATION_PUBLIC_TRANSIT",
    ),
    ("Taxi", "TRANSPORTATION_TAXIS_AND_RIDE_SHARES"),
    ("Rent", "RENT_AND_UTILITIES_RENT"),
    ("Loans and Mortgages", "LOAN_PAYMENTS_PERSONAL_LOAN_PAYMENT"),
    ("Insurance", "GENERAL_SERVICES_INSURANCE"),
    ("Utilities", "RENT_AND_UTILITIES_GAS_AND_ELECTRICITY"),
    ("Telecommunication Services", "RENT_AND_UTILITIES_TELEPHONE"),
    ("Airlines and Aviation Services", "TRAVEL_FLIGHTS"),
    ("Lodging", "TRAVEL_FLIGHTS"),
    ("Interest Earned", "INCOME_INTEREST_EARNED"),
    ("Credit Card", "LOAN_PAYMENTS_CREDIT_CARD_PAYMENT"),
];

struct Rule {
    // "transit, unless a number follows": the word, and what must not come straight after it.
    unless: Option<(Regex, Regex)>,
    rest: Regex,
    code: &'static str,
    only_in: bool,
}

impl Rule {
    fn matches(&self, s: &str) -> bool {
        if let Some((word, after)) = &self.unless
            && word.find_iter(s).any(|m| !after.is_match(&s[m.end()..]))
        {
            return true;
        }
        self.rest.is_match(s)
    }
}

static COMPILED: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    RULES
        .iter()
        .map(|(pattern, code, only_in)| {
            // Two rules start with a word that must not be followed by something ("uber" but not
            // "uber eats"). The pattern is split there: the word, what may not follow, and the rest.
            match pattern.split_once("(?!") {
                Some((word, tail)) => {
                    let (after, rest) = tail
                        .split_once(")|")
                        .expect("a rule with a look-ahead has other choices after it");
                    Rule {
                        unless: Some((re(word, ""), re(&format!("^(?:{after})"), ""))),
                        rest: re(rest, ""),
                        code,
                        only_in: *only_in,
                    }
                }
                None => Rule {
                    unless: None,
                    rest: re(pattern, ""),
                    code,
                    only_in: *only_in,
                },
            }
        })
        .collect()
});

static NUMBERS: LazyLock<Regex> = LazyLock::new(|| re(r"[#*]?\d[\d-]*", ""));
static NOT_LETTERS: LazyLock<Regex> = LazyLock::new(|| re(r"[^a-z\u00e0-\u00ff&.' ]+", ""));

/// Only the hand-written rules above: a match means a business the app already knows by name.
pub fn known(text: &str, amount: f64) -> Option<&'static str> {
    let s = text.to_lowercase();
    COMPILED
        .iter()
        .find(|rule| !(rule.only_in && js::not_above_zero(amount)) && rule.matches(&s))
        .map(|rule| rule.code)
}

/// text: the bank's description. legacy: Plaid's older category labels, broadest first. amount: positive = money in.
/// Returns a category code, or `None` when nothing matched.
pub fn guess(text: &str, legacy: Option<&Value>, amount: f64) -> Option<&'static str> {
    if let Some(hit) = known(text, amount) {
        return Some(hit);
    }
    let labels = legacy
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    labels.iter().rev().find_map(|label| {
        let label = label.as_str()?;
        LEGACY
            .iter()
            .find(|(old, _)| *old == label)
            .map(|(_, code)| *code)
    })
}

/// The key a category you pick is remembered under, so it applies to every transaction from the same
/// merchant: the description without store numbers, punctuation or letter case.
pub fn merchant_key(name: &str) -> String {
    let s = name.to_lowercase();
    let s = NUMBERS.replace_all(&s, " ");
    let s = NOT_LETTERS.replace_all(&s, " ");
    js::trim(&js::squash(&s)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_rule_builds() {
        assert_eq!(COMPILED.len(), RULES.len());
        assert_eq!(COMPILED.iter().filter(|r| r.unless.is_some()).count(), 2);
    }

    #[test]
    fn descriptions_are_filed_by_the_first_rule_that_fits() {
        assert_eq!(
            known("Super C 1234 - Purchase / Super C 1234", -61.2),
            Some("FOOD_AND_DRINK_GROCERIES")
        );
        assert_eq!(
            known("PAIE/PAYROLL - Direct deposit", 2500.0),
            Some("INCOME_WAGES")
        );
        assert_eq!(known("Transfer out", -400.0), Some("TRANSFER"));
        assert_eq!(
            known("Netflix.com", -16.99),
            Some("GENERAL_MERCHANDISE_DIGITAL_PURCHASES")
        );
        assert_eq!(
            known("Dollarama 0044", -4.0),
            Some("GENERAL_MERCHANDISE_OTHER_GENERAL_MERCHANDISE")
        );
        assert_eq!(known("Corner Shop 77", -12.5), None);
        assert_eq!(
            known("Paiement par carte de crédit", -10.0),
            Some("LOAN_PAYMENTS_CREDIT_CARD_PAYMENT")
        );
        assert_eq!(
            known("Prêt auto", -300.0),
            Some("LOAN_PAYMENTS_PERSONAL_LOAN_PAYMENT")
        );
        assert_eq!(known("GST/HST credit", 120.0), Some("INCOME_TAX_REFUND"));
    }

    #[test]
    fn rules_for_money_in_leave_spending_alone() {
        assert_eq!(known("Sun Life claim", 80.0), Some("INCOME_OTHER_INCOME"));
        assert_eq!(
            known("Sun Life premium", -80.0),
            Some("GENERAL_SERVICES_INSURANCE")
        );
        assert_eq!(known("Cashback rewards", f64::NAN), None);
    }

    #[test]
    fn a_word_can_be_ruled_out_by_what_follows_it() {
        assert_eq!(
            known("uber trip", -12.0),
            Some("TRANSPORTATION_TAXIS_AND_RIDE_SHARES")
        );
        assert_eq!(known("uber eats", -22.0), Some("FOOD_AND_DRINK_RESTAURANT"));
        assert_eq!(known("ubereats", -22.0), Some("FOOD_AND_DRINK_RESTAURANT"));
        assert_eq!(
            known("city transit pass", -3.0),
            Some("TRANSPORTATION_PUBLIC_TRANSIT")
        );
        assert_eq!(known("transit #4521", -3.0), None);
        assert_eq!(
            known("transit 4521 then transit again", -3.0),
            Some("TRANSPORTATION_PUBLIC_TRANSIT")
        );
        assert_eq!(
            known("uber eats or a taxi", -3.0),
            Some("TRANSPORTATION_TAXIS_AND_RIDE_SHARES")
        );
    }

    #[test]
    fn older_labels_are_used_from_the_most_specific_end() {
        assert_eq!(
            guess(
                "Tim Hortons",
                Some(&json!(["Food and Drink", "Restaurants", "Coffee Shop"])),
                -9.0
            ),
            Some("FOOD_AND_DRINK_COFFEE")
        );
        assert_eq!(
            guess(
                "Somewhere",
                Some(&json!(["Food and Drink", "Restaurants", "Coffee Shop"])),
                -9.0
            ),
            Some("FOOD_AND_DRINK_COFFEE")
        );
        assert_eq!(
            guess("Somewhere", Some(&json!(["Service", "Financial"])), -9.0),
            None
        );
        assert_eq!(guess("Somewhere", None, -9.0), None);
    }

    #[test]
    fn merchants_are_remembered_without_numbers_or_capitals() {
        assert_eq!(merchant_key("Super C 1234"), "super c");
        assert_eq!(merchant_key("LOBLAWS #1021"), "loblaws");
        assert_eq!(
            merchant_key("Café Olé 12-34 (Montréal)"),
            "café olé montréal"
        );
        assert_eq!(merchant_key("H&M St. John's"), "h&m st. john's");
        assert_eq!(merchant_key("12345"), "");
    }
}
