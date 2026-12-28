//! Formatted replies. `parts` reads Markdown into blocks, `job` sets one run of words, `colour` marks up code.
use crate::{read::re, theme::Look};
use eframe::egui::{Color32, FontFamily, FontId, Stroke, text::{LayoutJob, TextFormat}};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use regex_lite::Regex;
use std::{borrow::Cow, sync::LazyLock};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub slant: bool,
    pub code: bool,
    pub gone: bool,
    pub link: Option<String>,
}
#[derive(Debug, PartialEq)]
pub enum Kind {
    Head(usize, Vec<Run>),
    Text(Vec<Run>),
    Code(String, String),
    /// Rows of cells; the first row is the head.
    Table(Vec<Vec<Vec<Run>>>),
    Rule,
}
#[derive(Debug, PartialEq)]
pub struct Part {
    /// How many lists it stands in, and the sign before it when it begins an entry.
    pub depth: usize,
    pub mark: Option<String>,
    pub quote: bool,
    pub kind: Kind,
}

re!(ADDRESS, "https?://[^☐<>\"`]+");
/// Addresses that stand in the text as they are become links, without the signs of the sentence round them.
fn linked(runs: Vec<Run>) -> Vec<Run> {
    let mut out = vec![];
    for r in runs {
        if r.code || r.link.is_some() {
            out.push(r);
            continue;
        }
        let mut from = 0;
        for m in ADDRESS.find_iter(&r.text) {
            let mut url = m.as_str();
            while let Some(c) = url.chars().last().filter(|c| "?!.,:;*_~'\"".contains(*c) || (*c == ')' && url.matches(')').count() > url.matches('(').count())) {
                url = &url[..url.len() - c.len_utf8()];
            }
            if url.ends_with('/') && url.matches('/').count() == 2 {
                continue;
            }
            if m.start() > from {
                out.push(Run { text: r.text[from..m.start()].into(), ..r.clone() });
            }
            out.push(Run { text: url.into(), link: Some(url.into()), ..r.clone() });
            from = m.start() + url.len();
        }
        if from < r.text.len() {
            out.push(Run { text: r.text[from..].into(), ..r });
        }
    }
    out
}

/// A line that begins or ends a block of code: how many marks, and its language.
fn fence(line: &str) -> Option<(usize, &str)> {
    let l = line.trim_start_matches(' ');
    let long = l.len() - l.trim_start_matches('`').len();
    (line.len() - l.len() < 4 && long > 2 && !l[long..].contains('`')).then(|| (long, l[long..].trim()))
}
/// A block of code that holds other blocks ends at the first inner end by the rules, and all after it turns inside out. A longer fence keeps it whole.
pub fn nested(text: &str) -> Cow<'_, str> {
    let marks: Vec<(usize, usize, &str)> = text.split('\n').enumerate().filter_map(|(at, l)| fence(l).map(|(long, lang)| (at, long, lang))).collect();
    let mut open = 0;
    for (_, long, lang) in &marks {
        if open == 0 {
            open = *long;
        } else if lang.is_empty() && *long >= open {
            open = 0;
        }
    }
    // By the rules it all closes, so nothing is wrong.
    if open == 0 {
        return text.into();
    }
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    let mut i = 0;
    while i < marks.len() {
        let (_, long, lang) = marks[i];
        let holds = long == 3 && ["", "txt", "text", "md", "markdown"].contains(&lang.to_lowercase().as_str());
        let mut deep = 0;
        let end = marks[i..].iter().position(|m| {
            deep += if m.0 == marks[i].0 || !m.2.is_empty() { 1 } else { -1 };
            deep == 0
        });
        if let Some(n) = end.filter(|n| holds && *n > 1) {
            let most = marks[i..i + n].iter().map(|m| m.1).max().unwrap_or(3) + 1;
            for m in [marks[i], marks[i + n]] {
                lines[m.0] = lines[m.0].replacen(&"`".repeat(m.1), &"`".repeat(most), 1);
            }
            i += n;
        } else {
            i += 1;
            while i < marks.len() && !(marks[i].2.is_empty() && marks[i].1 >= long) {
                i += 1;
            }
        }
        i += 1;
    }
    lines.join("\n").into()
}
/// The start of a long report, up to a paragraph and never into a block of code.
pub fn brief(text: &str) -> String {
    let whole = nested(text);
    if whole.chars().count() <= 900 {
        return whole.into_owned();
    }
    let (mut out, mut open) = (String::new(), 0);
    for part in whole.split("\n\n") {
        if open == 0 && out.chars().count() > 200 && out.chars().count() + part.chars().count() > 700 {
            break;
        }
        if !out.is_empty() {
            out += "\n\n";
        }
        out += part;
        for (long, lang) in part.split('\n').filter_map(fence) {
            open = if open == 0 { long } else if lang.is_empty() && long >= open { 0 } else { open };
        }
    }
    // A heading with nothing under it says nothing.
    match out.trim().rsplit_once("\n\n") {
        Some((most, last)) if !last.contains('\n') && (last.starts_with('#') || last.len() > 4 && last.starts_with("**") && last.ends_with("**")) => most.into(),
        _ => out.trim().into(),
    }
}

