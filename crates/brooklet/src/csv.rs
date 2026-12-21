//! Reads a bank's CSV export. Banks disagree about almost everything in these files (the separator, the
//! date format, whether spending is negative, one amount column or two), so this works it out from the
//! file itself and reports what it decided, and the page lets the person correct it before anything is saved.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::js;
use crate::jsre::re;

// ---------- text -> rows ----------

pub struct Parsed {
    pub rows: Vec<Vec<String>>,
    pub separator: char,
}

fn blank(cell: &str) -> bool {
    js::trim(cell).is_empty()
}

pub fn parse(text: &str) -> Parsed {
    let src = text.strip_prefix('\u{feff}').unwrap_or(text);
    // The separator is the candidate that splits the first lines into the most columns, the same number each time.
    let head: Vec<&str> = src
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .filter(|l| !blank(l))
        .take(12)
        .collect();
    let (mut sep, mut best) = (',', 0);
    for c in [',', ';', '\t', '|'] {
        let counts: Vec<usize> = head.iter().map(|l| split(l, c)).collect();
        let Some(&first) = counts.first() else { break };
        let steady = counts.iter().filter(|n| **n == first).count();
        let score = if first > 1 { first * steady } else { 0 };
        if score > best {
            best = score;
            sep = c;
        }
    }
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let end_row = |row: &mut Vec<String>, rows: &mut Vec<Vec<String>>| {
        if row.iter().any(|c| !blank(c)) {
            rows.push(row.iter().map(|c| js::trim(c).to_string()).collect());
        }
        row.clear();
    };
    let mut chars = src.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(ch);
            }
        } else if ch == '"' && blank(&cell) {
            quoted = true;
            cell.clear();
        } else if ch == sep {
            row.push(std::mem::take(&mut cell));
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut cell));
            end_row(&mut row, &mut rows);
        } else {
            cell.push(ch);
        }
    }
    row.push(cell);
    end_row(&mut row, &mut rows);
    Parsed {
        rows,
        separator: sep,
    }
}

// How many cells a line has with this separator, taking quotes into account.
fn split(line: &str, sep: char) -> usize {
    let (mut cells, mut quoted) = (1, false);
    for ch in line.chars() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch == sep && !quoted {
            cells += 1;
        }
    }
    cells
}

// ---------- cells ----------

fn month_number(name: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    MONTHS
        .iter()
        .position(|m| *m == name.to_lowercase())
        .map(|i| i as i64 + 1)
}

fn ymd(mut y: i64, m: i64, d: i64) -> Option<String> {
    if y < 100 {
        y += if y < 70 { 2000 } else { 1900 };
    }
    if !((1970..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)) {
        return None;
    }
    chrono::NaiveDate::from_ymd_opt(y as i32, m as u32, d as u32)
        .map(|_| format!("{y}-{m:02}-{d:02}"))
}

static TIME: LazyLock<Regex> = LazyLock::new(|| re(r"[T ]\d{1,2}:\d{2}.*$", ""));
static ISO: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})$", ""));
static COMPACT: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d{4})(\d{2})(\d{2})$", ""));
static NUMERIC: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(\d{1,2})[-/.](\d{1,2})[-/.](\d{2,4})$", ""));
static DAY_MONTH_NAME: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^(\d{1,2})[-/ ]([A-Za-z]{3})[A-Za-z]*\.?[-/ ,]+(\d{2,4})$",
        "",
    )
});
static MONTH_NAME_DAY: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^([A-Za-z]{3})[A-Za-z]*\.?[ -](\d{1,2}),?[ -]+(\d{4})$",
        "",
    )
});

fn n(c: &regex::Captures<'_>, i: usize) -> i64 {
    c[i].parse().unwrap_or(0)
}

