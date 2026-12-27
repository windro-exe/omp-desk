//! Reads omp's session files directly, so saved chats open without waiting for omp to start.
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{self, BufRead, Read, Seek, SeekFrom},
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
/// `open` are the files omp has open now.
pub fn list(open: &[String]) -> Value {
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
    gather(&mut out, open);
    Value::Array(out)
}

/// Going back in a conversation makes omp go on in a new file and leave the old one as it was. All of them are one
/// conversation: the one that is open stands for it, else the one with the newest message. The others are its `versions`.
fn gather(all: &mut [Value], open: &[String]) {
    fn top(up: &HashMap<String, String>, id: &str) -> String {
        let mut at = id;
        while let Some(next) = up.get(at) {
            at = next;
        }
        at.into()
    }
    // A file that is gone still holds together those that came from it.
    let mut up = HashMap::new();
    for s in all.iter() {
        for kin in s["kin"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let (a, b) = (top(&up, s["id"].as_str().unwrap_or_default()), top(&up, kin));
            if a != b {
                up.insert(a, b);
            }
        }
    }
    // A copy is the same conversation as long as only the copy went on. Once both do, they are two.
    let mut copies: Vec<(u64, String, String)> = all.iter().filter_map(|s| Some((s["copied"].as_u64()?, s["id"].as_str()?.into(), s["from"].as_str()?.into()))).collect();
    copies.sort();
    for (at, copy, from) in copies {
        let (a, b) = (top(&up, &copy), top(&up, &from));
        let went_on = all.iter().any(|s| s["fork"] != "task" && s["last"].as_u64() > Some(at) && top(&up, s["id"].as_str().unwrap_or_default()) == b);
        if a != b && !went_on {
            up.insert(a, b);
        }
    }
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, s) in all.iter_mut().enumerate() {
        // An agent's own session is never a row of the list.
        s["hidden"] = (s["fork"] == "task").into();
        if s["fork"] != "task" {
            groups.entry(top(&up, s["id"].as_str().unwrap_or_default())).or_default().push(i);
        }
    }
    for mut g in groups.into_values().filter(|g| g.len() > 1) {
        let is_open = |s: &Value| open.iter().any(|p| s["path"] == p.as_str());
        g.sort_by_key(|&i| std::cmp::Reverse((is_open(&all[i]), all[i]["last"].as_u64(), all[i]["modified"].as_u64())));
        let first = all[g[0]]["path"].clone();
        let older: Vec<Value> = g[1..].iter().map(|&i| { let s = &all[i]; json!({ "path": s["path"], "id": s["id"], "last": s["last"], "said": s["said"] }) }).collect();
        for &i in &g[1..] {
            (all[i]["hidden"], all[i]["of"]) = (true.into(), first.clone());
        }
        all[g[0]]["versions"] = older.into();
    }
}

/// The files of one conversation, whichever of them is asked for.
pub fn versions(path: &str) -> Vec<String> {
    let all = list(&[]);
    let all = all.as_array().into_iter().flatten();
    let first = all.clone().find(|s| s["path"] == path).map_or(json!(path), |s| s.get("of").unwrap_or(&s["path"]).clone());
    let mut out: Vec<String> = all.filter(|s| s["path"] == first || s["of"] == first).filter_map(|s| s["path"].as_str().map(String::from)).collect();
    if !out.iter().any(|p| p == path) {
        out.push(path.into());
    }
    out
}

fn millis(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// A moment written as `2026-12-26T03:14:15.000Z`, in ms.
pub fn when(t: &str) -> f64 {
    let n: Vec<i64> = t.split(|c: char| !c.is_ascii_digit()).take(7).filter_map(|x| x.parse().ok()).collect();
    let [y, m, d, h, min, s, ref ms @ ..] = n[..] else { return 0.0 };
    // Days since 1970, by the calendar that starts its years in March.
    let y = if m <= 2 { y - 1 } else { y };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * ((m + 9) % 12) + 2) / 5 + d - 719_469;
    ((((days * 24 + h) * 60 + min) * 60 + s) * 1000 + ms.first().unwrap_or(&0)) as f64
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
    let (last, said) = end(path, size).unwrap_or_default();
    let back = matches!(header["forkTrigger"].as_str(), Some("rewind" | "edit" | "retry"));
    let parent = Path::new(header["parentSession"].as_str().unwrap_or_default()).file_stem().and_then(|n| n.to_str()?.rsplit('_').next());
    let kin: Vec<&str> = parent.into_iter().chain(header["branchOf"].as_str()).filter(|_| back).collect();
    let copied = header["timestamp"].as_str().filter(|_| header["forkTrigger"] == "fork").map(|t| when(t) as u64);
    Some(json!({
        "path": path, "id": header["id"], "cwd": header["cwd"], "title": title, "first": first,
        "modified": modified as u64, "size": size, "fork": header.get("forkTrigger"),
        "kin": kin, "from": parent, "copied": copied, "last": last.unwrap_or(modified as u64), "said": said,
    }))
}