pub fn parts(text: &str) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    let mut lists: Vec<Option<u64>> = vec![];
    let (mut mark, mut quote, mut now) = (None::<String>, 0, Run::default());
    let mut runs: Vec<Run> = vec![];
    let mut code: Option<(String, String)> = None;
    let mut table: Vec<Vec<Vec<Run>>> = vec![];
    macro_rules! put {
        ($kind:expr) => {{
            let kind = $kind;
            out.push(Part { depth: lists.len(), mark: mark.take(), quote: quote > 0, kind })
        }};
    }
    // What stands in a list entry without a paragraph of its own.
    macro_rules! flush {
        () => {
            if !runs.is_empty() {
                put!(Kind::Text(linked(std::mem::take(&mut runs))))
            }
        };
    }
    let text = &*nested(text);
    for e in Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS) {
        let mut say = |t: &str, code: bool| {
            let run = Run { text: t.into(), code, ..now.clone() };
            match runs.last_mut() {
                Some(l) if Run { text: String::new(), ..l.clone() } == (Run { text: String::new(), ..run.clone() }) => l.text += t,
                _ => runs.push(run),
            }
        };
        match e {
            Event::Text(t) => match &mut code {
                Some((_, body)) => *body += &t,
                None => say(&t, false),
            },
            Event::Code(t) => {
                say(&t, true);
                if let Some(r) = runs.last_mut().filter(|r| r.link.is_none()) {
                    r.link = crate::spot::web_in(&t);
                }
            }
            // Replies are untrusted text: raw HTML is shown, not run.
            Event::Html(t) | Event::InlineHtml(t) => say(&t, false),
            Event::SoftBreak => say(" ", false),
            Event::HardBreak => say("\n", false),
            Event::Rule => put!(Kind::Rule),
            Event::TaskListMarker(on) => mark = Some(if on { "☑" } else { "☐" }.into()),
            Event::Start(tag) => match tag {
                Tag::Strong => now.bold = true,
                Tag::Emphasis => now.slant = true,
                Tag::Strikethrough => now.gone = true,
                // Loading a remote image would let injected text send data out through its address.
                Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => now.link = Some(dest_url.to_string()),
                Tag::List(from) => {
                    flush!();
                    lists.push(from);
                }
                Tag::Item => mark = Some(match lists.last_mut() {
                    Some(Some(n)) => { *n += 1; format!("{}.", *n - 1) }
                    _ => "•".into(),
                }),
                Tag::BlockQuote(_) => quote += 1,
                Tag::CodeBlock(kind) => {
                    flush!();
                    let lang = if let CodeBlockKind::Fenced(l) = kind { l.split_whitespace().next().unwrap_or_default().to_string() } else { String::new() };
                    code = Some((lang, String::new()));
                }
                Tag::Table(_) => table.clear(),
                Tag::TableHead | Tag::TableRow => table.push(vec![]),
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Strong => now.bold = false,
                TagEnd::Emphasis => now.slant = false,
                TagEnd::Strikethrough => now.gone = false,
                TagEnd::Link | TagEnd::Image => now.link = None,
                TagEnd::Paragraph | TagEnd::Item | TagEnd::HtmlBlock => flush!(),
                TagEnd::List(_) => drop(lists.pop()),
                TagEnd::BlockQuote(_) => quote -= 1,
                TagEnd::Heading(l) => put!(Kind::Head(match l { HeadingLevel::H1 => 1, HeadingLevel::H2 => 2, _ => 3 }, linked(std::mem::take(&mut runs)))),
                TagEnd::CodeBlock => {
                    if let Some((lang, body)) = code.take() {
                        put!(Kind::Code(lang, body.trim_end_matches('\n').into()));
                    }
                }
                TagEnd::TableCell => {
                    let cell = linked(std::mem::take(&mut runs));
                    table.last_mut().into_iter().for_each(|r| r.push(cell.clone()));
                }
                TagEnd::Table => put!(Kind::Table(std::mem::take(&mut table))),
                _ => {}
            },
            _ => {}
        }
    }
    flush!();
    out
}

