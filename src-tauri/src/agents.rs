//! Main agents of your own, one Markdown file each in omp's folder, and the extension that lets omp use them.
use crate::{notes, sessions::agent_dir};
use serde_json::{Value, json};
use std::path::PathBuf;

/// What the header of a file can say, besides lines of others, which are kept.
const KEYS: [&str; 6] = ["description", "model", "effort", "tools", "skills", "deny"];

fn dir() -> PathBuf {
    agent_dir().join("main-agents")
}
/// omp reads it when a session starts, in the terminal too.
fn teach() -> Result<(), String> {
    let to = agent_dir().join("extensions").join("desk-agents.ts");
    let code = include_str!("agents.ts");
    if std::fs::read_to_string(&to).is_ok_and(|t| t == code) {
        return Ok(());
    }
    std::fs::create_dir_all(to.parent().unwrap()).and_then(|()| std::fs::write(&to, code)).map_err(|e| e.to_string())
}

/// Splits a file into its header and the instructions.
fn parts(text: &str) -> (&str, &str) {
    let Some(rest) = text.strip_prefix("---\n") else { return ("", text) };
    match rest.strip_prefix("---\n").map(|t| ("", t)).or_else(|| rest.split_once("\n---\n")) {
        Some(p) => p,
        None => rest.strip_suffix("\n---").map_or(("", text), |h| (h, "")),
    }
}
fn read(name: &str, text: &str) -> Value {
    let (head, body) = parts(text);
    let mut v = json!({ "name": name, "text": body.trim() });
    for k in KEYS {
        let said = head.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')).unwrap_or_default().trim();
        let bare = ['"', '\''].iter().find_map(|q| said.strip_prefix(*q)?.strip_suffix(*q)).filter(|t| !t.contains(['"', '\''])).unwrap_or(said);
        v[k] = json!(bare);
    }
    v
}
/// The file for what was filled in; lines of the header that are not ours stay.
fn written(old: &str, v: &Value) -> String {
    let line = |k: &str| v[k].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut head: Vec<String> = KEYS.iter().filter(|k| !line(k).is_empty()).map(|k| format!("{k}: {}", line(k))).collect();
    head.extend(parts(old).0.lines().filter(|l| !KEYS.iter().any(|k| l.strip_prefix(k).is_some_and(|r| r.starts_with(':')))).map(String::from));
    let text = v["text"].as_str().unwrap_or_default().trim();
    if head.is_empty() { format!("{text}\n") } else { format!("---\n{}\n---\n{text}\n", head.join("\n")) }
}
fn fits(name: &str) -> Result<(), String> {
    let ok = !name.is_empty() && name.len() <= 64 && name.starts_with(|c: char| c.is_ascii_alphanumeric()) && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    if !ok {
        return Err("A name has up to 64 letters, digits, - or _, and begins with a letter or digit".into());
    }
    // Names that Windows keeps for devices would never become a file.
    let low = name.to_ascii_lowercase();
    if low == "off" || ["con", "nul", "aux", "prn"].contains(&&*low) || low.len() == 4 && (low.starts_with("com") || low.starts_with("lpt")) && low.ends_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("“{name}” cannot be the name of an agent"));
    }
    Ok(())
}

pub fn list() -> Result<Value, String> {
    let mut all: Vec<Value> = vec![];
    for e in std::fs::read_dir(dir()).into_iter().flatten().flatten() {
        let path = e.path();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if path.extension().is_none_or(|x| x != "md") || fits(&name).is_err() {
            continue;
        }
        // One that cannot be read hides none of the others.
        let Ok(f) = notes::read(&path) else { continue };
        let mut v = read(&name, f["text"].as_str().unwrap_or_default());
        v["at"] = f["at"].clone();
        all.push(v);
    }
    all.sort_by_key(|v| v["name"].as_str().unwrap_or_default().to_lowercase());
    if !all.is_empty() {
        teach()?;
    }
    Ok(json!(all))
}

/// `was` is the name it had, empty for a new one, and `at` the time of the file that was opened.
pub fn save(v: &Value) -> Result<Value, String> {
    let (name, was) = (v["name"].as_str().unwrap_or_default().trim(), v["was"].as_str().unwrap_or_default());
    fits(name)?;
    if v["text"].as_str().is_none_or(|t| t.trim().is_empty()) {
        return Err("Write what the agent should do first".into());
    }
    let (from, to) = (dir().join(format!("{was}.md")), dir().join(format!("{name}.md")));
    let old = if was.is_empty() { Value::Null } else { fits(was)?; notes::read(&from)? };
    if !was.is_empty() && old["at"] != v["at"] {
        return Err("This agent changed on the computer while you were writing. Copy your text, then open it again.".into());
    }
    // A name that only changes its capitals is the same file on Windows.
    let same = was.eq_ignore_ascii_case(name);
    if !same && to.exists() {
        return Err(format!("There is already an agent named {name}"));
    }
    teach()?;
    let text = written(old["text"].as_str().unwrap_or_default(), v);
    if same {
        notes::write(&from, &text, v["at"].as_u64())?;
        if was != name {
            std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
        }
    } else {
        notes::write(&to, &text, None)?;
        if !was.is_empty() {
            crate::open::bin(&from)?;
        }
    }
    list()
}
/// Into the Recycle Bin.
pub fn remove(name: &str) -> Result<Value, String> {
    fits(name)?;
    crate::open::bin(&dir().join(format!("{name}.md")))?;
    list()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_back_as_it_was_filled_in() {
        let v = json!({ "description": "Plans\nonly", "model": "a/b", "effort": "", "tools": "read, grep", "skills": "", "deny": "git push*", "text": "Do not edit.\n\n---\nReally." });
        let text = written("---\ntools: x\ncolor: red\n---\nold", &v);
        assert_eq!(text, "---\ndescription: Plans only\nmodel: a/b\ntools: read, grep\ndeny: git push*\ncolor: red\n---\nDo not edit.\n\n---\nReally.\n");
        let back = read("plan", &text);
        assert_eq!((&back["description"], &back["tools"], &back["effort"], &back["text"]), (&json!("Plans only"), &json!("read, grep"), &json!(""), &v["text"]));
        assert_eq!((read("x", "Just words")["text"].clone(), read("x", "---\n---\nhi")["text"].clone()), (json!("Just words"), json!("hi")));
        assert_eq!(written("", &json!({ "text": " hi " })), "hi\n");
    }
    #[test]
    fn a_name_stays_in_the_folder() {
        assert!(["plan", "My-agent_2"].iter().all(|n| fits(n).is_ok()));
        assert!(["", "off", "../x", "a/b", "a.b", "-x", "nul", "COM1", "ü", &"a".repeat(65)].iter().all(|n| fits(n).is_err()));
    }
}