/// A date cell as YYYY-MM-DD. day_first settles 03/04/2026 (3 April rather than March 4).
pub fn date(cell: &str, day_first: bool) -> Option<String> {
    let s = TIME.replace(js::trim(cell), "");
    if let Some(m) = ISO.captures(&s) {
        return ymd(n(&m, 1), n(&m, 2), n(&m, 3));
    }
    if let Some(m) = COMPACT.captures(&s) {
        return ymd(n(&m, 1), n(&m, 2), n(&m, 3));
    }
    if let Some(m) = NUMERIC.captures(&s) {
        return if day_first {
            ymd(n(&m, 3), n(&m, 2), n(&m, 1))
        } else {
            ymd(n(&m, 3), n(&m, 1), n(&m, 2))
        };
    }
    if let Some(m) = DAY_MONTH_NAME.captures(&s)
        && let Some(month) = month_number(&m[2])
    {
        return ymd(n(&m, 3), month, n(&m, 1));
    }
    if let Some(m) = MONTH_NAME_DAY.captures(&s)
        && let Some(month) = month_number(&m[1])
    {
        return ymd(n(&m, 3), month, n(&m, 2));
    }
    None
}

static BRACKETED: LazyLock<Regex> = LazyLock::new(|| re(r"^\(.*\)$", ""));
static MINUS_OR_DR: LazyLock<Regex> = LazyLock::new(|| re(r"^-|-$|\bDR\b", "i"));
static CR: LazyLock<Regex> = LazyLock::new(|| re(r"\bCR\b", "i"));
static NOT_FIGURES: LazyLock<Regex> = LazyLock::new(|| re(r"[^0-9.,]", ""));
static DECIMAL_COMMA: LazyLock<Regex> = LazyLock::new(|| re(r",\d{1,2}$", ""));

fn has_digit(s: &str) -> bool {
    s.bytes().any(|b| b.is_ascii_digit())
}

/// An amount cell as a number, or `None`. Reads "1,234.56", "1.234,56", "(12.00)", "-$5", "12.00 CR", "5-".
pub fn amount(cell: &str) -> Option<f64> {
    let s = js::trim(cell);
    if s.is_empty() {
        return None;
    }
    let mut negative = BRACKETED.is_match(s) || MINUS_OR_DR.is_match(s);
    if CR.is_match(s) {
        negative = false;
    }
    let s = NOT_FIGURES.replace_all(s, "").into_owned();
    if !has_digit(&s) {
        return None;
    }
    let (comma, dot) = (s.rfind(','), s.rfind('.'));
    let s = if comma.is_some() && comma > dot && DECIMAL_COMMA.is_match(&s) {
        s.replace('.', "").replacen(',', ".", 1) // 1.234,56
    } else {
        s.replace(',', "")
    };
    let n = js::str_to_number(&s);
    n.is_finite().then_some(if negative { -n } else { n })
}

// ---------- working out the columns ----------

/// Column headings, in the languages banks most often export in.
const NAMES: &[(&str, &str, &str)] = &[
    (
        "date",
        r#"^(transaction |posting |posted |booking |value |trans\.? )?date$|^date |^posted$|datum|buchungstag|valuta|^fecha|^data( |$)|^dato$|^pvm$"#,
        "i",
    ),
    (
        "description",
        r#"description|payee|merchant|^name$|details|narrative|memo|particulars|reference|libell|^text$|verwendungszweck|buchungstext|beschreibung|concepto|descripci|descrizione|omschrijving|opis|beskrivning|tekst"#,
        "i",
    ),
    (
        "amount",
        r#"^amount|amount$|^value$|montant|betrag|^sum$|importe|importo|bedrag|kwota|belopp|bel[øo]p"#,
        "i",
    ),
    (
        "debit",
        r#"debit|withdraw|paid out|money out|^out$|charge|d[ée]bit|^soll$|lastschrift|ausgang|sortie|cargo|uscite|^af$|^uit$"#,
        "i",
    ),
    (
        "credit",
        r#"credit|deposit|paid in|money in|^in$|cr[ée]dit|^haben$|gutschrift|eingang|entr[ée]e|abono|entrate|^bij$"#,
        "i",
    ),
    ("category", r#"^categor|^kategori"#, "i"),
];

static HEADINGS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    NAMES
        .iter()
        .map(|(kind, pattern, flags)| (*kind, re(pattern, flags)))
        .collect()
});
static LETTER: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z]", ""));
static TWO_LETTERS: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z]{2}", ""));
static CENTS: LazyLock<Regex> = LazyLock::new(|| re(r"[.,]\d{2}\b", ""));
static WHOLE: LazyLock<Regex> = LazyLock::new(|| re(r"^-?\(?\$?\d+\)?$", ""));
static DAY_OR_MONTH: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(\d{1,2})[-/.](\d{1,2})[-/.]\d{2,4}", ""));

