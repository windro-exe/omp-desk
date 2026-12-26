//! What omp's plugin command does not say as data: the parts inside each plugin, and the marketplace catalogs.
use crate::sessions::{agent_dir, omp_home};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn read(path: &Path) -> Option<Value> {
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

fn parts(dir: &Path) -> Value {
    let mcp = read(&dir.join(".mcp.json")).unwrap_or_default();
    let servers = mcp.get("mcpServers").unwrap_or(&mcp).as_object().map(|o| o.keys().cloned().collect::<Vec<_>>());
    json!({
        "skills": names(&dir.join("skills"), Some("SKILL.md")),
        "commands": names(&dir.join("commands"), None),
        "agents": names(&dir.join("agents"), None),
        "servers": servers.unwrap_or_default(),
        "desk": read(&dir.join("omp-desk.json")),
        "about": read(&dir.join(".claude-plugin/plugin.json")).map(|p| p["description"].clone()),
    })
}

/// `omp plugin list --json`, with each plugin's parts, and every catalog the user has added.
pub fn describe(mut installed: Value) -> Value {
    for p in installed["npm"].as_array_mut().into_iter().flatten() {
        p["parts"] = parts(Path::new(p["path"].as_str().unwrap_or_default()));
    }
    for p in installed["marketplace"].as_array_mut().into_iter().flatten() {
        p["parts"] = parts(Path::new(p["entries"][0]["installPath"].as_str().unwrap_or_default()));
    }
    let known = read(&omp_home().join("marketplaces.json")).unwrap_or_default();
    let sources = known["marketplaces"].as_array().into_iter().flatten().map(|m| {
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
    fn saved_secrets_never_leave_the_computer() {
        let shown = hide_secrets(json!({
            "settings": { "token": "abc", "limit": 3 },
            "schema": { "token": { "secret": true }, "other": { "secret": true }, "limit": {} },
        }));
        assert_eq!(shown["settings"], json!({ "token": null, "limit": 3 }));
    }
}
