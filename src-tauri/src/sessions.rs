//! Reads omp's session files directly, so saved chats open without waiting for omp to start.
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{self, BufRead, Read},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

/// How far to look for the first message: omp writes its own setup, over 100 KB of it, before that.
const PREFIX: u64 = 2 * 1024 * 1024;
const MAX_TEXT: usize = 60_000;

pub fn omp_home() -> PathBuf {
    std::env::home_dir().unwrap_or_default().join(std::env::var_os("PI_CONFIG_DIR").unwrap_or_else(|| ".omp".into()))
}

pub fn agent_dir() -> PathBuf {
    std::env::var_os("PI_CODING_AGENT_DIR").map_or_else(|| omp_home().join("agent"), PathBuf::from)
}

type Stamp = (u128, u64);
static CACHE: LazyLock<Mutex<HashMap<PathBuf, (Stamp, Value)>>> = LazyLock::new(Default::default);

/// Every top-level session, newest first. Subagent files live one folder deeper and are skipped.
pub fn list() -> Value {
    let mut cache = CACHE.lock().unwrap();
    let mut out = Vec::new();
    let buckets = fs::read_dir(agent_dir().join("sessions")).into_iter().flatten().flatten();
    for file in buckets.flat_map(|b| fs::read_dir(b.path()).into_iter().flatten().flatten()) {
        let path = file.path();
        if path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let Ok(meta) = file.metadata() else { continue };
        let modified = millis(meta.modified().unwrap_or(UNIX_EPOCH));
        let stamp = (modified, meta.len());
        if cache.get(&path).is_none_or(|(s, _)| *s != stamp) {
            let info = describe(&path, modified, meta.len()).unwrap_or(Value::Null);
            cache.insert(path.clone(), (stamp, info));
        }
        let info = &cache[&path].1;
        if !info.is_null() {
            out.push(info.clone());
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s["modified"].as_u64()));
    Value::Array(out)
}

fn millis(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

fn describe(path: &Path, modified: u128, size: u64) -> Option<Value> {
    let head = io::BufReader::new(fs::File::open(path).ok()?.take(PREFIX));
    let (mut title, mut header, mut first) = (None, None, None);
    for line in head.split(b'\n') {
        let Ok(entry) = serde_json::from_slice::<Value>(&line.ok()?) else { continue };
        match entry["type"].as_str() {
            Some("title") => title = text(&entry["title"]),
            Some("session") => header = Some(entry),
            Some("message") if entry["message"]["role"] == "user" => {
                first = Some(plain(&entry["message"]["content"]));
                break;
            }
            _ => {}
        }
    }
    let header = header?;
    let title = title.or_else(|| text(&header["title"]));
    // An untitled file with no prompt in it is an empty stub; omp hides these too.
    if title.is_none() && first.is_none() && size < PREFIX {
        return None;
    }
    let first: String = first.unwrap_or_default().trim().chars().take(200).collect();
    Some(json!({
        "path": path, "id": header["id"], "cwd": header["cwd"], "title": title, "first": first,
        "modified": modified as u64, "size": size, "fork": header.get("forkTrigger"),
    }))
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn plain(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// True for a file inside omp's session store; clients may not read other files through `read`.
fn inside_store(path: &Path) -> bool {
    let (Ok(path), Ok(root)) = (path.canonicalize(), agent_dir().join("sessions").canonicalize()) else { return false };
    path.starts_with(root)
}

/// The file of a saved session: right in a project's folder of the store, and nothing else in there.
pub fn saved(path: &str) -> Result<PathBuf, String> {
    stored(&agent_dir().join("sessions"), Path::new(path))
}
fn stored(root: &Path, at: &Path) -> Result<PathBuf, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let file = at.canonicalize().map_err(|_| "This session is not on the disk any more")?;
    let ours = at.is_absolute() && file.is_file() && file.extension().is_some_and(|e| e == "jsonl") && file.parent().and_then(Path::parent) == Some(&root);
    if ours { Ok(file) } else { Err("Not an omp session file".into()) }
}

/// Puts a saved session and what its helpers wrote into the system's bin.
pub fn bin(path: &str) -> Result<(), String> {
    saved(path)?;
    let file = Path::new(path);
    let beside = file.with_extension("");
    if beside.is_dir() {
        crate::open::bin(&beside)?;
    }
    crate::open::bin(file)
}

/// The branch ending at `leaf` (default: the last entry), cut to the `limit` entries before `before`.
pub fn read(path: &str, leaf: Option<&str>, before: Option<&str>, limit: usize) -> Result<Value, String> {
    if !inside_store(Path::new(path)) {
        return Err("Not an omp session file".into());
    }
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    Ok(branch(&raw, leaf, before, limit))
}

/// Every entry as one short line, for the history view. omp's own `get_tree` nests one level per entry,
/// which is deeper than a JSON parser accepts after about a hundred messages.
pub fn outline(path: &str) -> Result<Value, String> {
    if !inside_store(Path::new(path)) {
        return Err("Not an omp session file".into());
    }
    Ok(lines_of(&fs::read_to_string(path).map_err(|e| e.to_string())?))
}

fn lines_of(raw: &str) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let mut labels = HashMap::new();
    for e in raw.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|e| e.get("parentId").is_some()) {
        if e["type"] == "label" {
            labels.insert(e["targetId"].to_string(), e["label"].clone());
        }
        let full = if e["message"].is_object() { plain(&e["message"]["content"]) } else { e["summary"].as_str().unwrap_or_default().into() };
        let short: String = full.trim().lines().next().unwrap_or_default().chars().take(160).collect();
        out.push(json!({ "id": e["id"], "parent": e["parentId"], "who": e["message"]["role"].as_str().or(e["type"].as_str()), "text": short }));
    }
    for e in &mut out {
        if let Some(l) = labels.get(&e["id"].to_string()) {
            e["label"] = l.clone();
        }
    }
    json!(out)
}