pub const CHIP: f32 = 4.9;
#[derive(Clone, Copy)]
pub struct Ink {
    pub text: Color32,
    pub size: f32,
    pub line: f32,
    /// The family for words that carry no weight of their own.
    pub face: &'static str,
}
impl Ink {
    /// omp's own words to you, set larger and wider apart than notes and steps.
    pub fn open(&self) -> bool {
        self.size > 15.0
    }
}
/// What a table cell says when it is nothing but a result.
pub fn verdict(cell: &[Run]) -> Option<bool> {
    let t: String = cell.iter().map(|r| r.text.as_str()).collect();
    match t.trim().trim_end_matches('\u{fe0f}').to_lowercase().as_str() {
        "passed" | "pass" | "✓" | "✔" | "✅" => Some(true),
        "failed" | "fail" | "✗" | "✘" | "❌" => Some(false),
        _ => None,
    }
}
/// Whether the last paragraph asks you something.
pub fn asks(text: &str) -> bool {
    parts(text).last().is_some_and(|p| p.depth == 0 && !p.quote && matches!(&p.kind, Kind::Text(r) if r.last().is_some_and(|r| !r.code && r.text.trim_end().ends_with('?'))))
}
pub fn job(runs: &[Run], ink: Ink, look: &Look, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut chip = false;
    for r in runs {
        // Room for the plate `words` puts under code.
        let lead = if r.code || chip { CHIP } else { 0.0 };
        chip = r.code;
        let family = if r.code { FontFamily::Monospace } else if r.bold { FontFamily::Name("bold".into()) } else if !ink.face.is_empty() { FontFamily::Name(ink.face.into()) } else { FontFamily::Proportional };
        job.append(&r.text, lead, TextFormat {
            font_id: FontId::new(if r.code { ink.size * 0.893 } else { ink.size }, family),
            line_height: Some(ink.line),
            color: if r.link.is_some() { look.token("mdLink") } else if r.code { look.token("mdCode") } else if r.bold && ink.open() && ink.face.is_empty() { look.fg } else { ink.text },
            background: if r.code { look.wash } else { Color32::TRANSPARENT },
            italics: r.slant,
            underline: if r.link.is_some() { Stroke::new(1.0, look.token("mdLink").gamma_multiply(0.6)) } else { Stroke::NONE },
            strikethrough: if r.gone { Stroke::new(1.0, ink.text) } else { Stroke::NONE },
            ..Default::default()
        });
    }
    job
}

