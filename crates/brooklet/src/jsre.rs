//! The patterns the app matches descriptions, column headings and model replies with were written
//! for JavaScript, and a few things mean something slightly different there: a word boundary, a
//! digit and a word character only ever look at plain ASCII, white space is JavaScript's own list,
//! a dot stops at any kind of line break, and ignoring case never lets a plain letter match an odd
//! look-alike. `re` takes a pattern exactly as it is written in JavaScript and builds one that
//! behaves the same here, so the patterns in this crate can be read side by side with the originals.
//!
//! Look-ahead is not handled (the two rules that need it are written out by hand in rules.rs).

use regex::Regex;

const SPACE: &str = r"\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}";
const BREAKS: &str = r"\n\r\x{2028}\x{2029}";

/// Builds a pattern written for JavaScript. `flags` is JavaScript's too: only `i` changes what is
/// built (`g` is a matter of which replace call is used).
pub fn re(pattern: &str, flags: &str) -> Regex {
    let translated = translate(pattern, flags.contains('i'));
    Regex::new(&translated)
        .unwrap_or_else(|e| panic!("pattern /{pattern}/{flags} did not translate: {e}"))
}

fn lit(c: char) -> String {
    format!(r"\x{{{:x}}}", c as u32)
}

// The characters that count as the same one when case is ignored.
fn cases(c: char) -> Vec<char> {
    let mut out = vec![c];
    if c.is_ascii_alphabetic() {
        out.push(if c.is_ascii_lowercase() {
            c.to_ascii_uppercase()
        } else {
            c.to_ascii_lowercase()
        });
    } else if !c.is_ascii() {
        let mut up = c.to_uppercase();
        if let (Some(u), None) = (up.next(), up.next())
            && !u.is_ascii()
        {
            if u != c {
                out.push(u);
            }
            let mut low = u.to_lowercase();
            if let (Some(l), None) = (low.next(), low.next())
                && !l.is_ascii()
                && !out.contains(&l)
            {
                out.push(l);
            }
        }
    }
    out
}

