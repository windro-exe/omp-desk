//! Where plugins come from: npm, GitHub and the marketplaces you added. What any address or copied line means, and what is in it.
use crate::plugins;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use url::Url;

/// The system brings a program that fetches; it knows the system's certificates and proxies.
pub fn curl(web: &str) -> Command {
    #[cfg(windows)]
    let mut c = Command::new(std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\curl.exe"));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    #[cfg(not(windows))]
    let mut c = Command::new("curl");
    // No settings of the user's own, which could turn the checks off.
    c.args(["-q", "-fsSL", "--proto", web, "--proto-redir", web, "--connect-timeout", "15", "-A", "omp-desk"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}
type Page = Result<Value, String>;
/// GitHub answers a computer without an account only so many times an hour.
static KEPT: LazyLock<Mutex<HashMap<String, (Instant, Value)>>> = LazyLock::new(Default::default);
fn page(at: &str) -> Page {
    if let Some((_, v)) = KEPT.lock().unwrap().get(at).filter(|k| k.0.elapsed() < Duration::from_secs(1800)) {
        return Ok(v.clone());
    }
    let site = Url::parse(at).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    let name = if site.contains("npm") { "npm" } else { "GitHub" };
    let out = curl("=https").args(["--max-time", "20", "--max-filesize", "20000000"]).arg(at).output().map_err(|e| format!("curl does not run here: {e}"))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        return Err(match said.rsplit(' ').next().unwrap_or_default().trim() {
            "404" => format!("{name} does not have this."),
            "403" | "429" => format!("{name} wants a break after many requests. Try again in a few minutes."),
            _ => format!("{name} did not answer. Try again in a moment."),
        });
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| format!("{name} answered with something else than expected."))?;
    let mut kept = KEPT.lock().unwrap();
    kept.retain(|_, k| k.0.elapsed() < Duration::from_secs(1800));
    kept.insert(at.into(), (Instant::now(), v.clone()));
    Ok(v)
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// What the open sites have for these words. A site that does not answer is named; the others still count.
pub fn search(q: &str) -> Value {
    let ask = |site: &str, params: &[(&str, &str)]| page(Url::parse_with_params(site, params).expect("our own address").as_str());
    let npm = |tag: &str| ask("https://registry.npmjs.org/-/v1/search", &[("text", &format!("keywords:{tag} {q}")), ("size", "40")]);
    let (omp, pi, hub) = std::thread::scope(|s| {
        let (a, b) = (s.spawn(|| npm("omp-plugin")), s.spawn(|| npm("pi-package")));
        let hub = ask("https://api.github.com/search/repositories", &[("q", &format!("{q} topic:claude-code-marketplace")), ("sort", "stars"), ("per_page", "40")]);
        (a.join().expect("no panic"), b.join().expect("no panic"), hub)
    });
    let (mut hits, mut missed) = (vec![], vec![]);
    for (kind, got) in [("omp", omp), ("pi", pi)] {
        match got {
            Ok(v) => for o in list(&v["objects"]) {
                let p = &o["package"];
                let id = format!("npm:{}", text(p, "name"));
                if !hits.iter().any(|h: &Value| h["id"] == *id) {
                    hits.push(json!({ "id": id, "kind": kind, "name": p["name"], "text": p["description"], "count": o["downloads"]["weekly"] }));
                }
            },
            Err(e) if !missed.contains(&e) => missed.push(e),
            Err(_) => {}
        }
    }
    match hub {
        Ok(v) => hits.extend(list(&v["items"]).map(|r| json!({ "id": format!("github:{}", text(r, "full_name")), "kind": "market", "name": r["name"], "text": r["description"], "count": r["stargazers_count"] }))),
        Err(e) => missed.push(e),
    }
    json!({ "hits": hits, "missed": missed })
}

#[derive(Debug, PartialEq)]
enum What {
    Npm { name: String, version: String },
    Hub(String),
    /// Of a marketplace that was added: `name@marketplace`.
    Plugin(String),
    Folder(String),
    /// Another address on the web. Nobody can be asked about it.
    Web(String),
}
fn plain(t: &str, more: &str) -> bool {
    !t.is_empty() && !t.starts_with(['-', '.']) && t.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
}
fn repo(path: &str) -> Option<String> {
    let mut p = path.trim_matches('/').split('/');
    let (o, r) = (p.next()?, p.next()?.split(['#', '?']).next()?.trim_end_matches(".git"));
    (plain(o, "-") && plain(r, "-_.")).then(|| format!("{o}/{r}"))
}
/// An address, a name, or a whole line copied from somewhere. `markets` are the names of those that were added.
fn understand(typed: &str, markets: &[String]) -> Result<What, String> {
    let unsure = || format!("“{}” is no package, repository or folder.", typed.trim());
    let whole = typed.trim().trim_matches(['"', '\'', '`']);
    const LEAD: [&str; 20] = ["$", ">", "omp", "pi", "claude", "npm", "npx", "bun", "pnpm", "yarn", "plugin", "/plugin", "/plugins", "marketplace", "/marketplace", "install", "i", "add", "-g", "--global"];
    // On Linux "/plugin install x" looks like a folder too.
    if Path::new(whole).is_absolute() && !whole.split_whitespace().next().is_some_and(|w| LEAD.contains(&w)) {
        return if Path::new(whole).is_dir() { Ok(What::Folder(whole.into())) } else { Err("There is no such folder.".into()) };
    }
    let words: Vec<&str> = whole.split_whitespace().collect();
    let at = if words.len() > 1 { words.iter().position(|w| !LEAD.contains(w)).ok_or_else(unsure)? } else { 0 };
    let t = words.get(at).ok_or_else(unsure)?.trim_matches(['"', '\'', '`']);
    // Only what follows a command may be more than one word.
    if at == 0 && words.len() > 1 {
        return Err(unsure());
    }
    if at > 0 && Path::new(t).is_absolute() {
        // A folder's name may have spaces, so it is all that follows the command.
        let rest = whole[words[at].as_ptr() as usize - whole.as_ptr() as usize..].trim_matches(['"', '\'', '`']);
        return understand(if Path::new(rest).is_dir() { rest } else { t }, markets);
    }
    if let Some(r) = t.strip_prefix("github:").or(t.strip_prefix("git@github.com:")) {
        return repo(r).map(What::Hub).ok_or_else(unsure);
    }
    let link = if t.starts_with("github.com/") || t.starts_with("www.npmjs.com/") || t.starts_with("npmjs.com/") { format!("https://{t}") } else { t.into() };
    if link.starts_with("https://") || link.starts_with("http://") {
        let u = Url::parse(&link).map_err(|_| unsure())?;
        let page = |lead: &str| u.path().strip_prefix(lead).map(|p| p.trim_matches('/').replace("%40", "@")).filter(|p| !p.is_empty());
        return match u.host_str().unwrap_or_default().trim_start_matches("www.") {
            "github.com" => repo(u.path()).map(What::Hub).ok_or_else(unsure),
            "npmjs.com" => {
                let p = page("/package/").ok_or_else(unsure)?;
                understand(&p.replace("/v/", "@"), &[])
            }
            "pi.dev" => understand(&page("/packages/").ok_or_else(unsure)?, &[]),
            _ => Ok(What::Web(link)),
        };
    }
    if let Some((name, market)) = t.rsplit_once('@').filter(|(_, m)| markets.iter().any(|x| x == m)) {
        return if plain(name, "-_.") { Ok(What::Plugin(format!("{name}@{market}"))) } else { Err(unsure()) };
    }
    let t = t.strip_prefix("npm:").unwrap_or(t);
    let (name, version) = t.char_indices().skip(1).find(|c| c.1 == '@').map_or((t, "latest"), |(i, _)| (&t[..i], &t[i + 1..]));
    let good = match name.strip_prefix('@') {
        Some(scoped) => scoped.split_once('/').is_some_and(|(s, n)| plain(s, "-_.~") && plain(n, "-_.~")),
        None if name.contains('/') => return repo(name).map(What::Hub).ok_or_else(unsure),
        None => plain(name, "-_.~"),
    };
    if good && plain(version, "-_.+") { Ok(What::Npm { name: name.into(), version: version.into() }) } else { Err(unsure()) }
}

/// The parts of a plugin that lies in a folder of a repository. `only` are the skills its marketplace names: with
/// the whole repository as its folder it has no others, else they come on top, as omp reads it.
fn inside(files: &[&str], base: &str, only: &[String]) -> Value {
    let under = |dir: &str, end: &str| -> Vec<String> {
        let lead = format!("{base}{dir}");
        files.iter().filter_map(|f| f.strip_prefix(&lead)?.strip_suffix(end)).filter(|n| !n.is_empty() && !n.contains('/')).map(String::from).collect()
    };
    let mut skills = if only.is_empty() || !base.is_empty() { under("skills/", "/SKILL.md") } else { vec![] };
    skills.extend(
        files.iter().filter_map(|f| f.strip_suffix("/SKILL.md")).filter(|f| only.iter().any(|o| *f == o || f.starts_with(&format!("{o}/")))).map(|f| f.rsplit('/').next().unwrap_or(f).to_string()),
    );
    skills.sort();
    skills.dedup();
    json!({ "skills": skills, "commands": under("commands/", ".md"), "agents": under("agents/", ".md"), "servers": [], "hooks": files.iter().any(|f| *f == format!("{base}hooks/hooks.json")) })
}
/// A folder as a marketplace names it: without dots, ending in a slash.
fn folder(path: &str) -> String {
    let p: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if p.is_empty() { String::new() } else { p.join("/") + "/" }
}
fn raw(repo: &str, at: &str, file: &str) -> Page {
    page(&format!("https://raw.githubusercontent.com/{repo}/{at}/{file}"))
}
fn contents(repo: &str, at: &str, base: &str, only: &[String]) -> Page {
    let tree = page(&format!("https://api.github.com/repos/{repo}/git/trees/{at}?recursive=1"))?;
    let files: Vec<&str> = list(&tree["tree"]).filter_map(|f| f["path"].as_str()).collect();
    let mut parts = inside(&files, base, only);
    let mcp = format!("{base}.mcp.json");
    if files.contains(&&*mcp) {
        let v = raw(repo, at, &mcp).unwrap_or_default();
        parts["servers"] = v.get("mcpServers").unwrap_or(&v).as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).into();
    }
    Ok(parts)
}
/// What omp reads of a package: how many programs it starts and what else it brings.
fn package(p: &Value) -> Option<Value> {
    let (m, by) = if p["omp"].is_object() { (&p["omp"], "omp") } else if p["pi"].is_object() { (&p["pi"], "pi") } else { return None };
    Some(json!({ "for": by, "extensions": list(&m["extensions"]).count(), "skills": m["skills"].is_array(), "settings": m["settings"].is_object() }))
}
fn person(v: &Value) -> &str {
    v["name"].as_str().or(v["login"].as_str()).or(v.as_str()).unwrap_or_default()
}
fn market(v: &Value) -> bool {
    v["name"].is_string() && v["plugins"].is_array()
}
const LISTS: [&str; 2] = [".omp-plugin/marketplace.json", ".claude-plugin/marketplace.json"];
fn names(v: &Value) -> Vec<&str> {
    list(&v["plugins"]).filter_map(|p| p["name"].as_str()).collect()
}

/// All there is to know about something before it is installed, and how omp installs it.
pub fn about(typed: &str) -> Page {
    let known = plugins::known();
    let markets: Vec<String> = known.iter().map(|m| text(m, "name").into()).collect();
    let install = |spec: &str| json!({ "args": ["install", spec], "line": format!("omp plugin install {}", if spec.contains(' ') { format!("\"{spec}\"") } else { spec.into() }) });
    let add = |spec: &str, v: &Value| json!({ "args": ["marketplace", "add", spec], "line": format!("omp plugin marketplace add {}", if spec.contains(' ') { format!("\"{spec}\"") } else { spec.into() }), "market": v["name"], "plugins": names(v) });
    let (mut out, how) = match understand(typed, &markets)? {
        What::Npm { name, version } => {
            let p = page(&format!("https://registry.npmjs.org/{}/{version}", name.replace('/', "%2f")))?;
            let made = package(&p).ok_or_else(|| format!("{name} is on npm, but it is no plugin for omp."))?;
            let from = text(&p["repository"], "url").trim_start_matches("git+").trim_end_matches(".git").to_string();
            let spec = if version == "latest" { name.clone() } else { format!("{name}@{version}") };
            // Only the search tells how many use it and when it changed; without that the rest still shows.
            let seen = page(Url::parse_with_params("https://registry.npmjs.org/-/v1/search", [("text", &*name), ("size", "5")]).expect("our own address").as_str()).unwrap_or_default();
            let seen = list(&seen["objects"]).find(|o| o["package"]["name"] == *name).cloned().unwrap_or_default();
            (json!({ "name": name, "weekly": seen["downloads"]["weekly"], "updated": seen["package"]["date"], "from": "npm", "text": p["description"], "version": p["version"], "by": person(&p["author"]), "license": p["license"], "made": made,
                "url": if from.starts_with("https://") { from } else { format!("https://www.npmjs.com/package/{name}") } }), install(&spec))
        }
        What::Hub(repo) => {
            let r = page(&format!("https://api.github.com/repos/{repo}"))?;
            let mut out = json!({ "name": r["name"], "from": "GitHub", "text": r["description"], "by": person(&r["owner"]), "license": r["license"]["spdx_id"], "stars": r["stargazers_count"], "updated": r["pushed_at"], "url": r["html_url"] });
            if let Some(v) = LISTS.iter().filter_map(|f| raw(&repo, "HEAD", f).ok()).find(market) {
                (out, add(&repo, &v))
            } else {
                let p = raw(&repo, "HEAD", "package.json").unwrap_or_default();
                out["made"] = package(&p).ok_or("This repository holds no plugin and no marketplace that omp can read.")?;
                (out, install(&format!("github:{repo}")))
            }
        }
        What::Plugin(id) => {
            let (name, of) = id.rsplit_once('@').expect("it has one");
            let m = known.iter().find(|m| m["name"] == of).expect("it was found by this name");
            let catalog = plugins::read(Path::new(text(m, "catalogPath"))).unwrap_or_default();
            let p = list(&catalog["plugins"]).find(|p| p["name"] == name).ok_or("This marketplace does not have it any more. Refresh it.")?;
            let src = &p["source"];
            let root = folder(text(&catalog["metadata"], "pluginRoot"));
            let (at, base, commit) = match src.as_str() {
                Some(path) => (text(m, "sourceUri"), if path.starts_with("./") { folder(path) } else { root + &folder(path) }, "HEAD"),
                None => (src["repo"].as_str().unwrap_or(text(src, "url")), folder(text(src, "path")), src["sha"].as_str().or(src["ref"].as_str()).filter(|c| plain(c, "-_./")).unwrap_or("HEAD")),
            };
            let repo = match understand(at, &[]) { Ok(What::Hub(r)) => Some(r), _ => None };
            let only: Vec<String> = list(&p["skills"]).filter_map(Value::as_str).map(|s| (base.clone() + &folder(s)).trim_end_matches('/').into()).collect();
            let mut out = json!({ "name": name, "from": of, "text": p["description"], "version": p["version"], "by": person(&p["author"]), "license": p["license"],
                "url": repo.as_ref().map(|r| if base.is_empty() { format!("https://github.com/{r}") } else { format!("https://github.com/{r}/tree/{commit}/{}", base.trim_end_matches('/')) }) });
            match repo.map(|r| contents(&r, commit, &base, &only)) {
                Some(Ok(parts)) => out["parts"] = parts,
                Some(Err(e)) => out["missed"] = e.into(),
                None => {}
            }
            (out, install(&id))
        }
        What::Folder(dir) => {
            let at = Path::new(&dir);
            let name = at.file_name().map(|n| n.to_string_lossy());
            let mut out = json!({ "name": name, "from": "this computer", "text": dir, "parts": plugins::parts(at) });
            if let Some(v) = LISTS.iter().filter_map(|f| plugins::read(&at.join(f))).find(market) {
                (out, add(&dir, &v))
            } else {
                out["made"] = plugins::read(&at.join("package.json")).as_ref().and_then(package).ok_or("This folder holds no plugin and no marketplace that omp can read.")?;
                (out, install(&dir))
            }
        }
        What::Web(link) => {
            let list = Url::parse(&link).is_ok_and(|u| u.path().ends_with(".json"));
            let name = link.trim_end_matches('/').rsplit('/').next().unwrap_or_default().trim_end_matches(".git").to_string();
            (json!({ "name": name, "from": "The web", "text": link, "url": link, "missed": "omp desk cannot look into this address. Install it only if you know it." }), if list { add(&link, &Value::Null) } else { install(&link) })
        }
    };
    how.as_object().expect("made above").iter().for_each(|(k, v)| out[k] = v.clone());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not part of the usual run: it asks the real sites. `cargo test -- --ignored live --nocapture`
    #[test]
    #[ignore]
    fn live() {
        let t = Instant::now();
        let v = search("browser");
        println!("{} hits in {:?}, missed {}", list(&v["hits"]).count(), t.elapsed(), v["missed"]);
        list(&v["hits"]).step_by(15).for_each(|h| println!("{h}"));
        for w in std::env::var("OMP_DESK_TRY").unwrap_or("npm:pi-subagents|anthropics/skills|lodash|https://github.com/torvalds/linux|nicobailon/pi-subagents".into()).split('|') {
            println!("\n{w}: {}", about(w).map_or_else(|e| e, |v| v.to_string().chars().take(900).collect()));
        }
    }

    #[test]
    fn any_way_to_name_a_plugin_is_understood() {
        let mine = ["shop".to_string()];
        let npm = |n: &str, v: &str| What::Npm { name: n.into(), version: v.into() };
        let hub = |r: &str| What::Hub(r.into());
        for (typed, want) in [
            ("pi-subagents", npm("pi-subagents", "latest")),
            (" @a/b@1.2.3 ", npm("@a/b", "1.2.3")),
            ("npm:@a/b", npm("@a/b", "latest")),
            ("omp plugin install npm:@a/b", npm("@a/b", "latest")),
            ("$ pi install x --force", npm("x", "latest")),
            ("https://www.npmjs.com/package/@a/b/v/2.0.0", npm("@a/b", "2.0.0")),
            ("https://pi.dev/packages/@a/b?page=2", npm("@a/b", "latest")),
            ("o/r", hub("o/r")),
            ("github:o/r.git", hub("o/r")),
            ("git@github.com:o/r.git", hub("o/r")),
            ("github.com/o/r", hub("o/r")),
            ("https://github.com/o/r/tree/main/x?a=b", hub("o/r")),
            ("/plugin marketplace add o/r", hub("o/r")),
            ("/plugin install tidy@shop", What::Plugin("tidy@shop".into())),
            ("https://gitlab.com/o/r.git", What::Web("https://gitlab.com/o/r.git".into())),
        ] {
            assert_eq!(understand(typed, &mine), Ok(want), "{typed}");
        }
        for typed in ["", "two words", "--force", "omp plugin install --force", "../x", "a/../b", "x@-y", "https://github.com/", "https://github.com/o/..", "@a", "a b/c"] {
            assert!(understand(typed, &mine).is_err(), "{typed}");
        }
        let here = std::env::temp_dir();
        assert_eq!(understand(&format!("\"{}\"", here.display()), &mine), Ok(What::Folder(here.display().to_string())));
        let spaced = here.join(format!("omp desk {}", std::process::id()));
        std::fs::create_dir_all(&spaced).unwrap();
        let got = understand(&format!("omp plugin install \"{}\"", spaced.display()), &mine);
        std::fs::remove_dir(&spaced).unwrap();
        assert_eq!(got, Ok(What::Folder(spaced.display().to_string())));
    }

    #[test]
    fn a_plugin_shows_its_parts_before_it_is_installed() {
        let files = ["p/a/skills/one/SKILL.md", "p/a/skills/one/more/SKILL.md", "p/a/commands/go.md", "p/a/hooks/hooks.json", "p/b/agents/x.md", "skills/two/SKILL.md", "skills/three/SKILL.md"];
        assert_eq!(inside(&files, &folder("./p/a"), &[]), json!({ "skills": ["one"], "commands": ["go"], "agents": [], "servers": [], "hooks": true }));
        assert_eq!(inside(&files, &folder("./"), &["skills/two".into()])["skills"], json!(["two"]));
        assert_eq!(inside(&files, "p/b/", &[])["agents"], json!(["x"]));
    }
}