const WORDS: &str = " abstract and any as assert async await begin break case catch class const continue crate def default defer del delete do done elif else end enum esac except export extends extern false fi final finally fn for from func function global go if impl implements import in instanceof int interface is lambda let loop match mod module move mut namespace new nil none not null of or override package pass private protected pub public raise ref return self select static struct super switch then this throw trait true try type typeof undefined union unless unsafe until use using val var void where while with yield select insert update join group order by create table ";
/// Which files are read with `#` as the sign of a remark.
fn hashes(lang: &str) -> bool {
    matches!(lang, "py" | "python" | "sh" | "bash" | "zsh" | "shell" | "yml" | "yaml" | "toml" | "ini" | "rb" | "ruby" | "ps1" | "powershell" | "dockerfile" | "makefile" | "r" | "pl")
}
/// Code with its words, texts, numbers and remarks told apart. Languages without words of their own stay plain.
pub fn colour(code: &str, lang: &str, look: &Look, size: f32, line: f32, base: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let lang = lang.to_ascii_lowercase();
    let format = |c: Color32| TextFormat { font_id: FontId::monospace(size), line_height: Some(line), color: c, ..Default::default() };
    if code.len() > 40_000 || matches!(lang.as_str(), "" | "text" | "txt" | "md" | "markdown" | "log" | "csv") {
        job.append(code, 0.0, format(base));
        return job;
    }
    let hash = hashes(&lang);
    let mut rest = code;
    while let Some(c) = rest.chars().next() {
        let line_end = || rest.find('\n').unwrap_or(rest.len());
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let (n, color) = if rest.starts_with("//") && !hash || c == '#' && hash || rest.starts_with("--") && lang == "sql" {
            (line_end(), look.token("syntaxComment"))
        } else if rest.starts_with("/*") || rest.starts_with("<!--") {
            let end = if c == '/' { "*/" } else { "-->" };
            (rest.find(end).map_or(rest.len(), |i| i + end.len()), look.token("syntaxComment"))
        } else if matches!(c, '"' | '`') || c == '\'' && !(lang == "rust" || lang == "rs") {
            // A text ends at its own sign, or with the line where it was left open.
            let mut escaped = false;
            let end = rest[1..].find(|x| {
                let ends = !escaped && (x == c || x == '\n' && c != '`');
                escaped = x == '\\' && !escaped;
                ends
            });
            (end.map_or(rest.len(), |i| i + 1 + usize::from(!rest[i + 1..].starts_with('\n'))), look.token("syntaxString"))
        } else if c.is_ascii_digit() {
            (rest.find(|x| !word(x) && x != '.').unwrap_or(rest.len()), look.token("syntaxNumber"))
        } else if word(c) {
            let n = rest.find(|x| !word(x)).unwrap_or(rest.len());
            let w = &rest[..n];
            let name = if WORDS.contains(&format!(" {w} ")) {
                Some("syntaxKeyword")
            } else if rest[n..].starts_with('(') || rest[n..].starts_with("!(") {
                Some("syntaxFunction")
            } else if c.is_uppercase() {
                Some("syntaxType")
            } else if matches!(lang.as_str(), "json" | "yaml" | "yml" | "toml") && rest[n..].starts_with([':', ' ']) {
                Some("syntaxVariable")
            } else {
                None
            };
            (n, name.map_or(base, |t| look.token(t)))
        } else {
            (rest.find(|x| word(x) || matches!(x, '"' | '\'' | '`' | '/' | '#' | '<' | '-')).filter(|n| *n > 0).unwrap_or(c.len_utf8()), base)
        };
        job.append(&rest[..n], 0.0, format(color));
        rest = &rest[n..];
    }
    job
}

