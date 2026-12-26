//! The form omp's `ask` tool sends: HTML written by a model, shown with the app's own controls. Only words and fields are taken from it, so nothing in it can run, load or restyle anything.
use crate::{
    composer::{option, pill, reply_to},
    desk::View,
    form::*,
    pen::*,
};
use eframe::egui::*;
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::Arc};

// ---- reading ----

#[derive(Debug)]
enum Node {
    Text(String),
    Tag(Tag),
}
#[derive(Debug, Default)]
struct Tag {
    name: String,
    at: Vec<(String, String)>,
    kids: Vec<Node>,
}
impl Tag {
    fn get(&self, k: &str) -> &str {
        self.at.iter().find(|a| a.0 == k).map_or("", |a| &a.1)
    }
    fn has(&self, k: &str) -> bool {
        self.at.iter().any(|a| a.0 == k)
    }
}
fn plain(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let sign = rest.find(';').filter(|n| *n < 12).and_then(|n| {
            let name = &rest[1..n];
            let c = match name {
                "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => '\u{a0}', "mdash" => '—', "ndash" => '–', "hellip" => '…', "rarr" => '→', "larr" => '←', "middot" => '·', "bull" => '•', "times" => '×', "copy" => '©', "rsquo" => '’', "lsquo" => '‘', "rdquo" => '”', "ldquo" => '“', "check" => '✓',
                n => char::from_u32(n.strip_prefix("#x").or(n.strip_prefix("#X")).map_or_else(|| n.strip_prefix('#')?.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?)?,
            };
            Some((c, n + 1))
        });
        let (c, n) = sign.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[n..];
    }
    out + rest
}
fn attributes(mut t: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    loop {
        t = t.trim_start_matches(|c: char| c.is_whitespace() || c == '/' || c == '=');
        if t.is_empty() {
            return out;
        }
        let n = t.find(|c: char| c.is_whitespace() || c == '=' || c == '/').unwrap_or(t.len());
        let name = t[..n].to_ascii_lowercase();
        t = t[n..].trim_start();
        let mut value = "";
        if let Some(v) = t.strip_prefix('=') {
            let v = v.trim_start();
            (value, t) = match v.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                Some(q) => v[1..].split_once(q).unwrap_or((&v[1..], "")),
                None => v.split_at(v.find(char::is_whitespace).unwrap_or(v.len())),
            };
        }
        out.push((name, plain(value)));
    }
}
/// As forgiving as a browser about what a model leaves open.
fn parse(html: &str) -> Vec<Node> {
    let mut open = vec![Tag::default()];
    fn shut(open: &mut Vec<Tag>) {
        let t = open.pop().expect("never the last");
        open.last_mut().expect("never the last").kids.push(Node::Tag(t));
    }
    let mut rest = html;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |i| &r[i + 3..]);
            continue;
        }
        let Some(r) = rest.strip_prefix('<').filter(|r| r.starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c))) else {
            let n = rest.char_indices().skip(1).find(|c| c.1 == '<').map_or(rest.len(), |c| c.0);
            open.last_mut().expect("never empty").kids.push(Node::Text(plain(&rest[..n])));
            rest = &rest[n..];
            continue;
        };
        let mut quote = None;
        let end = r.char_indices().find(|(_, c)| match quote {
            Some(q) => {
                if *c == q { quote = None }
                false
            }
            None if matches!(c, '"' | '\'') => {
                quote = Some(*c);
                false
            }
            None => *c == '>',
        }).map_or(r.len(), |x| x.0);
        let inside = &r[..end];
        rest = r.get(end + 1..).unwrap_or("");
        let n = inside.char_indices().skip(1).find(|(_, c)| c.is_whitespace() || *c == '/').map_or(inside.len(), |x| x.0);
        let name = inside[..n].to_ascii_lowercase();
        if let Some(name) = name.strip_prefix('/') {
            if open.iter().skip(1).any(|t| t.name == name) {
                while open.last().is_some_and(|t| t.name != name) {
                    shut(&mut open);
                }
                shut(&mut open);
            }
            continue;
        }
        if name.starts_with(['!', '?']) {
            continue;
        }
        let ends: &[&str] = match name.as_str() {
            "li" => &["li", "p"],
            "option" | "optgroup" => &["option"],
            "tr" => &["td", "th", "tr"],
            "td" | "th" => &["td", "th"],
            "dt" | "dd" => &["dt", "dd"],
            "p" | "div" | "ul" | "ol" | "table" | "pre" | "fieldset" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "hr" | "blockquote" => &["p"],
            _ => &[],
        };
        while open.len() > 1 && open.last().is_some_and(|t| ends.contains(&t.name.as_str())) {
            shut(&mut open);
        }
        let mut tag = Tag { at: attributes(&inside[n..]), name, kids: vec![] };
        let lone = inside.ends_with('/') || matches!(tag.name.as_str(), "br" | "hr" | "img" | "input" | "meta" | "link" | "wbr" | "source" | "area" | "col" | "embed" | "base");
        // What stands in these is no markup; of these only a text field's is wanted.
        // shortcut: drawings in SVG are left out, draw them once a form needs one to be understood.
        let sealed = matches!(tag.name.as_str(), "script" | "style" | "textarea" | "title" | "svg" | "iframe" | "object" | "audio" | "video" | "button" | "template");
        if sealed && !lone {
            let close = format!("</{}", tag.name);
            let low = rest.to_ascii_lowercase();
            let n = low.find(&close).unwrap_or(rest.len());
            let body = &rest[..n];
            rest = rest[n..].split_once('>').map_or("", |x| x.1);
            if tag.name != "textarea" {
                continue;
            }
            tag.kids.push(Node::Text(plain(body.strip_prefix('\n').unwrap_or(body))));
        }
        // Deeper than any form goes; what lies below joins its parent.
        if lone || sealed || open.len() > 60 {
            open.last_mut().expect("never empty").kids.push(Node::Tag(tag));
        } else {
            open.push(tag);
        }
    }
    while open.len() > 1 {
        shut(&mut open);
    }
    open.pop().expect("never empty").kids
}

