//! The app was first written in JavaScript, and its files, its answers and the prompts it builds all
//! carry JavaScript's habits: what counts as empty, how a number is written, how text is trimmed and
//! cut. These few helpers keep those habits, so a data folder made by the old server reads the same
//! here and the page sees the same answers.

use std::cmp::Ordering;

use serde_json::{Map, Number, Value};

pub static NULL: Value = Value::Null;

/// A property of an object, or `None` where JavaScript would say `undefined`.
pub fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|o| o.get(key))
}

/// A property of an object, with a missing one read as null.
pub fn at<'a>(v: &'a Value, key: &str) -> &'a Value {
    get(v, key).unwrap_or(&NULL)
}

/// Would an `if` take this value as true?
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub fn truthy_opt(v: Option<&Value>) -> bool {
    v.is_some_and(truthy)
}

/// `String(value)`.
pub fn string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    string(Some(x))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

/// `String(value || '')`.
pub fn string_or_empty(v: Option<&Value>) -> String {
    match v {
        Some(x) if truthy(x) => string(Some(x)),
        _ => String::new(),
    }
}

/// `String(value == null ? '' : value)`.
pub fn string_or_blank(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        some => string(some),
    }
}

/// `Number(value)`.
pub fn number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => str_to_number(s),
        Some(a @ Value::Array(_)) => str_to_number(&string(Some(a))),
        Some(Value::Object(_)) => f64::NAN,
    }
}

/// `Number(text)`: the whole text must be one number, with spaces allowed around it.
pub fn str_to_number(text: &str) -> f64 {
    let s = trim(text);
    if s.is_empty() {
        return 0.0;
    }
    match s {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = s.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits.chars().fold(0.0, |n, c| {
                n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
            });
        }
    }
    // [+-] digits [. digits] [e [+-] digits], with digits on at least one side of the point.
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let whole = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    i += whole;
    let mut part = 0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        part = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        i += part;
    }
    if whole + part == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let exp = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if exp == 0 {
            return f64::NAN;
        }
        i += exp;
    }
    if i != b.len() {
        return f64::NAN;
    }
    s.parse::<f64>().unwrap_or(f64::NAN)
}

/// A number written the way JavaScript writes one: 1500 and not 1500.0, 61.2, NaN, Infinity.
pub fn num_str(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    let a = x.abs();
    if !(1e-6..1e21).contains(&a) {
        // 1e+21, 1.5e-7
        let s = format!("{x:e}");
        return match s.split_once('e') {
            Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
            _ => s,
        };
    }
    format!("{x}")
}

/// A number as JSON, the way `JSON.stringify` writes it: whole numbers without a decimal point, and
/// anything that is not a number as null.
pub fn num(x: f64) -> Value {
    if !x.is_finite() {
        return Value::Null;
    }
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        return Value::Number(Number::from(x as i64));
    }
    Number::from_f64(x).map_or(Value::Null, Value::Number)
}

/// `Math.round`: halves go up, towards positive infinity.
pub fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Math.round(x * 100) / 100`.
pub fn round2(x: f64) -> f64 {
    round(x * 100.0) / 100.0
}

/// `x.toFixed(2)` for an amount already rounded to cents.
pub fn fixed2(x: f64) -> String {
    if x == 0.0 {
        "0.00".to_string()
    } else {
        format!("{x:.2}")
    }
}

/// What JavaScript's `\s` and `trim()` count as white space.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `text.trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `text.replace(/\s+/g, ' ')`: every run of white space becomes one space.
pub fn squash(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_space = false;
    for c in s.chars() {
        if is_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

/// `text.length`: JavaScript counts in UTF-16 units, so most emoji count as two.
pub fn len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// `text.slice(0, max)`, counting as JavaScript does but never cutting a character in half.
pub fn cut(s: &str, max: usize) -> &str {
    let mut used = 0;
    for (i, c) in s.char_indices() {
        used += c.len_utf16();
        if used > max {
            return &s[..i];
        }
    }
    s
}

/// `text.slice(-max)`: the end of a text, with the same counting.
pub fn tail(s: &str, max: usize) -> &str {
    let mut used = 0;
    for (i, c) in s.char_indices().rev() {
        used += c.len_utf16();
        if used > max {
            return &s[i + c.len_utf8()..];
        }
    }
    s
}

/// Is this text a real calendar day written as YYYY-MM-DD?
pub fn valid_day(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

/// The time now, as `new Date().toISOString()` writes it.
pub fn now_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

/// Milliseconds since 1970, as `Date.now()`.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// An empty JSON object.
pub fn object() -> Value {
    Value::Object(Map::new())
}

/// `a || b || …`: the first value an `if` would take as true, else the last one given.
pub fn either<'a>(list: &[Option<&'a Value>]) -> Option<&'a Value> {
    list.iter()
        .copied()
        .flatten()
        .find(|v| truthy(v))
        .or_else(|| list.last().copied().flatten())
}