/// The words alone, as they are read.
pub fn plain(text: &str) -> String {
    let line = |runs: &[Run]| runs.iter().map(|r| r.text.as_str()).collect::<String>();
    let mut out = String::new();
    let mut before = false;
    for p in parts(text) {
        let entry = p.mark.is_some() && p.depth > 0;
        if !out.is_empty() {
            out.push_str(if entry && before { "\n" } else { "\n\n" });
        }
        before = p.depth > 0;
        out.push_str(&"  ".repeat(p.depth.saturating_sub(1)));
        if let Some(m) = &p.mark {
            out.push_str(&format!("{m} "));
        }
        match &p.kind {
            Kind::Head(_, r) | Kind::Text(r) => out.push_str(&line(r)),
            Kind::Code(_, body) => out.push_str(body.trim_end()),
            Kind::Table(rows) => out.push_str(&rows.iter().map(|r| r.iter().map(|c| line(c)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")),
            Kind::Rule => out.push_str("---"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn words(k: &Kind) -> String {
        match k {
            Kind::Head(_, r) | Kind::Text(r) => r.iter().map(|r| r.text.as_str()).collect(),
            Kind::Table(t) => t.iter().map(|r| r.iter().map(|c| c.iter().map(|r| r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("|")).collect::<Vec<_>>().join("/"),
            Kind::Code(l, b) => format!("{l}:{b}"),
            Kind::Rule => "-".into(),
        }
    }
    #[test]
    fn a_block_of_code_that_holds_others_stays_one() {
        assert_eq!(nested("a\n```\nx\n```diff\n+ y\n```\nz\n```\nb"), "a\n````\nx\n```diff\n+ y\n```\nz\n````\nb");
        for t in ["```js\na\n```\n\n```\nb\n```", "```\nstill being written", "```sh\na\n```js\nb"] {
            assert_eq!(nested(t), t);
        }
        let code = format!("```\n{}```", "x\n\n".repeat(300));
        assert_eq!(brief(&format!("Look:\n\n{code}\n\n{}", "end ".repeat(50))), format!("Look:\n\n{code}"));
        assert_eq!(brief(&format!("{}\n\n{}\n\nc{}", "a".repeat(300), "b".repeat(500), "d".repeat(200))), "a".repeat(300));
        assert_eq!(brief(&format!("{}\n\n**Next**\n\n{}", "a".repeat(300), "b".repeat(700))), "a".repeat(300));
        assert_eq!(brief("short"), "short");
    }
    #[test]
    fn results_and_questions() {
        let cell = |t: &str| verdict(&[Run { text: t.into(), ..Run::default() }]);
        assert_eq!([cell(" Passed "), cell("✅"), cell("failed"), cell("3 passed"), cell("")], [Some(true), Some(true), Some(false), None, None]);
        assert!(asks("Done.\n\nShall I **commit it?**") && !asks("Why? Because.") && !asks("```\na?\n```") && !asks("- this?"));
    }
    #[test]
    fn reads_what_replies_use() {
        let got = parts("# Hi\none\ntwo **b** `c` [d](e)\n\n- a\n  1. b\n- [x] c\n\n  more\n\n```rs\nfn x\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n> q\n\n<b>raw</b>\n\n```\nstill open");
        let flat: Vec<(usize, Option<&str>, bool, String)> = got.iter().map(|p| (p.depth, p.mark.as_deref(), p.quote, words(&p.kind))).collect();
        let want = [(0, None, false, "Hi"), (0, None, false, "one two b c d"), (1, Some("•"), false, "a"), (2, Some("1."), false, "b"), (1, Some("☑"), false, "c"), (1, None, false, "more"),
            (0, None, false, "rs:fn x"), (0, None, false, "a|b/1|2"), (0, None, false, "-"), (0, None, true, "q"), (0, None, false, "<b>raw</b>"), (0, None, false, ":still open")];
        assert_eq!(flat, want.map(|(a, b, c, d)| (a, b, c, d.to_string())).to_vec());
        let Kind::Text(r) = &got[1].kind else { panic!() };
        let Kind::Text(site) = &parts("See `example.com` or [`example.com`](f)")[0].kind else { panic!() };
        assert_eq!(site.iter().filter_map(|r| r.link.as_deref()).collect::<Vec<_>>(), ["https://example.com", "f"]);
        let Kind::Text(bare) = &parts("A (https://example.com/a_b_(c)), **http://example.org.** and https:// or `https:`")[0].kind else { panic!() };
        assert_eq!(bare.iter().filter_map(|r| r.link.as_deref()).collect::<Vec<_>>(), ["https://example.com/a_b_(c)", "http://example.org"]);
        assert_eq!(bare.iter().map(|r| r.text.as_str()).collect::<String>(), "A (https://example.com/a_b_(c)), http://example.org. and https:// or https:");
        assert!(r.iter().any(|r| r.bold && r.text == "b") && r.iter().any(|r| r.link.as_deref() == Some("e")));
    }
    #[test]
    fn colouring_loses_nothing() {
        let look = crate::theme::look("", "", &[]);
        for (code, lang) in [("let a = \"x\\\"y\"; // ü\n/* open", "ts"), ("# hi\nprint('é' + 12.5)\n'open", "py"), ("fn a<'a>(x: &'a str) -> 5 { }", "rust"), ("<a href=\"b\">c</a> <!-- d", "html"), ("--- - -> €", "sql"), ("plain ü", "")] {
            assert_eq!(colour(code, lang, &look, 12.0, 18.0, Color32::WHITE).text, code);
        }
    }
    #[test]
    fn plain_words_keep_their_order() {
        assert_eq!(plain("# A **b**\n\nSee [c](https://d.e) and `f`.\n\n- one\n- two\n\n| g | h |\n|---|---|\n| 1 | 2 |\n\n```js\nx()\n```"), "A b\n\nSee c and f.\n\n• one\n• two\n\ng\th\n1\t2\n\nx()");
    }
}