fn branch(raw: &str, leaf: Option<&str>, before: Option<&str>, limit: usize) -> Value {
    let entries: Vec<Value> = raw.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let index: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.get("parentId").is_some())
        .filter_map(|(i, e)| Some((e["id"].as_str()?, i)))
        .collect();
    let last = entries.iter().rev().find(|e| e.get("parentId").is_some()).and_then(|e| e["id"].as_str());
    let leaf = leaf.filter(|l| index.contains_key(l)).or(last);

    let mut chain = Vec::new();
    let mut seen = vec![false; entries.len()];
    let mut at = leaf.and_then(|l| index.get(l).copied());
    while let Some(i) = at {
        if std::mem::replace(&mut seen[i], true) {
            break; // a damaged file can loop
        }
        if visible(&entries[i]) {
            chain.push(i);
        }
        at = entries[i]["parentId"].as_str().and_then(|p| index.get(p).copied());
    }
    let skip = before.and_then(|b| chain.iter().position(|&i| entries[i]["id"] == b)).map_or(0, |p| p + 1);
    let mut page: Vec<Value> = chain.iter().skip(skip).take(limit).map(|&i| slim(entries[i].clone())).collect();
    page.reverse();
    json!({ "entries": page, "leaf": leaf, "more": chain.len() > skip + limit })
}

fn visible(e: &Value) -> bool {
    match e["type"].as_str() {
        Some("message" | "compaction" | "branch_summary" | "model_change" | "reset_boundary") => true,
        Some("custom_message") => e["display"] != false,
        _ => false,
    }
}

/// Drops what the interface never shows: signatures, shell traces, text past a screenful of screens.
fn slim(mut entry: Value) -> Value {
    if let Some(m) = entry.get_mut("message").and_then(Value::as_object_mut) {
        slim_message(m);
    }
    entry
}

pub fn slim_message(m: &mut Map<String, Value>) {
    m.remove("requestControls");
    m.remove("contextSnapshot");
    if let Some(d) = m.get_mut("details").and_then(Value::as_object_mut) {
        for key in ["trace", "oldText", "newText", "displayContent"] {
            d.remove(key);
        }
        d.values_mut().for_each(clip);
    }
    match m.get_mut("content") {
        Some(Value::Array(blocks)) => {
            for b in blocks.iter_mut().filter_map(Value::as_object_mut) {
                b.remove("thinkingSignature");
                b.remove("textSignature");
                if let Some(t) = b.get_mut("text") {
                    clip(t);
                }
            }
        }
        Some(s) => clip(s),
        None => {}
    }
}

fn clip(v: &mut Value) {
    if let Value::String(s) = v
        && s.len() > MAX_TEXT
    {
        let cut = s.floor_char_boundary(MAX_TEXT);
        let hidden = s.len() - cut;
        s.truncate(cut);
        s.push_str(&format!("\n… {hidden} more bytes, not shown"));
    }
}