/// `String(a || b || …)` where the list ends in a piece of text, so something is always found.
pub fn either_text(list: &[Option<&Value>], last: &str) -> String {
    list.iter()
        .copied()
        .find(|v| truthy_opt(*v))
        .map_or_else(|| last.to_string(), string)
}

/// Sets a property the way an object literal does: a value that is `undefined` leaves no key behind.
pub fn put(map: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(v) = value {
        map.insert(key.to_string(), v);
    }
}

/// `typeof v === 'object'` and not null: a JSON object or a list.
pub fn is_object(v: Option<&Value>) -> bool {
    matches!(v, Some(Value::Object(_) | Value::Array(_)))
}

/// `a < b` for two pieces of text: JavaScript compares them by UTF-16 unit.
pub fn cmp_text(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The characters JavaScript's `/[\u0000-\u001f<>]/g` removes from a name someone typed.
pub fn no_markup(s: &str) -> String {
    s.chars()
        .filter(|c| !(*c <= '\u{1f}' || *c == '<' || *c == '>'))
        .collect()
}

/// A name someone typed, made safe to show and store: no control characters or angle brackets, runs of
/// white space made one space, trimmed, and cut to a length.
pub fn tidy(v: Option<&Value>, max: usize) -> String {
    let s = no_markup(&string_or_blank(v));
    cut(trim(&squash(&s)), max).to_string()
}

/// `JSON.stringify(value)`: the same text JavaScript writes, so the files in a data folder and the
/// answers to the page do not depend on which server wrote them. Whole numbers have no decimal point,
/// and a number JSON cannot hold is written as null.
pub fn stringify(value: &Value) -> String {
    let mut out = String::new();
    write_json(value, &mut out);
    out
}

fn write_json(value: &Value, out: &mut String) {
    match value {
        Value::Number(n) if n.is_f64() => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            out.push_str(&if x.is_finite() {
                num_str(x)
            } else {
                "null".to_string()
            });
        }
        Value::Array(list) => {
            out.push('[');
            for (i, v) in list.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(v, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                write_json(v, out);
            }
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}

// Where each plain character sorts for `localeCompare` in English: punctuation, then digits, then
// letters with capitals beside their small letters.
const COLLATION: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz";

fn rank(c: char) -> u32 {
    let l = c.to_ascii_lowercase();
    match COLLATION.find(l) {
        Some(i) if l.is_ascii() => i as u32,
        _ => 1000 + c as u32,
    }
}

/// `a.localeCompare(b)` for the plain names models are given: letters compare without regard to
/// capitals first, and a small letter comes before its capital only when nothing else differs.
/// Accented letters are simply placed after the plain ones.
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let first = a.chars().map(rank).cmp(b.chars().map(rank));
    if first != Ordering::Equal {
        return first;
    }
    for (x, y) in a.chars().zip(b.chars()) {
        if x != y {
            return x.is_uppercase().cmp(&y.is_uppercase());
        }
    }
    Ordering::Equal
}

/// `!(x > 0)`: true for zero, for anything below it, and for something that is not a number at all.
pub fn not_above_zero(x: f64) -> bool {
    x.partial_cmp(&0.0) != Some(Ordering::Greater)
}

/// `!(x < 0)`: true for zero, for anything above it, and for something that is not a number at all.
pub fn not_below_zero(x: f64) -> bool {
    x.partial_cmp(&0.0) != Some(Ordering::Less)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_read_and_written_like_javascript() {
        assert_eq!(str_to_number(" 12.50 "), 12.5);
        assert_eq!(str_to_number(""), 0.0);
        assert_eq!(str_to_number("0x10"), 16.0);
        assert_eq!(str_to_number(".5"), 0.5);
        assert_eq!(str_to_number("5."), 5.0);
        assert_eq!(str_to_number("1e3"), 1000.0);
        assert!(str_to_number("lots").is_nan());
        assert!(str_to_number("nan").is_nan());
        assert!(str_to_number("inf").is_nan());
        assert!(str_to_number("1.2.3").is_nan());
        assert!(str_to_number(".").is_nan());
        assert!(number(None).is_nan());
        assert_eq!(number(Some(&json!(null))), 0.0);
        assert_eq!(number(Some(&json!("25.50"))), 25.5);
        assert_eq!(num_str(1500.0), "1500");
        assert_eq!(num_str(-61.2), "-61.2");
        assert_eq!(num_str(1e21), "1e+21");
        assert_eq!(num_str(1e-7), "1e-7");
        assert_eq!(num_str(-0.0), "0");
        assert_eq!(num(2840.0).to_string(), "2840");
        assert_eq!(num(-0.0).to_string(), "0");
        assert_eq!(num(30.5).to_string(), "30.5");
        assert_eq!(num(f64::NAN), Value::Null);
    }

    #[test]
    fn rounding_takes_halves_up() {
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(0.49999999999999994), 0.0);
        assert_eq!(round2(20.4), 20.4);
        assert_eq!(fixed2(-35.1), "-35.10");
        assert_eq!(fixed2(round2(-0.001)), "0.00");
    }

    #[test]
    fn text_is_counted_and_cut_like_javascript() {
        assert_eq!(len("a🎨"), 3);
        assert_eq!(cut("a🎨b", 2), "a");
        assert_eq!(cut("a🎨b", 3), "a🎨");
        assert_eq!(tail("abcdef", 2), "ef");
        assert_eq!(trim("\u{feff} x \u{a0}"), "x");
        assert_eq!(squash("a \t\n b"), "a b");
        assert_eq!(string(Some(&json!([1, null, "x"]))), "1,,x");
        assert!(valid_day("2026-12-05"));
        assert!(!valid_day("2026-02-30"));
        assert!(!valid_day("2026-2-3"));
    }

    #[test]
    fn json_is_written_the_way_javascript_writes_it() {
        let v: Value = serde_json::from_str(r#"{"a":1.0,"b":-0.0,"c":[2.50,1e21,1e-7,12345678901234567890],"d":"é\n\u0001\"/","e":null,"f":true,"g":{}}"#).unwrap();
        assert_eq!(
            stringify(&v),
            r#"{"a":1,"b":0,"c":[2.5,1e+21,1e-7,12345678901234567890],"d":"é\n\u0001\"/","e":null,"f":true,"g":{}}"#
        );
        assert_eq!(
            stringify(&json!({ "n": num(f64::NAN), "x": num(-61.2) })),
            r#"{"n":null,"x":-61.2}"#
        );
    }

    #[test]
    fn the_small_habits() {
        let v = json!({ "a": "", "b": 0, "c": "x", "d": null });
        assert_eq!(either(&[get(&v, "a"), get(&v, "c")]), Some(&json!("x")));
        assert_eq!(either(&[get(&v, "a"), get(&v, "b")]), Some(&json!(0)));
        assert_eq!(either(&[get(&v, "a"), get(&v, "zz")]), None);
        assert_eq!(
            either_text(&[get(&v, "a"), get(&v, "d")], "Account"),
            "Account"
        );
        assert_eq!(
            tidy(Some(&json!("  Everyday <b>  bank ")), 60),
            "Everyday b bank"
        );
        assert_eq!(cmp_text("\u{ff5e}", "🎨"), Ordering::Greater);
        assert!(is_object(Some(&json!([]))) && !is_object(Some(&json!(null))) && !is_object(None));
    }

    #[test]
    fn names_sort_as_the_page_expects() {
        let mut names = vec![
            "gpt-4o",
            "gpt-4",
            "gpt-4-turbo",
            "gpt-4.1",
            "GPT-4",
            "gpt-40",
            "o1",
            "llama3:8b",
            "llama3.1",
            "llama3",
            "a/b",
            "a-b",
            "ab",
            "a:b",
            "a@b",
            "a+b",
        ];
        names.sort_by(|a, b| locale_compare(a, b));
        assert_eq!(
            names.join(" | "),
            "a-b | a:b | a@b | a/b | a+b | ab | gpt-4 | GPT-4 | gpt-4-turbo | gpt-4.1 | gpt-40 | gpt-4o | llama3 | llama3:8b | llama3.1 | o1"
        );
    }
}