fn heading(kind: &str) -> &'static Regex {
    &HEADINGS
        .iter()
        .find(|(k, _)| *k == kind)
        .expect("a known kind of column")
        .1
}

/// Which column holds what. -1: none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    pub date: i64,
    pub description: i64,
    pub amount: i64,
    pub debit: i64,
    pub credit: i64,
    pub category: i64,
}

impl Columns {
    pub fn to_json(&self) -> Value {
        json!({ "date": self.date, "description": self.description, "amount": self.amount, "debit": self.debit, "credit": self.credit, "category": self.category })
    }

    fn slot(&mut self, kind: &str) -> &mut i64 {
        match kind {
            "date" => &mut self.date,
            "description" => &mut self.description,
            "amount" => &mut self.amount,
            "debit" => &mut self.debit,
            "credit" => &mut self.credit,
            _ => &mut self.category,
        }
    }
}

pub struct Detected {
    pub header: bool,
    pub headers: Vec<String>,
    pub columns: Columns,
    /// `None`: the dates in this file read the same either way, so the person is asked.
    pub day_first: Option<bool>,
    pub flip: bool,
    pub width: usize,
}

fn cell(row: &[String], col: i64) -> &str {
    usize::try_from(col)
        .ok()
        .and_then(|i| row.get(i))
        .map_or("", String::as_str)
}

// The share of the filled-in cells of a column that pass a test.
fn share(col: usize, test: impl Fn(&str) -> bool, list: &[Vec<String>]) -> f64 {
    let cells: Vec<&str> = list
        .iter()
        .filter_map(|r| r.get(col))
        .map(String::as_str)
        .filter(|c| !c.is_empty())
        .collect();
    if cells.is_empty() {
        0.0
    } else {
        cells.iter().filter(|c| test(c)).count() as f64 / cells.len() as f64
    }
}

