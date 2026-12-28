//! What omp's plugin command does not say as data: the parts inside each plugin, and the marketplace catalogs.
use crate::sessions::{agent_dir, omp_home};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub fn read(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Names in a folder: subfolders holding `inside`, or Markdown files when there is no such file to look for.
fn names(dir: &Path, inside: Option<&str>) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| match inside {
            Some(file) => p.join(file).is_file(),
            None => p.extension().is_some_and(|e| e == "md"),
        })
        .filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
        .collect();
    all.sort();
    all
}

pub fn parts(dir: &Path) -> Value {
    let mcp = read(&dir.join(".mcp.json")).unwrap_or_default();
    let servers = mcp.get("mcpServers").unwrap_or(&mcp).as_object().map(|o| o.keys().cloned().collect::<Vec<_>>());
    json!({
        "skills": names(&dir.join("skills"), Some("SKILL.md")),
        "commands": names(&dir.join("commands"), None),
        "agents": names(&dir.join("agents"), None),
        "servers": servers.unwrap_or_default(),
        "desk": read(&dir.join("omp-desk.json")),
        "hooks": dir.join("hooks/hooks.json").is_file(),
        "about": read(&dir.join(".claude-plugin/plugin.json")).map(|p| p["description"].clone()),
    })
}

/// A plugin whose folder is the whole marketplace has only the skills the marketplace names for it.
fn named(dir: &Path, entry: &Value) -> Option<Vec<String>> {
    let whole = entry["source"].as_str().is_some_and(|s| s.split('/').all(|p| p.is_empty() || p == "."));
    let list = entry["skills"].as_array().filter(|l| whole && !l.is_empty())?;
    Some(list.iter().filter_map(Value::as_str).flat_map(|s| {
        let at = dir.join(s.trim_start_matches("./"));
        if at.join("SKILL.md").is_file() { at.file_name().map(|n| n.to_string_lossy().into()).into_iter().collect() } else { names(&at, Some("SKILL.md")) }
    }).collect())
}

/// The marketplaces that were added, as omp keeps them.
pub fn known() -> Vec<Value> {
    read(&omp_home().join("marketplaces.json")).and_then(|v| v["marketplaces"].as_array().cloned()).unwrap_or_default()
}

/// `omp plugin list --json`, with each plugin's parts, and every catalog the user has added.
pub fn describe(mut installed: Value) -> Value {
    for p in installed["npm"].as_array_mut().into_iter().flatten() {
        p["parts"] = parts(Path::new(p["path"].as_str().unwrap_or_default()));
    }
    for p in installed["marketplace"].as_array_mut().into_iter().flatten() {
        let dir = Path::new(p["entries"][0]["installPath"].as_str().unwrap_or_default());
        let (name, market) = p["id"].as_str().and_then(|id| id.rsplit_once('@')).unwrap_or_default();
        let catalog = known().into_iter().find(|m| m["name"] == market).and_then(|m| read(Path::new(m["catalogPath"].as_str()?))).unwrap_or_default();
        let entry = catalog["plugins"].as_array().into_iter().flatten().find(|e| e["name"] == name);
        let mut all = parts(dir);
        if let Some(own) = entry.and_then(|e| named(dir, e)) {
            all["skills"] = json!(own);
        }
        p["parts"] = all;
    }
    let sources = known().into_iter().map(|m| {
        let catalog = read(Path::new(m["catalogPath"].as_str().unwrap_or_default())).unwrap_or_default();
        let plugins = catalog["plugins"].as_array().into_iter().flatten().map(|p| {
            json!({ "name": p["name"], "description": p["description"], "version": p["version"], "category": p["category"], "homepage": p["homepage"] })
        });
        json!({ "name": m["name"], "from": m["sourceUri"], "updated": m["updatedAt"], "plugins": plugins.collect::<Vec<_>>() })
    });
    installed["sources"] = sources.collect();
    // Extensions that are loose files, not plugins, are described here.
    installed["desk"] = read(&agent_dir().join("omp-desk.json")).unwrap_or_default();
    installed
}

/// omp prints saved secrets here in full. The interface only needs to know that there is one.
pub fn hide_secrets(mut config: Value) -> Value {
    let secret: Vec<String> = config["schema"].as_object().into_iter().flatten().filter(|(_, s)| s["secret"] == true).map(|(k, _)| k.clone()).collect();
    for key in secret {
        if config["settings"].get(&key).is_some() {
            config["settings"][&key] = Value::Null;
        }
    }
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_tells_what_it_adds_to_the_app() {
        let dir = std::env::temp_dir().join(format!("omp-desk-parts-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(parts(&dir)["desk"], Value::Null);
        fs::write(dir.join("omp-desk.json"), r#"{"buttons":[{"name":"Log","run":"/log"}]}"#).unwrap();
        assert_eq!(parts(&dir)["desk"]["buttons"][0]["run"], "/log");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plugins_that_share_a_folder_have_their_own_skills() {
        let dir = std::env::temp_dir().join(format!("omp-desk-named-{}", std::process::id()));
        for s in ["skills/a", "skills/b", "more/c"] {
            fs::create_dir_all(dir.join(s)).unwrap();
            fs::write(dir.join(s).join("SKILL.md"), "").unwrap();
        }
        let of = |source: &str| named(&dir, &json!({ "source": source, "skills": ["./skills/a", "./more"] }));
        let (whole, own) = (of("./"), of("./plugins/x"));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((whole, own), (Some(vec!["a".into(), "c".into()]), None));
    }

    #[test]
    fn saved_secrets_never_leave_the_computer() {
        let shown = hide_secrets(json!({
            "settings": { "token": "abc", "limit": 3 },
            "schema": { "token": { "secret": true }, "other": { "secret": true }, "limit": {} },
        }));
        assert_eq!(shown["settings"], json!({ "token": null, "limit": 3 }));
    }
}