// ---- words, as Markdown the chat can show ----

fn words_of(nodes: &[Node]) -> String {
    let mut t = String::new();
    fn go(nodes: &[Node], t: &mut String) {
        for n in nodes {
            match n {
                Node::Text(x) => *t += x,
                Node::Tag(x) if matches!(x.name.as_str(), "select" | "textarea") => {}
                Node::Tag(x) if x.name == "br" => t.push(' '),
                Node::Tag(x) => go(&x.kids, t),
            }
        }
    }
    go(nodes, &mut t);
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn apart(out: &mut String) {
    out.truncate(out.trim_end().len());
    if !out.is_empty() {
        *out += "\n\n";
    }
}
/// Puts marks around the words themselves, never around the spaces at their ends.
fn hug(out: &mut String, t: &str, a: &str, b: &str) {
    let bare = t.trim();
    if bare.is_empty() {
        *out += t;
        return;
    }
    let from = t.find(bare).unwrap_or(0);
    *out += &format!("{}{a}{bare}{b}{}", &t[..from], &t[from + bare.len()..]);
}
fn markdown(nodes: &[Node], out: &mut String) {
    for n in nodes {
        let t = match n {
            Node::Text(t) => {
                for c in t.chars() {
                    if c.is_ascii_whitespace() {
                        if !out.is_empty() && !out.ends_with([' ', '\n']) {
                            out.push(' ');
                        }
                    } else {
                        if c.is_ascii_punctuation() {
                            out.push('\\');
                        }
                        out.push(c);
                    }
                }
                continue;
            }
            Node::Tag(t) => t,
        };
        let inner = |t: &Tag| { let mut s = String::new(); markdown(&t.kids, &mut s); s };
        // A space in front was taken in; the piece starts without one.
        let lead = |t: &Tag| t.kids.first().is_some_and(|k| matches!(k, Node::Text(x) if x.starts_with(char::is_whitespace)));
        match t.name.as_str() {
            "b" | "strong" => hug(out, &inner(t), "**", "**"),
            "i" | "em" => hug(out, &inner(t), "*", "*"),
            "code" | "kbd" | "samp" | "tt" => {
                let w = words_of(&t.kids).replace('`', "'");
                if !w.is_empty() {
                    *out += &format!("`{w}`");
                }
            }
            "a" => {
                let to = t.get("href");
                if to.starts_with("https://") || to.starts_with("http://") || to.starts_with("mailto:") {
                    hug(out, &inner(t), "[", &format!("](<{}>)", to.replace(['<', '>', '\n'], "")));
                } else {
                    *out += &inner(t);
                }
            }
            "br" => *out += "\\\n",
            "hr" => {
                apart(out);
                *out += "---\n\n";
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                apart(out);
                *out += &format!("#### {}", inner(t).trim());
                apart(out);
            }
            "legend" | "label" | "dt" | "summary" | "caption" => {
                apart(out);
                hug(out, &inner(t), "**", "**");
                apart(out);
            }
            "pre" => {
                apart(out);
                let mut w = String::new();
                fn raw(n: &[Node], w: &mut String) {
                    n.iter().for_each(|n| match n { Node::Text(t) => *w += t, Node::Tag(t) => raw(&t.kids, w) });
                }
                raw(&t.kids, &mut w);
                *out += &format!("````\n{}\n````", w.trim_matches('\n'));
                apart(out);
            }
            "ul" | "ol" => {
                apart(out);
                let mut n = t.get("start").parse::<usize>().unwrap_or(1);
                for k in &t.kids {
                    let Node::Tag(k) = k else { continue };
                    let mark = if t.name == "ol" { format!("{n}. ") } else { "- ".into() };
                    n += 1;
                    *out += &format!("{mark}{}\n", inner(k).trim().replace('\n', &format!("\n{}", " ".repeat(mark.len()))));
                }
                apart(out);
            }
            "blockquote" => {
                apart(out);
                *out += &format!("> {}", inner(t).trim().replace('\n', "\n> "));
                apart(out);
            }
            "table" => {
                let mut rows: Vec<Vec<String>> = vec![];
                fn cells(n: &[Node], rows: &mut Vec<Vec<String>>) {
                    for k in n {
                        let Node::Tag(k) = k else { continue };
                        match k.name.as_str() {
                            "tr" => {
                                rows.push(vec![]);
                                cells(&k.kids, rows);
                            }
                            "td" | "th" => {
                                let mut s = String::new();
                                markdown(&k.kids, &mut s);
                                if let Some(r) = rows.last_mut() {
                                    r.push(s.trim().replace("\\\n", " ").replace('\n', " "));
                                }
                            }
                            "caption" => {}
                            _ => cells(&k.kids, rows),
                        }
                    }
                }
                cells(&t.kids, &mut rows);
                apart(out);
                let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
                for (i, r) in rows.iter().enumerate() {
                    *out += &format!("| {}{} |\n", r.join(" | "), " | ".repeat(wide - r.len()));
                    if i == 0 {
                        *out += &format!("|{}\n", "---|".repeat(wide));
                    }
                }
                apart(out);
            }
            "span" | "small" | "u" | "s" | "sup" | "sub" | "mark" | "abbr" | "time" | "q" | "cite" | "font" => {
                if lead(t) && !out.is_empty() && !out.ends_with([' ', '\n']) {
                    out.push(' ');
                }
                *out += inner(t).trim_start_matches(' ');
            }
            "option" | "head" | "input" | "img" => {}
            _ => {
                apart(out);
                markdown(&t.kids, out);
                apart(out);
            }
        }
    }
}

// ---- the form ----

#[derive(Debug, PartialEq)]
enum Part {
    Words(String),
    Picture(String, String),
    /// One of a group by the same name.
    Choice { name: String, value: String, label: String, many: bool, on: bool },
    /// An answer of your own, after a group.
    Other { name: String, many: bool },
    Field { name: String, kind: String, value: String, hint: String, span: Option<[f64; 3]> },
    Select { name: String, many: bool, options: Vec<(String, String, bool)> },
}
#[derive(Debug, Default)]
struct Form {
    parts: Vec<Part>,
    /// Cards to say yes or no to: the name and what stands on it.
    deck: Option<([String; 2], Vec<(String, Vec<Part>)>)>,
}
fn wanted(n: &Node) -> bool {
    matches!(n, Node::Tag(t) if matches!(t.name.as_str(), "input" | "select" | "textarea" | "img") || t.kids.iter().any(wanted))
}
fn is_choice(t: &Tag) -> bool {
    t.name == "input" && matches!(t.get("type"), "radio" | "checkbox")
}
/// The words that belong to a control by its id.
fn labels(nodes: &[Node], choices: &mut Vec<String>, out: &mut BTreeMap<String, String>) {
    for n in nodes {
        let Node::Tag(t) = n else { continue };
        if t.name == "label" && t.has("for") && !t.kids.iter().any(wanted) {
            out.insert(t.get("for").into(), words_of(&t.kids));
        }
        if is_choice(t) && t.has("id") {
            choices.push(t.get("id").into());
        }
        labels(&t.kids, choices, out);
    }
}
fn parts(nodes: &[Node]) -> Vec<Part> {
    let (mut choices, mut named, mut out) = (vec![], BTreeMap::new(), vec![]);
    labels(nodes, &mut choices, &mut named);
    named.retain(|k, _| choices.contains(k));
    let mut md = String::new();
    walk(nodes, None, &named, &mut out, &mut md);
    flush(&mut out, &mut md);
    // Groups get room for the answer the model did not think of; omp promises it that.
    let mut i = 0;
    while i < out.len() {
        if let Part::Choice { name, many, .. } = &out[i] {
            let (name, many) = (name.clone(), *many);
            let same = |p: &Part| matches!(p, Part::Choice { name: n, .. } if *n == name);
            if !out[i + 1..].iter().any(same) && out.iter().filter(|p| same(p)).count() > 1 {
                out.insert(i + 1, Part::Other { name, many });
            }
        }
        i += 1;
    }
    out
}
fn flush(out: &mut Vec<Part>, md: &mut String) {
    let t = std::mem::take(md);
    if !t.trim().is_empty() {
        out.push(Part::Words(t.trim().into()));
    }
}
fn walk(nodes: &[Node], label: Option<&str>, named: &BTreeMap<String, String>, out: &mut Vec<Part>, md: &mut String) {
    for n in nodes {
        let t = match n {
            Node::Tag(t) if wanted(n) => t,
            // The words beside a choice are its name already.
            _ if label.is_some() => continue,
            Node::Tag(t) if t.name == "label" && named.contains_key(t.get("for")) => continue,
            n => {
                markdown(std::slice::from_ref(n), md);
                continue;
            }
        };
        let name = t.get("name").to_string();
        match t.name.as_str() {
            "img" => {
                flush(out, md);
                out.push(Part::Picture(t.get("src").into(), t.get("alt").into()));
            }
            _ if matches!(t.name.as_str(), "input" | "select" | "textarea") && t.has("disabled") => {}
            "input" if is_choice(t) => {
                flush(out, md);
                let value = if t.has("value") { t.get("value") } else { "on" }.to_string();
                let label = label.map(String::from).or_else(|| named.get(t.get("id")).cloned()).filter(|l| !l.is_empty()).unwrap_or_else(|| value.clone());
                out.push(Part::Choice { name, value, label, many: t.get("type") == "checkbox", on: t.has("checked") });
            }
            "input" | "textarea" => {
                let kind = if t.name == "textarea" { "textarea" } else if t.get("type").is_empty() { "text" } else { t.get("type") };
                if matches!(kind, "submit" | "button" | "reset" | "image" | "file") {
                    continue;
                }
                flush(out, md);
                let num = |k: &str, d: f64| t.get(k).parse::<f64>().ok().filter(|n| n.is_finite()).unwrap_or(d);
                let span = (kind == "range").then(|| { let a = num("min", 0.0); [a, num("max", 100.0).max(a), num("step", 1.0).max(1e-6)] });
                let mut value = if kind == "textarea" { t.kids.iter().map(|k| if let Node::Text(t) = k { t.as_str() } else { "" }).collect() } else { t.get("value").to_string() };
                if let Some([a, b, _]) = span && value.parse::<f64>().is_err() {
                    value = ((a + b) / 2.0).to_string();
                }
                out.push(Part::Field { name, kind: kind.into(), value, hint: t.get("placeholder").into(), span });
            }
            "select" => {
                flush(out, md);
                let mut options = vec![];
                fn all(n: &[Node], o: &mut Vec<(String, String, bool)>) {
                    for k in n {
                        let Node::Tag(k) = k else { continue };
                        if k.name == "option" {
                            let w = words_of(&k.kids);
                            o.push((if k.has("value") { k.get("value").into() } else { w.clone() }, w, k.has("selected")));
                        } else {
                            all(&k.kids, o);
                        }
                    }
                }
                all(&t.kids, &mut options);
                let many = t.has("multiple");
                if !many && !options.iter().any(|o| o.2) && let Some(o) = options.first_mut() {
                    o.2 = true;
                }
                out.push(Part::Select { name, many, options });
            }
            "label" => {
                let words = words_of(&t.kids);
                fn choice(n: &[Node]) -> bool {
                    n.iter().any(|n| matches!(n, Node::Tag(t) if is_choice(t) || choice(&t.kids)))
                }
                if !choice(&t.kids) {
                    apart(md);
                    let mut name = String::new();
                    markdown(&t.kids, &mut name);
                    hug(md, &name, "**", "**");
                    apart(md);
                }
                walk(&t.kids, Some(&words), named, out, md);
            }
            _ => {
                apart(md);
                walk(&t.kids, label, named, out, md);
                apart(md);
            }
        }
    }
}
fn read(html: &str) -> Form {
    let mut all = parse(html);
    /// Takes the first tag by this name out of the tree.
    fn take(nodes: &mut Vec<Node>, name: &str) -> Option<Tag> {
        if let Some(i) = nodes.iter().position(|n| matches!(n, Node::Tag(t) if t.name == name)) {
            let Node::Tag(t) = nodes.remove(i) else { unreachable!() };
            return Some(t);
        }
        nodes.iter_mut().find_map(|n| if let Node::Tag(t) = n { take(&mut t.kids, name) } else { None })
    }
    let deck = take(&mut all, "booldeck");
    if let Some(f) = take(&mut all, "form") {
        all = f.kids;
    }
    let deck = deck.map(|d| {
        let or = |k: &str, e: &str| if d.get(k).is_empty() { e.into() } else { d.get(k).to_string() };
        let ends = [or("no", "No"), or("yes", "Yes")];
        fn cards(n: &[Node], out: &mut Vec<(String, Vec<Part>)>) {
            for k in n {
                let Node::Tag(k) = k else { continue };
                if k.name == "card" { out.push((k.get("name").into(), parts(&k.kids))) } else { cards(&k.kids, out) }
            }
        }
        let mut all = vec![];
        cards(&d.kids, &mut all);
        (ends, all)
    });
    Form { parts: parts(&all), deck }
}

/// What was filled in so far: chosen values and written text by name, and answers of your own.
#[derive(Clone, Default, Debug)]
struct Filled {
    picked: BTreeMap<String, Vec<String>>,
    text: BTreeMap<String, String>,
    own: BTreeMap<String, (bool, String)>,
    verdicts: Vec<Option<bool>>,
    drag: f32,
}
impl Filled {
    fn new(f: &Form) -> Self {
        let mut a = Self::default();
        for p in &f.parts {
            match p {
                Part::Choice { name, value, on, many, .. } => {
                    let l = a.picked.entry(name.clone()).or_default();
                    if *on {
                        if !many { l.clear() }
                        l.push(value.clone());
                    }
                }
                Part::Select { name, options, .. } => drop(a.picked.insert(name.clone(), options.iter().filter(|o| o.2).map(|o| o.0.clone()).collect())),
                Part::Field { name, value, .. } => drop(a.text.entry(name.clone()).or_insert_with(|| value.clone())),
                _ => {}
            }
        }
        a
    }
    /// The answer, as a browser would read the same form.
    fn data(&self, f: &Form) -> Value {
        let mut out = Map::new();
        for p in &f.parts {
            match p {
                Part::Choice { name, many, .. } if !name.is_empty() && !out.contains_key(name) => {
                    let mut l = self.picked.get(name).cloned().unwrap_or_default();
                    l.extend(self.own.get(name).filter(|o| o.0).map(|o| o.1.trim().to_string()));
                    l.retain(|v| !v.is_empty());
                    let group = f.parts.iter().filter(|p| matches!(p, Part::Choice { name: n, .. } if n == name)).count() > 1;
                    if *many && group {
                        out.insert(name.clone(), json!(l));
                    } else if let Some(v) = l.into_iter().next() {
                        out.insert(name.clone(), v.into());
                    }
                }
                Part::Select { name, many, .. } if !name.is_empty() => {
                    let l = self.picked.get(name).cloned().unwrap_or_default();
                    if *many {
                        out.insert(name.clone(), json!(l));
                    } else if let Some(v) = l.into_iter().next() {
                        out.insert(name.clone(), v.into());
                    }
                }
                Part::Field { name, kind, .. } if !name.is_empty() && !out.contains_key(name) => {
                    let t = self.text.get(name).cloned().unwrap_or_default();
                    let n = t.trim().parse::<f64>().ok().filter(|n| n.is_finite() && matches!(kind.as_str(), "number" | "range"));
                    out.insert(name.clone(), match n {
                        Some(n) if n.fract() == 0.0 && n.abs() < 9e15 => json!(n as i64),
                        Some(n) => json!(n),
                        None => t.into(),
                    });
                }
                _ => {}
            }
        }
        Value::Object(out)
    }
}

// ---- drawing ----

fn draw(ui: &mut Ui, kit: &mut Kit, v: &View, all: &[Part], a: &mut Filled, me: Id, w: f32, send: &mut bool) {
    let look = kit.look;
    let place = Where { cwd: &v.cwd, view: &v.id, explorer: "the file manager", git: &v.git };
    for (i, p) in all.iter().enumerate() {
        let near = i > 0 && matches!((p, &all[i - 1]), (Part::Choice { .. } | Part::Other { .. }, Part::Choice { .. }));
        if i > 0 && !near {
            ui.add_space(if matches!(all[i - 1], Part::Words(_)) { 8.0 } else { 16.0 });
        }
        match p {
            Part::Words(t) => reply(ui, kit, t, 0.0, w, crate::md::Ink { text: look.fg, size: 14.0, line: 21.0, face: "" }, place),
            Part::Picture(src, alt) => {
                let near = |s: &str| s.trim_start().starts_with(['\\', '/']) && s.trim_start()[1..].starts_with(['\\', '/']);
                if let Some(data) = src.strip_prefix("data:image/").and_then(|s| s.split_once("base64,")) {
                    crate::chat::picture(ui, kit, data.1, "", 0.0, w);
                } else if src.starts_with("http://") || src.starts_with("https://") {
                    // Loading it would tell its server that you looked.
                    let name = if alt.is_empty() { src } else { alt };
                    let mut t = String::new();
                    markdown(&[Node::Text(name.clone())], &mut t);
                    reply(ui, kit, &format!("[{t}](<{}>)", src.replace(['<', '>', '\n'], "")), 0.0, w, crate::md::Ink { text: look.fg, size: 14.0, line: 21.0, face: "" }, place);
                } else if !near(src) {
                    // Merely looking at \\server\share would sign this computer in to that server.
                    let path = std::path::Path::new(&v.cwd).join(src).display().to_string();
                    match kit.get("file", json!({ "path": path }), 3600) {
                        Some(Ok(f)) if f["base64"].is_string() => crate::chat::picture(ui, kit, f["base64"].as_str().unwrap_or_default(), "", 0.0, w),
                        None => {}
                        _ => drop(words(ui, kit, say(alt, sans(14.0), 21.0, look.ink2, w), 0.0)),
                    }
                }
            }
            Part::Choice { name, value, label, many, .. } => {
                let on = a.picked.get(name).is_some_and(|l| l.contains(value));
                if ui.push_id(i, |ui| option(ui, kit, i, label, "", Some(on), *many, false, w)).inner.clicked() {
                    let l = a.picked.entry(name.clone()).or_default();
                    if !many {
                        *l = vec![value.clone()];
                        if let Some(o) = a.own.get_mut(name) {
                            o.0 = false;
                        }
                    } else if on {
                        l.retain(|x| x != value);
                    } else {
                        l.push(value.clone());
                    }
                }
            }
            Part::Other { name, many } => {
                let (_, r) = ui.allocate_space(vec2(w, 42.0));
                let o = a.own.entry(name.clone()).or_default();
                typed(ui, kit, r, me.with(("own", i)), &mut o.1, "Something else…", false, false);
                let on = !o.1.trim().is_empty();
                if on && !o.0 && !many {
                    a.picked.insert(name.clone(), vec![]);
                }
                o.0 = on;
            }
            Part::Field { kind, .. } if kind == "hidden" => {}
            Part::Field { name, kind, hint, span, .. } => {
                let text = a.text.entry(name.clone()).or_default();
                let id = me.with(("field", i));
                if let Some([lo, hi, step]) = *span {
                    let (_, r) = ui.allocate_space(vec2(w, 30.0));
                    let line = r.with_max_x(r.max.x - 70.0).shrink2(vec2(8.0, 0.0));
                    let hit = ui.interact(line.expand(8.0), id, Sense::click_and_drag());
                    hit.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name));
                    let mut now = text.parse::<f64>().unwrap_or(lo);
                    if hit.is_pointer_button_down_on() && let Some(q) = hit.interact_pointer_pos() {
                        now = lo + ((q.x - line.min.x) / line.width()).clamp(0.0, 1.0) as f64 * (hi - lo);
                    }
                    if hit.has_focus() {
                        now += step * ui.input(|i| i.num_presses(Key::ArrowRight) as f64 - i.num_presses(Key::ArrowLeft) as f64);
                    }
                    now = (lo + ((now - lo) / step).round() * step).clamp(lo, hi);
                    *text = ((now * 1e6).round() / 1e6).to_string();
                    let x = line.min.x + line.width() * if hi > lo { ((now - lo) / (hi - lo)) as f32 } else { 0.0 };
                    ui.painter().hline(line.x_range(), r.center().y, Stroke::new(3.0, look.lift2));
                    ui.painter().hline(line.min.x..=x, r.center().y, Stroke::new(3.0, look.accent));
                    ui.painter().circle_filled(pos2(x, r.center().y), if hit.hovered() || hit.has_focus() { 8.0 } else { 7.0 }, look.fg);
                    ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, &*text, mid(14.0), look.fg);
                    continue;
                }
                let many = kind == "textarea";
                let (_, r) = ui.allocate_space(vec2(w, if many { 96.0 } else { 42.0 }));
                let r = if matches!(kind.as_str(), "number" | "date" | "time") { r.with_max_x(r.min.x + 180.0f32.min(w)) } else { r };
                let hint = if hint.is_empty() { match kind.as_str() { "date" => "YYYY-MM-DD", "time" => "HH:MM", _ => "" } } else { hint };
                let res = if kind == "password" {
                    ui.painter().rect_filled(r, 11.0, look.wash);
                    let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r.shrink2(vec2(13.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
                    c.add(TextEdit::singleline(text).id(id).password(true).frame(Frame::NONE).margin(Margin::ZERO).desired_width(r.width() - 26.0))
                } else {
                    typed(ui, kit, r, id, text, hint, false, many)
                };
                *send |= !many && res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            Part::Select { name, many, options } => {
                let l = a.picked.entry(name.clone()).or_default();
                if *many || options.len() <= 6 {
                    for (n, (value, label, _)) in options.iter().enumerate() {
                        let on = l.contains(value);
                        if ui.push_id((i, n), |ui| option(ui, kit, n, label, "", Some(on), *many, false, w)).inner.clicked() {
                            if !many { *l = vec![value.clone()] } else if on { l.retain(|x| x != value) } else { l.push(value.clone()) }
                        }
                    }
                } else {
                    let names: Vec<&str> = options.iter().map(|o| o.1.as_str()).collect();
                    if let Some(n) = chips(ui, kit, &names, options.iter().position(|o| l.contains(&o.0)), w, false) {
                        *l = vec![options[n].0.clone()];
                    }
                }
            }
        }
    }
}
fn deck(ui: &mut Ui, kit: &mut Kit, v: &View, ask: &Value, ends: &[String; 2], cards: &[(String, Vec<Part>)], a: &mut Filled, me: Id, w: f32) {
    let look = kit.look;
    let at = a.verdicts.len();
    let mut give: Option<Option<bool>> = None;
    let mut undo = false;
    // The arrows answer; without this they would also move the focus away.
    ui.memory_mut(|m| m.set_focus_lock_filter(me, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
    if ui.memory(|m| m.focused().is_none_or(|f| f == me)) {
        ui.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            if key(Key::ArrowRight) { give = Some(Some(true)) }
            if key(Key::ArrowLeft) { give = Some(Some(false)) }
            if key(Key::ArrowDown) { give = Some(None) }
            undo = key(Key::ArrowUp);
        });
    }
    if let Some((_, parts)) = cards.get(at) {
        ui.add_space(16.0);
        let from = ui.cursor().min;
        let under = ui.painter().add(Shape::Noop);
        let mut c = ui.new_child(UiBuilder::new().id_salt(("card", at)).max_rect(Rect::from_min_size(from + vec2(20.0 + a.drag, 18.0), vec2(w - 40.0, 4000.0))));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        draw(&mut c, kit, v, parts, a, me.with(at), w - 40.0, &mut false);
        let r = Rect::from_min_size(from, vec2(w, (c.min_rect().height() + 36.0).max(90.0)));
        let hit = ui.interact(r, me.with("card"), Sense::drag());
        if hit.dragged() {
            a.drag += hit.drag_delta().x;
        } else if hit.drag_stopped() {
            if a.drag.abs() > 70.0 {
                give = Some(Some(a.drag > 0.0));
            }
            a.drag = 0.0;
        }
        let line = if a.drag > 70.0 { look.good } else if a.drag < -70.0 { look.bad } else { Color32::TRANSPARENT };
        ui.painter().set(under, epaint::RectShape::new(r.translate(vec2(a.drag, 0.0)), 16.0, look.lift2, Stroke::new(1.5, line), StrokeKind::Inside));
        ui.allocate_rect(r, Sense::hover());
    }
    ui.add_space(16.0);
    let (_, r) = ui.allocate_space(vec2(w, 38.0));
    let no = pill(ui, kit, r.min, &ends[0], false, false);
    let yes = pill(ui, kit, pos2(no.rect.max.x + 8.0, r.min.y), &ends[1], true, false);
    let skip = link(ui, kit, pos2(yes.rect.max.x + 18.0, r.min.y + 18.0), "Skip", look.ink2);
    if at > 0 {
        undo |= link(ui, kit, pos2(skip.rect.max.x + 14.0, r.min.y + 18.0), "Undo", look.ink2).clicked();
    }
    for i in 0..cards.len() {
        let x = r.max.x - 6.0 - (cards.len() - 1 - i) as f32 * 12.0;
        if x > skip.rect.max.x + 70.0 {
            ui.painter().circle_filled(pos2(x, r.min.y + 18.0), 3.0, if i == at { look.accent } else if i < at { look.ink2 } else { look.hair });
        }
    }
    let give = if no.clicked() { Some(Some(false)) } else if yes.clicked() { Some(Some(true)) } else if skip.clicked() { Some(None) } else { give };
    if undo {
        a.verdicts.pop();
    } else if let Some(g) = give.filter(|_| at < cards.len()) {
        a.drag = 0.0;
        a.verdicts.push(g);
        if a.verdicts.len() == cards.len() {
            let data: Map<String, Value> = cards.iter().zip(&a.verdicts).filter_map(|(c, v)| Some((c.0.clone(), (*v)?.into()))).collect();
            reply_to(kit, v, ask, json!({ "data": data }));
        }
    }
}
/// Everything under the heading of such a question.
pub fn form(ui: &mut Ui, kit: &mut Kit, v: &View, ask: &Value, me: Id, w: f32) {
    let mem = me.with("html");
    let (form, mut a) = ui.data(|d| d.get_temp::<(Arc<Form>, Filled)>(mem)).unwrap_or_else(|| {
        let f = Arc::new(read(ask["html"].as_str().unwrap_or_default()));
        let a = Filled::new(&f);
        (f, a)
    });
    let mut send = false;
    draw(ui, kit, v, &form.parts, &mut a, me, w, &mut send);
    if let Some((ends, cards)) = &form.deck {
        deck(ui, kit, v, ask, ends, cards, &mut a, me, w);
    } else {
        ui.add_space(16.0);
        let (_, r) = ui.allocate_space(vec2(w, 38.0));
        // The card has the keys as soon as it comes up, so Enter sends what is chosen.
        let send = send || ui.memory(|m| m.has_focus(me)) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        if pill(ui, kit, r.min, "Send answer", true, false).clicked() || send {
            reply_to(kit, v, ask, json!({ "data": a.data(&form) }));
        }
    }
    ui.data_mut(|d| d.insert_temp(mem, (form, a)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_form_as_a_browser_does() {
        let f = read(r#"<form><h2>Which *one*?</h2><p>Pick &amp; go<script>alert("<p>")</script>
            <fieldset><legend>Store</legend><label><input type="radio" name="db" value="pg" checked> Post<b>gres</b></label><label><input type=radio name=db value=lite> SQLite</label></fieldset>
            <input type="checkbox" name="tests" id="t"><label for="t">With tests</label>
            <label>Port <input type="number" name="port" value="5432"></label>
            <textarea name="why">
a < b</textarea><select name="size"><option value="s">Small<option value="l" selected>Large</select><button>Go</button></form>"#);
        assert!(matches!(&f.parts[0], Part::Words(t) if t == "#### Which \\*one\\*\\?\n\nPick \\& go\n\n**Store**"), "{:?}", f.parts[0]);
        assert!(matches!(&f.parts[1], Part::Choice { label, .. } if label == "Postgres"));
        assert_eq!(f.parts[3], Part::Other { name: "db".into(), many: false });
        assert!(matches!(&f.parts[4], Part::Choice { label, .. } if label == "With tests"));
        let mut a = Filled::new(&f);
        assert_eq!(a.data(&f), json!({ "db": "pg", "port": 5432, "why": "a < b", "size": "l" }));
        a.picked.insert("db".into(), vec![]);
        a.own.insert("db".into(), (true, " mine ".into()));
        a.picked.insert("tests".into(), vec!["on".into()]);
        assert_eq!((a.data(&f)["db"].clone(), a.data(&f)["tests"].clone()), (json!("mine"), json!("on")));
    }
    #[test]
    fn reads_a_deck_of_cards() {
        let f = read("<p>Keep these?</p><booldeck yes='Keep'><card name=a><p>One</p></card><card name=b>Two</card></booldeck>");
        let (ends, cards) = f.deck.expect("a deck");
        assert_eq!((ends, cards.len(), cards[1].0.as_str()), (["No".into(), "Keep".into()], 2, "b"));
        assert_eq!(f.parts, [Part::Words("Keep these\\?".into())]);
    }
    #[test]
    fn broken_markup_does_no_harm() {
        for t in ["<", "<a", "<a href='", "</p></form>", "&#xffffffff;&;&", "<textarea>", "<table><td>x", "é<é>", "<li><ul><li>", "<input type=range min=9 max=1 step=0 name=r>"] {
            read(t);
        }
        read(&"<div>".repeat(5000));
    }
}
