//! Finds what a piece of text names: a file or folder, an address on this computer, or a command. The twin of `src/spot.ts`.
use crate::read::{re, trim};
use regex_lite::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Spot {
    Path { name: String, line: Option<u32> },
    Site(String),
    Command(String),
}

re!(SITE, "(?i)(?:https?://(?:localhost|127\\.0\\.0\\.1|0\\.0\\.0\\.0)(?::\\d{2,5})?|\\b(?:localhost|127\\.0\\.0\\.1|0\\.0\\.0\\.0):\\d{2,5})(?:/[^☐\"'`<>)\\]]*)?");
re!(PROGRAM, r"^(?:python3?|py|pip3?|uvx?|pytest|node|npm|npx|pnpm|yarn|bunx?|deno|tsx?|cargo|rustup|go|dotnet|java|mvn|gradle|git|gh|docker|kubectl|make|cmake|ruby|php|composer|omp|winget|scoop|choco|wsl|curl|\.{1,2}[\\/]\S+)\s+\S");
// Python's own way of naming a line, a name in quotes, a plain name. The last may carry a line number.
re!(PYTHON, r#"File "([^"\n]+)", line (\d+)"#);
re!(QUOTED, "[\"'`]([^\"'`\\n]*[\\\\/.][^\"'`\\n]*)[\"'`]");
re!(PLAIN, "(?:[A-Za-z]:[\\\\/][^☐\"'`<>|*?()\\[\\]{},;:=]*|[^☐\"'`<>|*?()\\[\\]{},;:=]+)(?::\\d+(?::\\d+|-\\d+)?|\\(\\d+(?:,\\s*\\d+)?\\))?");
re!(NAME, "^[\"']?(.+?)[\"']?(?::(\\d+)(?::\\d+|-\\d+)?|\\((\\d+)(?:,\\s*\\d+)?\\)|#L(\\d+)(?:-L?\\d+)?)?[:.,]?$");
re!(NO_NAME, r"[\n<>|*?]|^\.+$|^\d+$");
re!(SCHEME, r"^\w[\w+.-]+://");

/// A name and, after a colon, in brackets or as GitHub writes it, a line.
pub fn path_in(text: &str) -> Option<Spot> {
    let c = NAME.captures(trim(text))?;
    let name = &c[1];
    if name.encode_utf16().count() > 400 || NO_NAME.is_match(name) || SCHEME.find(name).is_some_and(|m| m.as_str() != "file://") {
        return None;
    }
    let line = c.get(2).or(c.get(3)).or(c.get(4)).and_then(|m| m.as_str().parse().ok()).filter(|n| *n > 0);
    Some(Spot::Path { name: name.into(), line })
}

/// Signs that are not seen but may change what a command does.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c as u32, 0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x890..=0x891 | 0x8E2 | 0x180E | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB
            | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F)
}
/// What cannot be seen in it could do something else than it seems to.
pub fn command(text: &str) -> Option<String> {
    let t = trim(text);
    let t = t.strip_prefix("$ ").or(t.strip_prefix("> ")).unwrap_or(t);
    (!t.is_empty() && !t.contains(unseen)).then(|| t.into())
}
fn site(text: &str) -> Spot {
    let full = if text.get(..4).is_some_and(|h| h.eq_ignore_ascii_case("http")) { text.to_string() } else { format!("http://{text}") };
    Spot::Site(full.replacen("0.0.0.0", "localhost", 1).trim_end_matches(['.', ',', ';', ':']).into())
}

re!(WEB, "^(?:https?://[^☐\"'`<>]+|(?:[a-z0-9-]+\\.)+(?:com|org|net|io|dev|ai|app|co|gg|xyz|tech|edu|gov)(?::\\d{2,5})?(?:[/?#][^☐\"'`<>]*)?)$");
/// The address of a website that was written as code. A bare one only with an ending that files and code seldom have; `com.example.app` is a program.
pub fn web_in(text: &str) -> Option<String> {
    let t = trim(text);
    let program = ["com.", "org.", "net.", "io.", "dev."].iter().any(|p| t.starts_with(p));
    if !WEB.is_match(t) || program || SITE.find(t).is_some_and(|m| m.as_str() == t) {
        return None;
    }
    Some(if t.starts_with("http") { t.into() } else { format!("https://{t}") })
}