/// rows: what `parse` returned. Returns what each column is, and how to read the dates and the signs.
pub fn detect(rows: &[Vec<String>]) -> Detected {
    let empty = Vec::new();
    let first = rows.first().unwrap_or(&empty);
    let width = rows.iter().take(60).map(Vec::len).max().unwrap_or(0);
    let is_date = |c: &str| date(c, false).is_some() || date(c, true).is_some();
    let has_header = !first.iter().any(|c| is_date(c)) && first.iter().any(|c| LETTER.is_match(c));
    let data = if has_header {
        rows.get(1..).unwrap_or(&[])
    } else {
        rows
    };
    let sample = &data[..data.len().min(200)];
    let mut cols = Columns {
        date: -1,
        description: -1,
        amount: -1,
        debit: -1,
        credit: -1,
        category: -1,
    };
    if has_header {
        for (i, h) in first.iter().enumerate() {
            for (kind, pattern) in HEADINGS.iter() {
                if *cols.slot(kind) < 0
                    && pattern.is_match(js::trim(h))
                    && !(*kind == "amount"
                        && (heading("debit").is_match(h) || heading("credit").is_match(h)))
                {
                    *cols.slot(kind) = i as i64;
                }
            }
        }
    }
    let is_num = |c: &str| amount(c).is_some() && has_digit(c) && !is_date(c);
    let taken = |cols: &Columns, i: usize| {
        i as i64 == cols.date
            || i as i64 == cols.amount
            || i as i64 == cols.debit
            || i as i64 == cols.credit
    };
    if cols.date < 0 {
        cols.date = (0..width)
            .find(|i| share(*i, is_date, sample) > 0.8)
            .map_or(-1, |i| i as i64);
    }
    if cols.amount < 0 && (cols.debit < 0 || cols.credit < 0) {
        // No named amount: the number column whose values look most like money (not a balance that only grows, not an id).
        let nums: Vec<usize> = (0..width)
            .filter(|i| {
                *i as i64 != cols.date
                    && share(*i, is_num, sample) > 0.7
                    && share(*i, |c| CENTS.is_match(c) || WHOLE.is_match(c), sample) > 0.5
            })
            .collect();
        // Two number columns that are never both filled in on one row are money out and money in.
        let filled = |r: &[String], i: usize| amount(cell(r, i as i64)).is_some_and(|v| v != 0.0);
        let mut pair = None;
        'search: for x in 0..nums.len() {
            for y in x + 1..nums.len() {
                let both = sample
                    .iter()
                    .filter(|r| filled(r, nums[x]) && filled(r, nums[y]))
                    .count();
                let either = sample
                    .iter()
                    .filter(|r| filled(r, nums[x]) || filled(r, nums[y]))
                    .count();
                let gaps = sample
                    .iter()
                    .filter(|r| filled(r, nums[x]) != filled(r, nums[y]))
                    .count();
                if both == 0
                    && either > 0
                    && gaps == either
                    && sample.iter().any(|r| !filled(r, nums[x]))
                    && sample.iter().any(|r| !filled(r, nums[y]))
                {
                    pair = Some((nums[x], nums[y]));
                    break 'search;
                }
            }
        }
        if cols.debit >= 0 || cols.credit >= 0 {
            // one of a pair was named: leave the other to the person
        } else if let Some((out, into)) = pair {
            cols.debit = out as i64;
            cols.credit = into as i64;
        } else if let Some(first) = nums.first() {
            cols.amount = *first as i64;
        }
    }
    if cols.description < 0 {
        let mut texty: Vec<usize> = (0..width)
            .filter(|i| {
                !taken(&cols, *i)
                    && share(*i, |c| TWO_LETTERS.is_match(c) && !is_date(c), sample) > 0.6
            })
            .collect();
        let len = |i: usize| -> usize { sample.iter().map(|r| js::len(cell(r, i as i64))).sum() };
        texty.sort_by_key(|i| std::cmp::Reverse(len(*i)));
        cols.description = texty.first().map_or(-1, |i| *i as i64);
    }
    // Day first or month first: decided by any date that can only be read one way.
    let mut day_first = Some(false);
    if cols.date >= 0 {
        let cells: Vec<(i64, i64)> = sample
            .iter()
            .filter_map(|r| {
                DAY_OR_MONTH
                    .captures(cell(r, cols.date))
                    .map(|m| (n(&m, 1), n(&m, 2)))
            })
            .collect();
        if cells.iter().any(|m| m.0 > 12) {
            day_first = Some(true);
        } else if !cells.iter().any(|m| m.1 > 12) && !cells.is_empty() {
            day_first = None; // cannot tell from this file
        }
    }
    // With one amount column, spending is whichever sign most rows have: people pay more often than they are paid.
    let mut flip = false;
    if cols.amount >= 0 {
        let vals: Vec<f64> = sample
            .iter()
            .filter_map(|r| amount(cell(r, cols.amount)))
            .filter(|v| *v != 0.0)
            .collect();
        flip = !vals.is_empty()
            && vals.iter().filter(|v| **v > 0.0).count() as f64 > vals.len() as f64 * 0.6;
    }
    let headers = if has_header {
        first.clone()
    } else {
        (0..width).map(|i| format!("Column {}", i + 1)).collect()
    };
    Detected {
        header: has_header,
        headers,
        columns: cols,
        day_first,
        flip,
        width,
    }
}

// ---------- rows -> transactions ----------

/// `detect`'s answer, with the person's corrections.
pub struct Options {
    pub header: bool,
    pub columns: Columns,
    pub day_first: bool,
    pub flip: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub date: String,
    pub name: String,
    pub amount: f64,
    pub category: String,
}

pub struct Read {
    pub rows: Vec<Row>,
    /// The line numbers of rows that could not be read.
    pub skipped: Vec<usize>,
}

