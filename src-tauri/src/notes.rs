//! The Markdown files omp takes its instructions from, and the other ones of a project: listing, reading and writing them.
use crate::{open, sessions::agent_dir};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Name, what omp does with it, and whether it is offered before it exists.
const OMP: [(&str, &str, bool); 7] = [
    ("APPEND_SYSTEM.md", "Added to omp’s own system prompt. The best place for how omp should work.", true),
    ("RULES.md", "Rules omp must always keep to.", true),
    ("SYSTEM.md", "Takes the place of omp’s own system prompt. Most people want APPEND_SYSTEM.md instead.", true),
    ("SYSTEM_TEMPLATE.md", "The whole system prompt as a template. A mistake in it makes omp use its own.", false),
    ("WATCHDOG.md", "What the advisor looks out for.", true),
    ("TITLE_SYSTEM.md", "How omp names your sessions.", false),
    ("PERSONALITY.md", "How omp talks. Used instead of the personality in the settings.", true),
];

fn at(path: &Path) -> Option<u64> {
    let t = std::fs::metadata(path).ok().filter(|m| m.is_file())?.modified().ok()?;
    Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64)
}

/// `files` are those of the project, named from `cwd`. Without a project `cwd` is empty.
pub fn list(cwd: &str, files: &Value) -> Value {
    let mut all: Vec<(PathBuf, Value)> = vec![];
    let mut add = |group: &str, name: &str, text: &str, path: PathBuf, offer: bool| {
        let when = at(&path);
        if (offer || when.is_some()) && !all.iter().any(|a| a.0 == path) {
            all.push((path.clone(), json!({ "group": group, "name": name, "text": text, "path": path, "at": when })));
        }
    };
    let agents = |dir: PathBuf| {
        let mut l: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
        l.sort();
        l
    };
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let home = agent_dir();
    add("Everywhere", "AGENTS.md", "What omp should know about you and your work, in every project.", home.join("AGENTS.md"), true);
    for (file, text, offer) in OMP {
        add("Everywhere", file, text, home.join(file), offer);
    }
    for p in agents(home.join("agents")) {
        add("Your agents", &name(&p), "An agent of your own, for every project.", p, false);
    }
    if !cwd.is_empty() {
        let root = Path::new(cwd);
        add("This project", "AGENTS.md", "What omp should know about this project.", root.join("AGENTS.md"), true);
        add("This project", "CLAUDE.md", "The same for Claude Code. omp reads it too.", root.join("CLAUDE.md"), false);
        let own = root.join(".omp");
        add("This project", ".omp/AGENTS.md", "What omp alone should know about this project.", own.join("AGENTS.md"), false);
        for (file, text, _) in OMP.iter().filter(|f| f.0 != "PERSONALITY.md") {
            let text = if *file == "APPEND_SYSTEM.md" { "Added to omp’s own system prompt here, instead of your own one from above." } else { text };
            add("This project", &format!(".omp/{file}"), text, own.join(file), *file == "APPEND_SYSTEM.md");
        }
        for p in agents(own.join("agents")) {
            add("This project", &format!(".omp/agents/{}", name(&p)), "An agent for this project.", p, false);
        }
        let mut rest: Vec<&str> = files.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|f| f.to_lowercase().ends_with(".md")).collect();
        rest.sort_by_key(|f| (f.matches('/').count(), f.to_lowercase()));
        // shortcut: the first 200, those nearest to the top; give the list a search when a project needs more.
        for f in rest.into_iter().take(200) {
            add("Other Markdown files", f, "", root.join(f).components().collect(), false);
        }
    }
    all.into_iter().map(|a| a.1).collect()
}

/// Only what `list` names can be read and written here.
pub fn known(list: &Value, path: &str) -> Result<PathBuf, String> {
    list.as_array().into_iter().flatten().find(|n| n["path"] == path).map(|_| path.into()).ok_or_else(|| "omp desk does not edit this file".into())
}

