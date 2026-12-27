//! What is kept on this computer about looks and habits. The twin of `src/prefs.ts`.
use crate::sessions;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    /// Empty is the app's own grey; `omp` follows omp's theme setting.
    pub theme: String,
    pub accent: String,
    pub sans: String,
    pub mono: String,
    pub size: f32,
    pub density: String,
    pub width: String,
    pub motion: String,
    pub thinking: String,
    pub tools: String,
    pub enter_sends: bool,
    pub predict: bool,
    pub usage: String,
    pub map3d: bool,
    pub sidebar: bool,
    pub sidebar_width: f32,
    pub drawer: String,
    pub drawer_width: f32,
    pub pins: Vec<String>,
    pub closed_groups: Vec<String>,
    /// Sessions put out of the list by hand, by id.
    pub put_away: Vec<String>,
    pub keys: BTreeMap<String, String>,
    pub segments: Vec<String>,
    pub drafts: BTreeMap<String, String>,
    pub history: Vec<String>,
    /// What was chosen from the command menu, the last one first.
    pub recent: Vec<String>,
    /// The first steps are done.
    pub ready: bool,
    /// A program that is meant to run from where it lies, without being installed.
    pub here: String,
}
impl Default for Prefs {
    fn default() -> Self {
        let s = String::from;
        Self {
            theme: s(""), accent: s(""), sans: s(""), mono: s(""), size: 14.0, density: s("comfortable"), width: s("medium"), motion: s("full"), thinking: s("live"), tools: s("preview"),
            enter_sends: true, predict: true, usage: s("first"), map3d: false, sidebar: true, sidebar_width: 292.0, drawer: s(""), drawer_width: 420.0, pins: vec![], closed_groups: vec![], put_away: vec![],
            keys: BTreeMap::new(), segments: ["model", "thinking", "context"].map(s).to_vec(), drafts: BTreeMap::new(), history: vec![], recent: vec![], ready: false, here: s(""),
        }
    }
}
impl Prefs {
    fn file() -> PathBuf {
        sessions::agent_dir().join("desk-prefs.json")
    }
    /// Unreadable preferences fall back to the defaults, the damaged file kept beside them.
    pub fn load() -> Self {
        let Ok(text) = std::fs::read(Self::file()) else { return Self::default() };
        serde_json::from_slice(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(Self::file(), Self::file().with_extension("damaged"));
            Self::default()
        })
    }
    /// Written beside it first, so a full disk cannot leave half a file.
    pub fn save(&self) -> std::io::Result<()> {
        let next = Self::file().with_extension("new");
        std::fs::create_dir_all(sessions::agent_dir())?;
        std::fs::write(&next, serde_json::to_vec(self)?)?;
        std::fs::rename(next, Self::file())
    }
    /// Back to the looks it came with; what was typed and pinned stays.
    pub fn reset(&mut self) {
        *self = Self { pins: std::mem::take(&mut self.pins), put_away: std::mem::take(&mut self.put_away), drafts: std::mem::take(&mut self.drafts), history: std::mem::take(&mut self.history), recent: std::mem::take(&mut self.recent), ready: self.ready, here: std::mem::take(&mut self.here), ..Self::default() };
    }
    pub fn moving(&self) -> bool {
        // shortcut: `auto` counts as moving until the system's own setting is read, which the settings page will need.
        self.motion != "none"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_fields_take_their_defaults() {
        let p: Prefs = serde_json::from_str(r##"{"accent":"#8b6feb","enterSends":false,"look":2}"##).unwrap();
        assert!(p.accent == "#8b6feb" && !p.enter_sends && p.size == 14.0 && p.segments.len() == 3);
    }
}