/// When the last message came, and the start of the last one from the user. The time of the file says less: only opening it changes that.
fn end(path: &Path, size: u64) -> Option<(Option<u64>, String)> {
    // shortcut: a last message further than this from the end counts by the time of its file.
    const TAIL: u64 = 512 * 1024;
    let mut file = fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(size.saturating_sub(TAIL))).ok()?;
    let mut raw = Vec::new();
    file.take(TAIL).read_to_end(&mut raw).ok()?;
    let mut last = None;
    for line in raw.rsplit(|b| *b == b'\n') {
        let Ok(e) = serde_json::from_slice::<Value>(line) else { continue };
        if e["type"] != "message" {
            continue;
        }
        last = last.or(e["message"]["timestamp"].as_u64());
        if e["message"]["role"] == "user" {
            return Some((last, plain(&e["message"]["content"]).trim().lines().next().unwrap_or_default().chars().take(60).collect()));
        }
    }
    Some((last, String::new()))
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
    fn versions_of_a_conversation_are_one_row() {
        let s = |id: &str, fork: Option<&str>, kin: &[&str], last: u64| json!({ "path": id, "id": id, "fork": fork, "kin": kin, "last": last, "modified": 9, "said": "" });
        let rows = |all: &[Value], open: &[&str]| {
            let mut all = all.to_vec();
            gather(&mut all, &open.iter().map(|p| p.to_string()).collect::<Vec<_>>());
            all.iter().filter(|s| s["hidden"] == false).map(|s| (s["id"].as_str().unwrap().to_string(), s["versions"].as_array().map_or(0, Vec::len))).collect::<Vec<_>>()
        };
        let row = |id: &str, n: usize| (id.to_string(), n);
        // The newest message counts, also when the first file is gone and only its name joins the others.
        let all = [s("a", None, &[], 5), s("b", Some("rewind"), &["a"], 4), s("c", Some("edit"), &["b", "a"], 8), s("copy", Some("fork"), &[], 3), s("agent", Some("task"), &[], 9)];
        assert_eq!(rows(&all, &[]), [row("c", 2), row("copy", 0)]);
        assert_eq!(rows(&[all[2].clone(), s("d", Some("rewind"), &["a"], 9)], &[]), [row("d", 1)]);
        // The one at work stands for them, even when another has a newer message.
        assert_eq!(rows(&all, &["b"]), [row("b", 2), row("copy", 0)]);
        // A copy takes the row of an original that was left as it was, whichever version of it that is; not of one that went on.
        let copy = |last: u64| json!({ "path": "copy", "id": "copy", "fork": "fork", "from": "b", "copied": 6, "kin": [], "last": last, "modified": 9, "said": "" });
        assert_eq!(rows(&[all[0].clone(), all[1].clone(), copy(7)], &[]), [row("copy", 2)]);
        assert_eq!(rows(&[all[0].clone(), all[1].clone(), all[2].clone(), copy(7)], &[]), [row("c", 2), row("copy", 0)]);
        assert_eq!([when("2026-12-27T14:37:10.315Z"), when("2024-02-29T00:00:00Z"), when("soon")], [1_798_382_230_315.0, 1_709_164_800_000.0, 0.0]);
        // One that went back but is alone is not lost.
        assert_eq!(rows(&all[1..2], &[]), [row("b", 0)]);
    }

    #[test]
    fn the_last_message_dates_a_session() {
        let f = std::env::temp_dir().join(format!("omp-end-{}_x.jsonl", std::process::id()));
        let say = |role: &str, at: u64, text: &str| json!({"type":"message","message":{"role":role,"timestamp":at,"content":text}}).to_string();
        let head = json!({"type":"session","id":"s","cwd":"c","forkTrigger":"rewind","parentSession":"C:/x/2026_abc.jsonl","branchOf":"abc"}).to_string();
        std::fs::write(&f, [head, say("user", 1, "go"), say("user", 2, "now this\nand more"), say("assistant", 3, "x"), json!({"type":"custom","data":"later"}).to_string()].join("\n")).unwrap();
        let d = describe(&f, 99, std::fs::metadata(&f).unwrap().len()).unwrap();
        assert_eq!((&d["last"], &d["said"], &d["kin"]), (&json!(3), &json!("now this"), &json!(["abc", "abc"])));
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
