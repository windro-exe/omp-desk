//! Model servers of your own, kept in omp's `models.yml`. The file stays as its owner wrote it: an entry added here is
//! one line of JSON (which YAML takes as it is) with a mark at its end, and only marked lines are ever taken out again.
use serde_json::{Value, json};

const MARK: &str = " # added in omp desk";

fn section(lines: &[&str]) -> Option<usize> {
    lines.iter().position(|l| l.starts_with("providers:"))
}
/// How far omp's own entries are indented.
fn indent(lines: &[&str], at: usize) -> String {
    let first = lines[at + 1..].iter().find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    let space: String = first.map(|l| l.chars().take_while(|c| *c == ' ').collect()).unwrap_or_default();
    if space.is_empty() { "  ".into() } else { space }
}

pub fn list(text: &str) -> Vec<Value> {
    let entries = text.lines().filter_map(|l| {
        let (id, body) = l.trim().strip_suffix(MARK.trim_start())?.trim_end().split_once(':')?;
        let body: Value = serde_json::from_str(body).ok()?;
        Some(json!({ "id": id.trim_matches('"'), "url": body["baseUrl"], "keyed": body.get("apiKey").is_some() }))
    });
    entries.collect()
}

pub fn add(text: &str, id: &str, entry: &Value) -> Result<String, String> {
    if !id.starts_with(|c: char| c.is_ascii_alphanumeric()) || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err("Use small letters, digits and dashes for the name".into());
    }
    let mut lines: Vec<&str> = text.lines().collect();
    let at = section(&lines).unwrap_or_else(|| {
        lines.push("providers:");
        lines.len() - 1
    });
    match lines[at]["providers:".len()..].split('#').next().unwrap_or_default().trim() {
        "" => {}
        "{}" | "null" | "~" => lines[at] = "providers:",
        _ => return Err("models.yml lists its providers on one line, so nothing can be added to it here".into()),
    }
    let space = indent(&lines, at);
    let taken = |l: &&str| l.strip_prefix(space.as_str()).and_then(|l| l.split_once(':')).is_some_and(|(k, _)| k.trim_matches(['"', '\'']) == id);
    if lines[at + 1..].iter().take_while(|l| l.is_empty() || l.starts_with([' ', '#'])).any(taken) {
        return Err(format!("There already is a provider called {id}"));
    }
    let line = format!("{space}\"{id}\": {entry}{MARK}");
    lines.insert(at + 1, &line);
    Ok(lines.join("\n") + "\n")
}

pub fn remove(text: &str, id: &str) -> Result<String, String> {
    let ours = |l: &&str| l.ends_with(MARK) && l.trim_start().starts_with(&format!("\"{id}\":"));
    let mut lines: Vec<&str> = text.lines().filter(|l| !ours(l)).collect();
    if lines.len() == text.lines().count() {
        return Err("This provider was not added here".into());
    }
    // A section left empty would read as "nothing", which omp does not take for a list of providers.
    if let Some(at) = section(&lines)
        && lines[at].trim_end() == "providers:"
        && !lines[at + 1..].iter().any(|l| l.starts_with(' ') && !l.trim_start().starts_with('#') && !l.trim().is_empty())
    {
        lines[at] = "providers: {}";
    }
    Ok(lines.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# mine\nproviders:\n   mock:\n      baseUrl: http://x/v1\n      apiKey: secret\nproviderIcons:\n   mock: cpu\n";

    #[test]
    fn an_entry_comes_and_goes_without_touching_the_rest() {
        let entry = json!({ "baseUrl": "http://127.0.0.1:1234/v1", "apiKey": "k: #1" });
        let with = add(FILE, "home-box", &entry).unwrap();
        assert!(with.contains("\n   \"home-box\": {"), "{with}");
        assert_eq!(list(&with), [json!({ "id": "home-box", "url": "http://127.0.0.1:1234/v1", "keyed": true })]);
        assert!(!json!(list(&with)).to_string().contains("k: #1"), "a key never leaves the file");
        assert_eq!(remove(&with, "home-box").unwrap(), FILE);
    }

    #[test]
    fn names_that_are_taken_or_unfit_are_refused() {
        assert!(add(FILE, "mock", &json!({})).is_err());
        assert!(add(FILE, "a\n  b", &json!({})).is_err());
        assert!(add(FILE, "--x", &json!({})).is_err());
        assert!(add("providers: { a: { baseUrl: x } }\n", "b", &json!({})).is_err());
        assert!(remove(FILE, "mock").is_err(), "only entries from here may be removed");
    }

    #[test]
    fn a_missing_or_empty_file_works_too() {
        let with = add("", "a", &json!({})).unwrap();
        assert_eq!(remove(&with, "a").unwrap(), "providers: {}\n");
        assert_eq!(add("providers: {}\n", "a", &json!({})).unwrap(), with);
    }
}