// Reads what follows a backslash. Returns the character it stands for, or a ready-made class body.
enum Escape {
    Char(char),
    Class(&'static str, bool), // what goes inside the brackets, and whether it is the negated form
    Boundary,
}

fn escape(chars: &[char], i: &mut usize, pattern: &str) -> Escape {
    let c = chars[*i];
    *i += 1;
    let hex = |i: &mut usize, n: usize| -> char {
        let digits: String = chars[*i..*i + n].iter().collect();
        *i += n;
        char::from_u32(
            u32::from_str_radix(&digits, 16)
                .unwrap_or_else(|_| panic!("bad escape in /{pattern}/")),
        )
        .unwrap_or_else(|| panic!("bad escape in /{pattern}/"))
    };
    match c {
        'd' => Escape::Class("0-9", false),
        'D' => Escape::Class("0-9", true),
        'w' => Escape::Class("A-Za-z0-9_", false),
        'W' => Escape::Class("A-Za-z0-9_", true),
        's' => Escape::Class(SPACE, false),
        'S' => Escape::Class(SPACE, true),
        'b' => Escape::Boundary,
        'n' => Escape::Char('\n'),
        'r' => Escape::Char('\r'),
        't' => Escape::Char('\t'),
        'f' => Escape::Char('\u{c}'),
        'v' => Escape::Char('\u{b}'),
        '0' => Escape::Char('\0'),
        'x' => Escape::Char(hex(i, 2)),
        'u' => Escape::Char(hex(i, 4)),
        c if c.is_ascii_alphanumeric() => panic!("escape \\{c} in /{pattern}/ is not handled"),
        c => Escape::Char(c),
    }
}

fn translate(pattern: &str, ignore_case: bool) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let one = |out: &mut String, c: char| {
        let all = if ignore_case { cases(c) } else { vec![c] };
        if all.len() == 1 {
            out.push_str(&lit(c));
        } else {
            out.push('[');
            all.iter().for_each(|x| out.push_str(&lit(*x)));
            out.push(']');
        }
    };
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\\' => match escape(&chars, &mut i, pattern) {
                Escape::Char(c) => one(&mut out, c),
                Escape::Class(body, negated) => {
                    out.push_str(if negated { "[^" } else { "[" });
                    out.push_str(body);
                    out.push(']');
                }
                Escape::Boundary => out.push_str(r"(?-u:\b)"),
            },
            '.' => {
                out.push_str("[^");
                out.push_str(BREAKS);
                out.push(']');
            }
            '[' => {
                let negated = chars.get(i) == Some(&'^');
                if negated {
                    i += 1;
                }
                let mut body = String::new();
                let mut wants_everything = (false, false); // [\s\S]
                let mut items = 0;
                while i < chars.len() && chars[i] != ']' {
                    items += 1;
                    let mut c = chars[i];
                    i += 1;
                    if c == '\\' {
                        match escape(&chars, &mut i, pattern) {
                            Escape::Char(x) => c = x,
                            Escape::Class(inner, false) => {
                                if inner == SPACE {
                                    wants_everything.0 = true;
                                }
                                body.push_str(inner);
                                continue;
                            }
                            Escape::Class(inner, true) if inner == SPACE => {
                                wants_everything.1 = true;
                                continue;
                            }
                            Escape::Class(..) => panic!(
                                "a negated class inside brackets in /{pattern}/ is not handled"
                            ),
                            Escape::Boundary => c = '\u{8}',
                        }
                    }
                    // A range such as a-z: both ends, and with case ignored the other case too.
                    if chars.get(i) == Some(&'-') && chars.get(i + 1).is_some_and(|n| *n != ']') {
                        i += 1;
                        let mut end = chars[i];
                        i += 1;
                        if end == '\\' {
                            match escape(&chars, &mut i, pattern) {
                                Escape::Char(x) => end = x,
                                _ => panic!("a range in /{pattern}/ is not handled"),
                            }
                        }
                        body.push_str(&format!("{}-{}", lit(c), lit(end)));
                        if ignore_case && c.is_ascii_lowercase() && end.is_ascii_lowercase() {
                            body.push_str(&format!(
                                "{}-{}",
                                lit(c.to_ascii_uppercase()),
                                lit(end.to_ascii_uppercase())
                            ));
                        } else if ignore_case && c.is_ascii_uppercase() && end.is_ascii_uppercase()
                        {
                            body.push_str(&format!(
                                "{}-{}",
                                lit(c.to_ascii_lowercase()),
                                lit(end.to_ascii_lowercase())
                            ));
                        }
                        continue;
                    }
                    let all = if ignore_case { cases(c) } else { vec![c] };
                    all.iter().for_each(|x| body.push_str(&lit(*x)));
                }
                i += 1; // the closing bracket
                if wants_everything == (true, true) && items == 2 && !negated {
                    out.push_str("(?s:.)");
                } else if wants_everything.1 {
                    panic!("\\S inside brackets in /{pattern}/ is not handled");
                } else {
                    out.push_str(if negated { "[^" } else { "[" });
                    out.push_str(&body);
                    out.push(']');
                }
            }
            '(' => {
                if chars.get(i) == Some(&'?') {
                    match chars.get(i + 1) {
                        Some(':') => {
                            out.push_str("(?:");
                            i += 2;
                        }
                        _ => panic!("look-around in /{pattern}/ is not handled"),
                    }
                } else {
                    out.push('(');
                }
            }
            ')' | '|' | '^' | '$' | '*' | '+' | '?' => out.push(c),
            '{' => {
                // A count such as {2,4} is passed on; anything else is a plain brace.
                let rest: String = chars[i..].iter().take_while(|x| **x != '}').collect();
                let is_count = !rest.is_empty()
                    && rest.chars().all(|x| x.is_ascii_digit() || x == ',')
                    && rest.chars().next().is_some_and(|x| x.is_ascii_digit())
                    && chars.get(i + rest.chars().count()) == Some(&'}');
                if is_count {
                    out.push('{');
                    out.push_str(&rest);
                    out.push('}');
                    i += rest.chars().count() + 1;
                } else {
                    out.push_str(&lit('{'));
                }
            }
            c => one(&mut out, c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::re;

    #[test]
    fn word_boundaries_and_classes_look_at_ascii_only() {
        // In JavaScript the letter after "t" is not a word character, so the boundary is there.
        assert!(re(r"\bpr[êe]t\b", "").is_match("un prêté"));
        // …and an accented letter at the end of a word leaves no boundary after it.
        assert!(!re(r"\bcaf[ée]\b", "").is_match("café crème"));
        assert!(re(r"\bcaf[ée]\b", "").is_match("cafe crème"));
        assert!(!re(r"^\d+$", "").is_match("١٢٣"));
        assert!(re(r"^\w+$", "").is_match("abc_09"));
        assert!(!re(r"^\w+$", "").is_match("été"));
        assert!(re(r"^\s+$", "").is_match("\u{feff}\u{a0} \t"));
        assert!(!re(r"^\s+$", "").is_match("\u{85}"));
    }

    #[test]
    fn ignoring_case_keeps_to_real_letter_pairs() {
        let r = re(r"d[ée]bit|^soll$", "i");
        assert!(r.is_match("DÉBIT"));
        assert!(r.is_match("Soll"));
        assert!(!re("sora", "i").is_match("\u{17f}ora")); // long s is not an s
        assert!(!re("k2", "i").is_match("\u{212a}2")); // the kelvin sign is not a k
        assert!(re(r"^[a-z0-9.-]+\.[a-z]{2,}$", "i").is_match("WWW.Example.COM"));
    }

    #[test]
    fn dots_brackets_and_counts() {
        assert!(!re("a.b", "").is_match("a\rb"));
        assert!(re(r"a[\s\S]*?b", "").is_match("a\n\r\nb"));
        assert_eq!(
            re(r"[#*]?\d[\d-]*", "").replace_all("shop #12-34 x", " "),
            "shop   x"
        );
        assert_eq!(
            re(r"[A-Za-z0-9_-]{24,}", "")
                .replace_all("key abcdefghijklmnopqrstuvwxyz0123 end", "…"),
            "key … end"
        );
        assert!(re(r"^https?:\/\/[^\s/]+(\/\S*)?$", "i").is_match("HTTP://127.0.0.1:4495/v1"));
        assert!(!re(r"^https?:\/\/[^\s/]+(\/\S*)?$", "i").is_match("ftp://nope"));
        assert!(re(r"apple\.com\/bill|google ?\*", "").is_match("google *play"));
        assert!(re(r"\x1b\[[0-9;]*m", "").is_match("\u{1b}[31m"));
        assert_eq!(
            re(r"[\u0000-\u001f<>]", "").replace_all("a\u{1}<b>\n", ""),
            "ab"
        );
    }
}