pub fn read(rows: &[Vec<String>], options: &Options) -> Read {
    let c = &options.columns;
    let data = if options.header {
        rows.get(1..).unwrap_or(&[])
    } else {
        rows
    };
    let (mut out, mut bad) = (Vec::new(), Vec::new());
    for (i, r) in data.iter().enumerate() {
        let d = if c.date >= 0 {
            date(cell(r, c.date), options.day_first)
        } else {
            None
        };
        let mut v = None;
        if c.amount >= 0 {
            v = amount(cell(r, c.amount)).map(|v| if options.flip { -v } else { v });
        } else {
            let out_ = if c.debit >= 0 {
                amount(cell(r, c.debit))
            } else {
                None
            };
            let in_ = if c.credit >= 0 {
                amount(cell(r, c.credit))
            } else {
                None
            };
            if let Some(o) = out_.filter(|o| *o != 0.0) {
                v = Some(-o.abs());
            } else if let Some(i) = in_.filter(|i| *i != 0.0) {
                v = Some(i.abs());
            }
        }
        let name = if c.description >= 0 {
            js::cut(js::trim(&js::squash(cell(r, c.description))), 140).to_string()
        } else {
            String::new()
        };
        match (d, v) {
            (Some(d), Some(v)) if v != 0.0 && !name.is_empty() => {
                let category = if c.category >= 0 {
                    js::cut(js::trim(&js::squash(cell(r, c.category))), 60).to_string()
                } else {
                    String::new()
                };
                out.push(Row {
                    id: String::new(),
                    date: d,
                    name,
                    amount: js::round2(v),
                    category,
                });
            }
            _ => {
                if r.iter().any(|x| !x.is_empty()) {
                    bad.push(i + if options.header { 2 } else { 1 });
                }
            }
        }
    }
    Read {
        rows: out,
        skipped: bad,
    }
}

