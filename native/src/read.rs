//! What a shell command and its output say, without knowing the program. The twin of `src/read.ts`.
use regex_lite::Regex;
use std::sync::LazyLock;

/// JavaScript's idea of a blank, which the recorded answers go by. Inside a list of signs it is written `☐`.
pub(crate) const BLANK: &str = r"\s\u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";
macro_rules! re {
    ($name:ident, $text:expr) => {
        pub(crate) static $name: LazyLock<Regex> = LazyLock::new(|| {
            let b = $crate::read::BLANK;
            Regex::new(&$text.replace("\\s", &format!("[{b}]")).replace("\\S", &format!("[^{b}]")).replace('☐', b)).expect("our own pattern")
        });
    };
}
pub(crate) use re;
pub fn blank(c: char) -> bool {
    c.is_whitespace() && c != '\u{85}' || c == '\u{feff}'
}
pub fn trim(t: &str) -> &str {
    t.trim_matches(blank)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub text: String,
    /// What stands before it: nothing, `|`, `&&`, `||` or `;`.
    pub join: &'static str,
}
re!(LOOP, r"(^|[\n;&|]\s*)(for|while|until|if|case|function|select)\s");
/// The word that ends a here-document whose sign stands at the start, and how long the sign is.
fn here(t: &[char]) -> Option<(String, usize)> {
    let mut i = 2;
    if t.get(..2)? != ['<', '<'] {
        return None;
    }
    i += (t.get(i) == Some(&'-')) as usize;
    while t.get(i).is_some_and(|c| blank(*c)) {
        i += 1;
    }
    let quote = t.get(i).filter(|c| matches!(c, '"' | '\'')).copied();
    i += quote.is_some() as usize;
    let word: String = t[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')).collect();
    i += word.len();
    if word.is_empty() || quote.is_some() && t.get(i) != quote.as_ref() {
        return None;
    }
    Some((word, i + quote.is_some() as usize))
}
/// A command line cut where the shell cuts it. Quotes, brackets and here-documents hold; a loop or a condition stays whole.
pub fn steps(line: &str) -> Vec<Stop> {
    let whole = trim(line);
    if LOOP.is_match(whole) {
        return vec![Stop { text: whole.into(), join: "" }];
    }
    let t: Vec<char> = whole.chars().collect();
    let mut out = vec![Stop { text: String::new(), join: "" }];
    let (mut quote, mut deep, mut ends, mut i) = (None, 0u32, Vec::<String>::new(), 0);
    let find = |c: char, from: usize| t.iter().skip(from).position(|x| *x == c).map_or(t.len(), |n| n + from);
    while i < t.len() {
        let c = t[i];
        let mut size = 1;
        if c == '\\' && quote != Some('\'') {
            size = 2;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if matches!(c, '"' | '\'' | '`') {
            quote = Some(c);
        } else if matches!(c, '(' | '{') {
            deep += 1;
        } else if matches!(c, ')' | '}') {
            deep = deep.saturating_sub(1);
        } else if c == '#' && (i == 0 || blank(t[i - 1])) {
            i = find('\n', i);
            continue;
        } else if c == '<' && (i == 0 || t[i - 1] != '<')
            && let Some((end, long)) = here(&t[i..])
        {
            ends.push(end);
            size = long;
        } else if c == '<' {
        } else if c == '\n' && !ends.is_empty() {
            // The text of a here-document runs to the line that names its end.
            let mut to = i;
            for end in ends.drain(..) {
                loop {
                    let at = to + 1;
                    to = find('\n', at);
                    if to >= t.len() || trim(&t[at..to].iter().collect::<String>()) == end {
                        break;
                    }
                }
            }
            size = to - i;
        } else if deep == 0 {
            let two = t.get(i + 1) == Some(&c);
            let join = match c {
                '&' if two => "&&",
                '|' if two => "||",
                '|' => "|",
                '\n' | ';' => ";",
                _ => "",
            };
            if !join.is_empty() {
                out.push(Stop { text: String::new(), join });
                i += join.len();
                continue;
            }
        }
        let to = (i + size).min(t.len());
        out.last_mut().expect("never empty").text.extend(&t[i..to]);
        i = to;
    }
    let mut out: Vec<Stop> = out.into_iter().map(|s| Stop { text: trim(&s.text).into(), ..s }).filter(|s| !s.text.is_empty()).collect();
    if let Some(first) = out.first_mut() {
        first.join = "";
    }
    out
}

re!(MISSING, r"(?i)command not found|is not recognized as");
re!(BAD, r"(?i)command not found|is not recognized|no such file|permission denied|^\s*(error|fatal|panic|traceback)\b|\berror(\[\w+\])?:|^\s*(✖|✗|×|not ok)\s|AssertionError|\bfailed\b");
re!(NONE_BAD, r"(?i)\b0 (failed|errors?)\b");
re!(PASS, r"^\s*(✔|✓|√|ok)\s+");
re!(FAIL, r"^\s*(✖|✗|×|not ok)\s+");
re!(FACT, r"^\s*(\S.{1,50}?):\s{2,}(\S.*)$");
re!(SIZE, r"(?i)^\s*(\S*[a-z]\S*)\s+([\d.,]+\s?[kmgt]?i?b)\b");
re!(BYTES, r"(?i)^([\d.,]+)\s?([kmgt]?)i?b?$");
re!(NUMBER, r"^[\d.,]+");
re!(RULE, r"^[-=]+$");

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(Vec<String>),
    Bad { text: String, times: usize },
    Facts(Vec<(String, String)>),
    Table { head: Vec<String>, rows: Vec<Vec<String>> },
    Checks(Vec<(String, bool)>),
    /// Name, size as printed, and as a number to compare with others.
    Sizes(Vec<(String, String, f64)>),
}

/// `15,571 MB` as a number to compare with others.
pub fn bytes(text: &str) -> Option<f64> {
    let c = BYTES.captures(trim(text)).filter(|_| text.contains(|c: char| c.is_ascii_alphabetic()))?;
    let unit = match c[2].to_ascii_lowercase().as_str() {
        "k" => 1e3,
        "m" => 1e6,
        "g" => 1e9,
        "t" => 1e12,
        _ => 1.0,
    };
    let n = c[1].replace(',', "");
    if n.is_empty() { Some(0.0) } else { n.parse::<f64>().ok().map(|n| n * unit) }
}

/// Columns are where every line of the block is blank.
fn table(lines: &[&str]) -> Option<Part> {
    let grid: Vec<Vec<char>> = lines.iter().map(|l| l.chars().collect()).collect();
    let wide = grid.iter().map(Vec::len).max()?;
    let (mut cuts, mut from) = (vec![], None);
    for x in 0..=wide {
        let ink = x < wide && grid.iter().any(|l| l.get(x).is_some_and(|c| *c != ' '));
        match (ink, from) {
            (true, None) => from = Some(x),
            (false, Some(a)) => {
                cuts.push((a, x));
                from = None;
            }
            _ => {}
        }
    }
    let cell = |l: &Vec<char>, (a, b): (usize, usize)| trim(&l[a.min(l.len())..b.min(l.len())].iter().collect::<String>()).to_string();
    let mut rows: Vec<Vec<String>> = grid.iter().map(|l| cuts.iter().map(|c| cell(l, *c)).collect()).collect();
    // A heading of two words is no second column.
    for k in (1..cuts.len()).rev() {
        if rows[1..].iter().all(|r| r[k].is_empty()) {
            let more = rows[0].remove(k);
            rows[0][k - 1] = format!("{} {more}", rows[0][k - 1]);
            rows[1..].iter_mut().for_each(|r| drop(r.remove(k)));
        }
    }
    rows.retain(|r| !r.iter().all(|c| RULE.is_match(c)));
    if rows.len() < 2 || rows[0].len() < 3 || rows.iter().flatten().any(String::is_empty) {
        return None;
    }
    // Headings are words above a column of numbers; without one it is only text that lines up.
    let digit = |c: &str| c.contains(|c: char| c.is_ascii_digit());
    let head = rows[0].iter().all(|c| !NUMBER.is_match(c)) && (0..rows[0].len()).any(|i| rows[1..].iter().all(|r| digit(&r[i])) && !digit(&rows[0][i]));
    head.then(|| Part::Table { head: rows.remove(0), rows })
}

/// `failed`: only then is a line that speaks of an error taken for one; a search may well print such lines.
pub fn read(text: &str, failed: bool) -> Vec<Part> {
    let lines: Vec<&str> = text.trim_end_matches(blank).split('\n').collect();
    let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // shortcut: very long output is only text; read its end alone if that is ever missed.
    if lines.len() > 3000 {
        return vec![Part::Text(own(&lines))];
    }
    let bad = |l: &str| MISSING.is_match(l) || failed && BAD.is_match(l) && !NONE_BAD.is_match(l);
    let check = |l: &str| PASS.is_match(l) || FAIL.is_match(l);
    let mut out: Vec<Part> = vec![];
    fn words(out: &mut Vec<Part>, l: Vec<String>) {
        if let Some(Part::Text(last)) = out.last_mut() {
            last.extend(l);
        } else if l.iter().any(|x| !trim(x).is_empty()) {
            out.push(Part::Text(l));
        }
    }
    let mut i = 0;
    while i < lines.len() {
        let run = |is: &dyn Fn(&str) -> bool| lines[i..].iter().position(|l| !is(l)).map_or(lines.len(), |n| n + i);
        let j = run(&check);
        if j - i >= 2 {
            let one = |x: &&str| (FAIL.replace(&PASS.replace(x, ""), "").into_owned(), PASS.is_match(x));
            out.push(Part::Checks(lines[i..j].iter().map(one).collect()));
            i = j;
            continue;
        }
        let j = run(&|l| SIZE.is_match(l));
        if j - i >= 3 {
            let one = |l: &&str| SIZE.captures(l).map(|c| (c[1].to_string(), c[2].to_string(), bytes(&c[2]).unwrap_or(f64::NAN)));
            out.push(Part::Sizes(lines[i..j].iter().filter_map(one).collect()));
            i = j;
            continue;
        }
        let j = run(&|l| FACT.is_match(l));
        if j - i >= 2 {
            out.push(Part::Facts(lines[i..j].iter().filter_map(|l| FACT.captures(l)).map(|c| (c[1].to_string(), c[2].to_string())).collect()));
            i = j;
            continue;
        }
        if bad(lines[i]) {
            let j = run(&|l| l == lines[i]);
            out.push(Part::Bad { text: trim(&FAIL.replace(lines[i], "")).into(), times: j - i });
            i = j;
            continue;
        }
        let j = run(&|l| !trim(l).is_empty() && !bad(l) && !FACT.is_match(l)).max(i + 1);
        // A line or two may stand above the headings.
        if let Some((k, found)) = (i..i + 3).take_while(|k| j >= k + 3).find_map(|k| table(&lines[k..j]).map(|t| (k, t))) {
            if k > i {
                words(&mut out, own(&lines[i..k]));
            }
            out.push(found);
            i = j;
            continue;
        }
        // What the start of the block is not, its later lines may still be.
        let end = (i + 1..j).find(|e| check(lines[*e]) || SIZE.is_match(lines[*e])).unwrap_or(j);
        words(&mut out, own(&lines[i..end]));
        i = end;
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::{Value, json};
    /// What the web app answered, recorded with rust-anything: function, arguments, answer.
    pub fn recorded(text: &str, one: impl Fn(&str, &[Value]) -> Option<Value>) {
        let (mut ran, mut wrong) = (0, vec![]);
        for l in text.lines() {
            let c: Value = serde_json::from_str(l).unwrap();
            let Some(got) = one(c["fn"].as_str().unwrap(), c["args"].as_array().unwrap()) else { continue };
            ran += 1;
            if got != c["ok"] {
                wrong.push(format!("{} {}\n  want {}\n  got  {got}", c["fn"], c["args"], c["ok"]));
            }
        }
        assert!(wrong.is_empty() && ran > 150, "{} of {ran} differ\n{}", wrong.len(), wrong[..wrong.len().min(8)].join("\n"));
    }
    #[test]
    fn answers_as_the_web_app_does() {
        recorded(include_str!("../tests/recorded/read.jsonl"), |f, a| {
            let t = a[0].as_str()?;
            Some(match f {
                "steps" => steps(t).iter().map(|s| json!({ "text": s.text, "join": s.join })).collect(),
                "bytes" => bytes(t).map_or(json!({ "$num": "NaN" }), |b| if b.fract() == 0.0 { json!(b as i64) } else { json!(b) }),
                _ => {
                    let part = |p: Part| match p {
                        Part::Text(l) => json!({ "t": "text", "lines": l }),
                        Part::Bad { text, times } => json!({ "t": "bad", "text": text, "times": times }),
                        Part::Facts(l) => json!({ "t": "facts", "list": l }),
                        Part::Table { head, rows } => json!({ "t": "table", "head": head, "rows": rows }),
                        Part::Checks(l) => json!({ "t": "checks", "list": l.iter().map(|(n, o)| json!({ "ok": o, "name": n })).collect::<Vec<_>>() }),
                        Part::Sizes(l) => json!({ "t": "sizes", "list": l.iter().map(|(n, s, b)| json!({ "name": n, "size": s, "bytes": *b as i64 })).collect::<Vec<_>>() }),
                    };
                    read(t, a.get(1).is_some_and(|f| f == true)).into_iter().map(part).collect()
                }
            })
        });
    }
    #[test]
    fn what_the_recording_does_not_reach() {
        let cut = |t: &str| steps(t).into_iter().map(|s| format!("{}{}", s.join, s.text)).collect::<Vec<_>>();
        assert_eq!(cut("cd a && cat <<'EOF' > b\nx | y\nEOF\nls | head # not | this"), ["cd a", "&&cat <<'EOF' > b\nx | y\nEOF", ";ls", "|head"]);
        assert_eq!(cut("for i in 1 2; do echo $i; done"), ["for i in 1 2; do echo $i; done"]);
        let parts = read("Name        PID   MB\n----------- ----- ---\nnode.exe    120   88\nomp.exe     7     460\n\nHost Name:      DESK\nOS Name:        Windows", false);
        assert!(matches!(&parts[0], Part::Table { head, rows } if head == &["Name", "PID", "MB"] && rows.len() == 2));
        assert!(matches!(parts.last(), Some(Part::Facts(l)) if l.len() == 2));
        assert!(matches!(&read("ok 1 a\nnot ok 2 b\nerror: no", true)[..], [Part::Checks(l), Part::Bad { times: 1, .. }] if !l[1].1));
    }
}