/// Images are stored once by hash and referenced as `blob:sha256:<hash>`.
pub fn blob(reference: &str) -> Result<Vec<u8>, String> {
    let hash = reference.rsplit(':').next().unwrap_or_default();
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Bad blob reference".into());
    }
    fs::read(agent_dir().join("blobs").join(hash)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, parent: Option<&str>) -> String {
        json!({"type":"message","id":id,"parentId":parent,"message":{"role":"user","content":id}}).to_string()
    }
    fn ids(v: &Value) -> Vec<&str> {
        v["entries"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_new_session_is_named_by_its_first_message() {
        let f = std::env::temp_dir().join(format!("omp-name-{}.jsonl", std::process::id()));
        let setup = [json!({"type":"title","title":""}), json!({"type":"session","id":"s","cwd":"c"}), json!({"type":"custom","data":"x".repeat(150_000)})].map(|l| l.to_string()).join("\n");
        std::fs::write(&f, format!("{setup}\n{}\n", line("fix the login", None))).unwrap();
        assert_eq!(describe(&f, 0, 150_200).unwrap()["first"], "fix the login");
        std::fs::write(&f, setup).unwrap();
        assert!(describe(&f, 0, 150_100).is_none());
        std::fs::remove_file(f).unwrap();
    }

    #[test]
    fn only_a_session_file_goes_to_the_bin() {
        let root = std::env::temp_dir().join(format!("omp-store-{}", std::process::id()));
        let of = |p: &str| root.join("sessions").join(p);
        std::fs::create_dir_all(of("project/a")).unwrap();
        for f in ["project/a.jsonl", "project/a/helper.jsonl", "project/notes.md", "loose.jsonl", "../key.jsonl"] {
            std::fs::write(of(f), "").unwrap();
        }
        let ok = |p: &Path| stored(&root.join("sessions"), p).is_ok();
        assert!(ok(&of("project/a.jsonl")));
        for p in ["project/a/helper.jsonl", "project/notes.md", "loose.jsonl", "project/../../key.jsonl", "project", "project/none.jsonl"] {
            assert!(!ok(&of(p)), "{p}");
        }
        assert!(!ok(Path::new("project/a.jsonl")));
        crate::open::bin(&of("project/a")).unwrap();
        crate::open::bin(&of("project/a.jsonl")).unwrap();
        assert!(!of("project/a").exists() && !of("project/a.jsonl").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn follows_the_branch_and_pages_backwards() {
        // a ─ b ─ c, and d branching off a
        let raw = [line("a", None), line("b", Some("a")), line("c", Some("b")), line("d", Some("a"))].join("\n");
        assert_eq!(ids(&branch(&raw, None, None, 10)), ["a", "d"]);
        assert_eq!(ids(&branch(&raw, Some("c"), None, 10)), ["a", "b", "c"]);
        let page = branch(&raw, Some("c"), None, 2);
        assert_eq!((ids(&page), &page["more"]), (vec!["b", "c"], &json!(true)));
        let older = branch(&raw, Some("c"), Some("b"), 2);
        assert_eq!((ids(&older), &older["more"]), (vec!["a"], &json!(false)));
    }

    #[test]
    fn outlines_long_sessions_with_labels() {
        let mut raw: Vec<String> = (0..5000).map(|i| line(&i.to_string(), (i > 0).then(|| (i - 1).to_string()).as_deref())).collect();
        raw.push(json!({"type":"label","id":"l","parentId":"4999","targetId":"7","label":"start here"}).to_string());
        let all = lines_of(&raw.join("\n"));
        assert_eq!((all.as_array().unwrap().len(), &all[7]["label"], &all[8]["parent"]), (5001, &json!("start here"), &json!("7")));
    }

    #[test]
    fn survives_loops_and_torn_lines() {
        let raw = [line("a", Some("b")), line("b", Some("a")), "{\"type\":\"mess".into()].join("\n");
        assert_eq!(ids(&branch(&raw, None, None, 10)), ["a", "b"]);
    }

    #[test]
    fn rejects_blob_paths() {
        assert!(blob("blob:sha256:../../agent.db").is_err());
    }

    #[test]
    fn clips_on_a_character_boundary() {
        let mut v = json!("é".repeat(MAX_TEXT));
        clip(&mut v);
        assert!(v.as_str().unwrap().ends_with("more bytes, not shown"));
    }
}