/// A steady id for each row, so importing the same file twice (or two exports that overlap) adds nothing
/// twice: the account, the date, the amount, the description, and which of several identical rows it is.
pub fn with_ids(account: &str, mut rows: Vec<Row>) -> Vec<Row> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for r in &mut rows {
        let key = format!(
            "{}|{}|{}",
            r.date,
            js::fixed2(r.amount),
            r.name.to_lowercase()
        );
        let count = seen.entry(key.clone()).or_insert(0);
        *count += 1;
        let digest = Sha256::digest(format!("{account}|{key}|{count}").as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        r.id = format!("csv-{}", &hex[..20]);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(found: &Detected) -> Options {
        Options {
            header: found.header,
            columns: found.columns,
            day_first: found.day_first.unwrap_or(false),
            flip: found.flip,
        }
    }

    #[test]
    fn dates_in_the_forms_banks_write_them() {
        assert_eq!(date("2026-12-05", false).as_deref(), Some("2026-12-05"));
        assert_eq!(
            date("2026/1/5 14:22:01", false).as_deref(),
            Some("2026-01-05")
        );
        assert_eq!(
            date("2026-12-05T08:00:00Z", false).as_deref(),
            Some("2026-12-05")
        );
        assert_eq!(date("20261205", false).as_deref(), Some("2026-12-05"));
        assert_eq!(date("03/04/2026", false).as_deref(), Some("2026-03-04"));
        assert_eq!(date("03/04/2026", true).as_deref(), Some("2026-04-03"));
        assert_eq!(date("03.12.26", true).as_deref(), Some("2026-12-03"));
        assert_eq!(date("5 Dec 2026", false).as_deref(), Some("2026-12-05"));
        assert_eq!(date("05-December-26", false).as_deref(), Some("2026-12-05"));
        assert_eq!(date("Dec. 5, 2026", false).as_deref(), Some("2026-12-05"));
        assert_eq!(
            date("December 5 2026", false).as_deref(),
            Some("2026-12-05")
        );
        assert_eq!(date("01/02/85", false).as_deref(), Some("1985-01-02"));
        assert_eq!(date("2026-02-30", false), None);
        assert_eq!(date("31/31/2026", true), None);
        assert_eq!(date("not a date", false), None);
        assert_eq!(date("", false), None);
    }

    #[test]
    fn amounts_in_the_forms_banks_write_them() {
        assert_eq!(amount("1,234.56"), Some(1234.56));
        assert_eq!(amount("1.234,56"), Some(1234.56));
        assert_eq!(amount("2.150,00"), Some(2150.0));
        assert_eq!(amount("4,80"), Some(4.8));
        assert_eq!(amount("(12.00)"), Some(-12.0));
        assert_eq!(amount("-$5"), Some(-5.0));
        assert_eq!(amount("12.00 CR"), Some(12.0));
        assert_eq!(amount("-12.00 cr"), Some(12.0));
        assert_eq!(amount("12.00 DR"), Some(-12.0));
        assert_eq!(amount("5-"), Some(-5.0));
        assert_eq!(amount("1,500"), Some(1500.0));
        assert_eq!(amount("€ 3,5"), Some(3.5));
        assert_eq!(amount(""), None);
        assert_eq!(amount("n/a"), None);
        assert_eq!(amount("1.2.3"), None);
        assert_eq!(amount("DRAFT 5"), Some(5.0));
    }

    #[test]
    fn a_plain_file_with_a_heading_row() {
        let text = "Date,Description,Amount\n2026-12-01,Mystery Shop 12,-20.00\n2026-12-02,\"Greenleaf Market, Main St\",-35.10\n2026-12-03,Salary ACME,1500\nnot a date,Broken row,5\n";
        let parsed = parse(text);
        assert_eq!(parsed.separator, ',');
        let found = detect(&parsed.rows);
        assert!(found.header);
        assert_eq!(
            found.columns,
            Columns {
                date: 0,
                description: 1,
                amount: 2,
                debit: -1,
                credit: -1,
                category: -1
            }
        );
        assert_eq!(
            (found.day_first, found.flip, found.width),
            (Some(false), false, 3)
        );
        let got = read(&parsed.rows, &options(&found));
        assert_eq!(got.skipped, [5]);
        let rows = with_ids("csv-my-bank", got.rows);
        assert_eq!(
            rows.iter()
                .map(|r| (r.date.as_str(), r.name.as_str(), r.amount))
                .collect::<Vec<_>>(),
            [
                ("2026-12-01", "Mystery Shop 12", -20.0),
                ("2026-12-02", "Greenleaf Market, Main St", -35.1),
                ("2026-12-03", "Salary ACME", 1500.0)
            ]
        );
        // The ids the original gives these rows, so a file imported before is recognised again.
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            [
                "csv-304d97dc6fafcd01a202",
                "csv-f666faebb85db0a0b846",
                "csv-807f44d4bdb6d7fd5a23"
            ]
        );
    }

    #[test]
    fn semicolons_day_first_dates_decimal_commas_and_two_amount_columns() {
        let parsed = parse(
            "Buchungstag;Verwendungszweck;Soll;Haben\n03.12.2026;Bäckerei Krume;4,80;\n31.12.2026;Gehalt;;2.150,00\n",
        );
        assert_eq!(parsed.separator, ';');
        let found = detect(&parsed.rows);
        assert_eq!(
            found.columns,
            Columns {
                date: 0,
                description: 1,
                amount: -1,
                debit: 2,
                credit: 3,
                category: -1
            }
        );
        assert_eq!(found.day_first, Some(true));
        let got = read(&parsed.rows, &options(&found));
        assert_eq!(
            got.rows
                .iter()
                .map(|r| (r.date.as_str(), r.name.as_str(), r.amount))
                .collect::<Vec<_>>(),
            [
                ("2026-12-03", "Bäckerei Krume", -4.8),
                ("2026-12-31", "Gehalt", 2150.0)
            ]
        );
    }

    #[test]
    fn no_headings_spending_as_positive_numbers_and_dates_that_could_be_either() {
        let parsed = parse(
            "01/02/2026\tCoffee\t3.50\t100.00\r\n03/02/2026\tLunch\t12.00\t88.00\r\n04/02/2026\tRefund\t-5.00\t93.00\r\n05/02/2026\tBooks\t20.00\t73.00\r\n",
        );
        assert_eq!(parsed.separator, '\t');
        let found = detect(&parsed.rows);
        assert!(!found.header);
        assert_eq!(
            found.headers,
            ["Column 1", "Column 2", "Column 3", "Column 4"]
        );
        assert_eq!(
            (
                found.columns.date,
                found.columns.description,
                found.columns.amount
            ),
            (0, 1, 2)
        );
        assert_eq!((found.day_first, found.flip), (None, true));
    }

    #[test]
    fn quoted_cells_keep_their_commas_quotes_and_line_breaks() {
        let parsed = parse("\u{feff}a,b\n\"x, \"\"y\"\"\",\"line one\nline two\"\n\n ,\n");
        assert_eq!(
            parsed.rows,
            [
                vec!["a".to_string(), "b".to_string()],
                vec!["x, \"y\"".to_string(), "line one\nline two".to_string()]
            ]
        );
    }
}