/// A whole piece of code in a sentence.
pub fn spot_in(text: &str) -> Option<Spot> {
    let t = trim(text);
    if SITE.find(t).is_some_and(|m| m.as_str() == t) {
        return Some(site(t));
    }
    PROGRAM.is_match(t).then(|| command(t)).flatten().map(Spot::Command).or_else(|| path_in(t))
}

/// The name under one place in a line of output, and where it stands; all in bytes.
pub fn spot_at(line: &str, at: usize) -> Option<(std::ops::Range<usize>, Spot)> {
    let on = |r: std::ops::Range<usize>| r.start <= at && at <= r.end;
    if let Some(m) = SITE.find(line).filter(|m| on(m.range())) {
        return Some((m.range(), site(m.as_str())));
    }
    if let Some(c) = PYTHON.captures_iter(line).find(|c| on(c.get(0).expect("whole").range())) {
        return Some((c.get(0).expect("whole").range(), Spot::Path { name: c[1].into(), line: c[2].parse().ok() }));
    }
    for (names, quoted) in [(&QUOTED, true), (&PLAIN, false)] {
        for c in names.captures_iter(line) {
            let m = c.get(0).expect("whole");
            if !on(m.range()) {
                continue;
            }
            // A bare word is a name only when it looks like a file.
            if let Some(s) = path_in(if quoted { &c[1] } else { m.as_str() }).filter(|_| quoted || m.as_str().contains(['\\', '/', '.'])) {
                return Some((m.range(), s));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    fn told(s: Option<Spot>) -> Value {
        match s {
            None => json!({ "$undefined": true }),
            Some(Spot::Site(url)) => json!({ "kind": "site", "url": url }),
            Some(Spot::Command(c)) => json!({ "kind": "command", "command": c }),
            Some(Spot::Path { name, line: None }) => json!({ "kind": "path", "name": name }),
            Some(Spot::Path { name, line: Some(l) }) => json!({ "kind": "path", "name": name, "line": l }),
        }
    }
    #[test]
    fn answers_as_the_web_app_does() {
        crate::read::tests::recorded(include_str!("../tests/recorded/spot.jsonl"), |f, a| {
            let t = a[0].as_str()?;
            Some(match f {
                "command" => command(t).map_or(json!({ "$undefined": true }), Value::from),
                "pathIn" => told(path_in(t)),
                "spotIn" => told(spot_in(t)),
                _ => {
                    // The web app counts in halves of signs; places inside or outside a line mean nothing here.
                    let at = a[1].as_u64()? as usize;
                    let units = |b: usize| t[..b].encode_utf16().count();
                    let at = t.char_indices().map(|c| c.0).chain([t.len()]).find(|b| units(*b) == at)?;
                    spot_at(t, at).map_or(json!({ "$undefined": true }), |(r, s)| json!({ "from": units(r.start), "to": units(r.end), "spot": told(Some(s)) }))
                }
            })
        });
    }
    #[test]
    fn websites_written_as_code() {
        for (t, url) in [("example.com", "https://example.com"), ("docs.example.dev/a?b=1", "https://docs.example.dev/a?b=1"), ("http://example.org:81/x", "http://example.org:81/x")] {
            assert_eq!(web_in(t).as_deref(), Some(url));
        }
        for t in ["main.rs", "src/app.ts", "com.example.app", "console.info", "localhost:3000", "http://localhost:3000", "me@example.com", "example.com and more", "javascript:x.com"] {
            assert_eq!(web_in(t), None, "{t}");
        }
    }
    #[test]
    fn places_in_a_line() {
        let at = |l: &str, w: &str| spot_at(l, l.find(w).unwrap()).map(|s| s.1);
        assert_eq!(at("src/a.ts(3,4): error", "a.ts"), Some(Spot::Path { name: "src/a.ts".into(), line: Some(3) }));
        assert_eq!(at("  C:\\x\\y.rs:12:5", "y.rs"), Some(Spot::Path { name: "C:\\x\\y.rs".into(), line: Some(12) }));
        assert_eq!(at("Local: http://localhost:5173/", "5173"), Some(Spot::Site("http://localhost:5173/".into())));
        assert_eq!(command("npm\u{200b} test"), None);
    }
}