pub fn read(path: &Path) -> Result<Value, String> {
    let when = at(path);
    let text = match std::fs::read(path) {
        Ok(b) if b.len() > 1 << 20 => return Err("This file is too large to edit here".into()),
        Ok(b) => String::from_utf8(b).map_err(|_| "This file is not plain text")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    Ok(json!({ "text": text.trim_start_matches('\u{feff}').replace("\r\n", "\n"), "at": when }))
}

/// `was` is the time of the file that the text began from. An empty text takes the file away, into the Recycle Bin.
pub fn write(path: &Path, text: &str, was: Option<u64>) -> Result<Value, String> {
    if at(path) != was {
        return Err("This file changed on the computer while you were writing. Copy your text, then undo your changes to see the new one.".into());
    }
    let old = std::fs::read_to_string(path).unwrap_or_default();
    if text.trim().is_empty() {
        if was.is_some() {
            open::bin(path)?;
        }
        return read(path);
    }
    let mut text = if old.contains("\r\n") { text.replace('\n', "\r\n") } else { text.to_string() };
    if old.starts_with('\u{feff}') {
        text.insert(0, '\u{feff}');
    }
    // A link stays a link: its target is written. Whole or not at all.
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let err = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(real.parent().ok_or("This file has no folder")?).map_err(err)?;
    let new = real.with_extension("md.new");
    std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, &real)).map_err(|e| {
        let _ = std::fs::remove_file(&new);
        e.to_string()
    })?;
    read(path)
}

/// A new folder in the one that is listed. Gives back its path.
pub fn folder(dir: &str, name: &str) -> Result<Value, String> {
    let name = name.trim();
    let bad = name.is_empty() || name.ends_with('.') || name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c));
    if bad {
        return Err(r#"A folder’s name cannot be empty, end with a dot, or have any of \ / : * ? " < > |"#.into());
    }
    let dir = Path::new(dir);
    if !dir.is_dir() {
        return Err("Choose a place for the folder first".into());
    }
    let path = dir.join(name);
    match std::fs::create_dir(&path) {
        Ok(()) => Ok(json!(path)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!("There is already something called {name} here")),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_written_whole_and_never_over_a_newer_one() {
        let dir = std::env::temp_dir().join(format!("omp-desk-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.display().to_string();
        let made = folder(&cwd, " new one ").unwrap();
        assert!(Path::new(made.as_str().unwrap()).is_dir() && folder(&cwd, "new one").is_err());
        assert!(["", "..", "a/b", "a\\b", "c:", "x."].iter().all(|n| folder(&cwd, n).is_err()));

        std::fs::write(dir.join("README.md"), "a\r\nb\r\n").unwrap();
        let all = list(&cwd, &json!(["README.md", "docs/gone.md", "main.rs"]));
        let named = |n: &str| all.as_array().unwrap().iter().filter(|x| x["group"] != "Everywhere" && x["name"] == n).count();
        assert_eq!((named("README.md"), named("docs/gone.md"), named("main.rs"), named(".omp/APPEND_SYSTEM.md"), named(".omp/SYSTEM.md")), (1, 0, 0, 1, 0));
        assert!(known(&all, &dir.join("main.rs").display().to_string()).is_err());

        let p = known(&all, &dir.join("README.md").display().to_string()).unwrap();
        let n = read(&p).unwrap();
        assert_eq!(n["text"], "a\nb\n");
        assert!(write(&p, "x", Some(1)).is_err() && write(&p, "x", None).is_err());
        write(&p, "a\nc\n", n["at"].as_u64()).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"a\r\nc\r\n");
        // One in a folder that is not there yet; clearing one that never was does nothing.
        let q = dir.join(".omp").join("APPEND_SYSTEM.md");
        assert!(write(&q, " \n", None).unwrap()["at"].is_null() && !q.exists());
        assert!(write(&q, "hi", None).unwrap()["at"].is_u64());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
