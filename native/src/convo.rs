//! Turns omp's saved entries and live frames into the list of items the transcript draws. The twin of `src/convo.ts`.
use regex_lite::Regex;
use serde_json::{Map, Value, json};
use std::{collections::HashMap, sync::LazyLock};

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(String),
    Thinking(String),
    Image { data: String, mime: String },
    Tool { id: String, name: String, args: Value, raw: String },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
    Quiet,
}
impl Level {
    pub fn of(s: &str) -> Self {
        match s {
            "warning" => Self::Warning,
            "error" => Self::Error,
            "quiet" => Self::Quiet,
            _ => Self::Info,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub who: String,
    pub ok: bool,
    pub text: String,
    /// How long it took and in how many steps.
    pub note: String,
    /// omp passed on only its start.
    pub cut: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Advice {
    pub note: String,
    pub severity: String,
    pub advisor: String,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    User(Vec<Block>),
    Assistant { blocks: Vec<Block>, live: bool, model: String, provider: String, usage: Value, error: Option<String>, ms: f64 },
    Note { level: Level, title: String, text: String },
    Fold { title: String, text: String },
    Reports(Vec<Report>),
    Advice(Vec<Advice>),
    Shell { command: String, output: String, code: Option<i64> },
}
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub key: String,
    pub entry: Option<String>,
    pub at: f64,
    /// Counts up with every change, so a drawing of it can be kept until then.
    pub rev: u32,
    pub kind: Kind,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Waiting,
    Running,
    Done,
    Error,
}
#[derive(Debug, Clone, Default)]
pub struct ToolRun {
    pub state: Step,
    pub intent: Option<String>,
    pub result: Value,
    pub started: Option<f64>,
    pub ended: Option<f64>,
    pub rev: u32,
}
#[derive(Default)]
pub struct Convo {
    pub items: Vec<Item>,
    pub tools: HashMap<String, ToolRun>,
    count: u32,
}

pub fn now_ms() -> f64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0.0, |d| d.as_millis() as f64)
}
pub fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
/// A text or a number, as text.
fn word(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}
fn mime(b: &Value) -> String {
    b["mimeType"].as_str().or(b["mime_type"].as_str()).unwrap_or("image/png").into()
}

pub fn to_blocks(content: &Value) -> Vec<Block> {
    if let Some(t) = content.as_str() {
        return if t.is_empty() { vec![] } else { vec![Block::Text(t.into())] };
    }
    let one = |b: &Value| match b["type"].as_str()? {
        "text" => b["text"].as_str().filter(|t| !t.is_empty()).map(|t| Block::Text(t.into())),
        "thinking" => Some(Block::Thinking(s(&b["thinking"]))),
        "image" => Some(Block::Image { data: s(&b["data"]), mime: mime(b) }),
        "toolCall" => Some(Block::Tool { id: s(&b["id"]), name: s(&b["name"]), args: args(&b["arguments"]), raw: String::new() }),
        _ => None,
    };
    content.as_array().into_iter().flatten().filter_map(one).collect()
}
fn args(v: &Value) -> Value {
    if v.is_null() { json!({}) } else { v.clone() }
}
pub fn plain(content: &Value) -> String {
    let texts = to_blocks(content).into_iter().filter_map(|b| if let Block::Text(t) = b { Some(t) } else { None });
    texts.collect::<Vec<_>>().join("\n")
}

fn item(key: String, entry: Option<&str>, at: f64, kind: Kind) -> Item {
    Item { key, entry: entry.map(String::from), at, rev: 0, kind }
}
fn label(kind: &str) -> String {
    let t = kind.split([':', '_', '-']).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let mut c = t.chars();
    c.next().map_or_else(|| "Message".into(), |f| f.to_uppercase().chain(c).collect())
}

/// What a worker brings back in vibe mode; the rest of the message is for omp.
fn reports(text: &str) -> Vec<Report> {
    static TURN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)<vibe-turn session="([^"]+)"([^>]*)>(.*?)</vibe-turn>"#).unwrap());
    let one = |c: regex_lite::Captures| {
        let body = &c[3];
        let between = |from: &str, to: &str| body.split_once(from).and_then(|(_, r)| r.rsplit_once(to)).map(|r| r.0);
        let (how, said) = between("<response", "</response>").and_then(|r| r.split_once('>')).unwrap_or(("", body));
        let said = said.trim();
        let text = match between("<error>", "</error>").map(str::trim) {
            Some(e) if said == "(no output)" || said.is_empty() => e.into(),
            Some(e) => format!("{said}\n\n{e}"),
            None => said.into(),
        };
        let attr = |of: &str, name: &str| of.split_once(&format!("{name}=\"")).and_then(|(_, r)| r.split_once('"')).map(|r| r.0.to_string());
        let steps = attr(body, "tool-calls").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n > 0).map(|n| format!("{n} step{}", if n > 1 { "s" } else { "" }));
        let note = [attr(&c[2], "duration"), steps].into_iter().flatten().collect::<Vec<_>>().join(", ");
        Report { who: c[1].into(), ok: c[2].contains("status=\"completed\""), text, note, cut: how.contains("truncated=\"true\"") }
    };
    TURN.captures_iter(text).map(one).collect()
}

impl Convo {
    /// One transcript message as an item, or a tool result to file under its call.
    fn message(&mut self, m: &Value, fallback: &str, entry: Option<&str>) -> Option<Item> {
        let role = m["role"].as_str()?;
        let key = if m["timestamp"].is_null() { fallback.to_string() } else { format!("{role}:{}", word(&m["timestamp"])) };
        let at = m["timestamp"].as_f64().unwrap_or_default();
        let kind = match role {
            "user" => Kind::User(to_blocks(&m["content"])),
            "assistant" => Kind::Assistant {
                blocks: to_blocks(&m["content"]),
                live: false,
                model: s(&m["model"]),
                provider: s(&m["provider"]),
                usage: m["usage"].clone(),
                ms: m["duration"].as_f64().unwrap_or_default(),
                error: match m["stopReason"].as_str() {
                    Some("error") => Some(m["errorMessage"].as_str().unwrap_or("The request failed").into()),
                    // omp's own words for a turn that ended with its program, not by you.
                    Some("aborted") => Some(if m["errorMessage"].as_str().is_some_and(|e| e.starts_with("Previous OMP process exited")) { "omp was closed here" } else { "Stopped" }.into()),
                    _ => None,
                },
            },
            "toolResult" => {
                let t = self.tools.entry(s(&m["toolCallId"])).or_default();
                t.state = if m["isError"] == true { Step::Error } else { Step::Done };
                t.result = json!({ "content": m["content"], "details": m["details"] });
                t.rev += 1;
                return None;
            }
            "bashExecution" | "pythonExecution" => Kind::Shell { command: m["command"].as_str().or(m["code"].as_str()).unwrap_or_default().into(), output: s(&m["output"]), code: m["exitCode"].as_i64() },
            "compactionSummary" => Kind::Fold { title: "Context compacted".into(), text: s(&m["summary"]) },
            "branchSummary" => Kind::Fold { title: "Branch summary".into(), text: s(&m["summary"]) },
            "custom" | "hookMessage" => {
                if m["display"] == false {
                    return None;
                }
                let notes = m["details"]["notes"].as_array().filter(|l| !l.is_empty());
                let list = if m["customType"] == "async-result" { reports(&plain(&m["content"])) } else { vec![] };
                match notes {
                    Some(l) if m["customType"] == "advisor" => Kind::Advice(l.iter().map(|n| Advice { note: s(&n["note"]), severity: s(&n["severity"]), advisor: s(&n["advisor"]) }).collect()),
                    _ if !list.is_empty() => Kind::Reports(list),
                    _ => Kind::Fold { title: label(m["customType"].as_str().unwrap_or("Message")), text: plain(&m["content"]) },
                }
            }
            _ => return None,
        };
        Some(item(key, entry, at, kind))
    }

    pub fn from_entries(entries: &Value) -> Self {
        let mut c = Self::default();
        for e in entries.as_array().into_iter().flatten() {
            let id = e["id"].as_str().unwrap_or_default();
            let made = |kind| Some(item(id.into(), Some(id), 0.0, kind));
            let next = match e["type"].as_str().unwrap_or_default() {
                "message" => c.message(&e["message"], id, Some(id)),
                "custom_message" => {
                    let mut m = e.clone();
                    m["role"] = "custom".into();
                    m["timestamp"] = Value::Null;
                    c.message(&m, id, Some(id))
                }
                "compaction" => made(Kind::Fold { title: "Context compacted".into(), text: s(&e["summary"]) }),
                "branch_summary" => made(Kind::Fold { title: "Branch summary".into(), text: s(&e["summary"]) }),
                "reset_boundary" => made(Kind::Note { level: Level::Quiet, title: String::new(), text: "Context cleared".into() }),
                "model_change" if !c.items.is_empty() => made(Kind::Note { level: Level::Quiet, title: String::new(), text: format!("Model: {}", word(&e["model"])) }),
                _ => None,
            };
            c.items.extend(next);
        }
        c
    }

    pub fn push(&mut self, prefix: &str, kind: Kind) {
        self.count += 1;
        self.items.push(item(format!("{prefix}{}", self.count), None, now_ms(), kind));
    }
    pub fn note(&mut self, level: Level, text: impl Into<String>, title: &str) {
        self.push("n", Kind::Note { level, title: title.into(), text: text.into() });
    }

    /// Applies one live frame. Frames that do not touch the transcript are ignored.
    pub fn apply(&mut self, f: &Value) {
        let kind = f["type"].as_str().unwrap_or_default();
        match kind {
            "message_start" | "message_end" => {
                let start = kind == "message_start";
                let id = f["messageId"].as_str().unwrap_or_default();
                let Some(mut it) = self.message(&f["message"], id, None) else { return };
                // The live message is known by messageId until its final form arrives.
                let at = self.items.iter().rposition(|i| i.key == id || i.key == it.key);
                if at.is_some() && start {
                    return;
                }
                if start && let Kind::Assistant { live, .. } = &mut it.kind {
                    *live = true;
                    it.key = id.into();
                }
                match at {
                    Some(at) => {
                        let old = &mut self.items[at];
                        it.entry = old.entry.take();
                        it.rev = old.rev + 1;
                        *old = it;
                    }
                    None => self.items.push(it),
                }
            }
            "message_update" => self.update(f["messageId"].as_str().unwrap_or_default(), &f["assistantMessageEvent"]),
            "tool_execution_start" | "tool_execution_update" | "tool_execution_end" => {
                let t = self.tools.entry(s(&f["toolCallId"])).or_default();
                t.rev += 1;
                match kind {
                    "tool_execution_start" => {
                        t.state = Step::Running;
                        t.started = Some(now_ms());
                        if let Some(i) = f["intent"].as_str() {
                            t.intent = Some(i.into());
                        }
                    }
                    "tool_execution_update" => {
                        // Background work reports on after its call ended.
                        if t.ended.is_none() {
                            t.state = Step::Running;
                        }
                        if !f["partialResult"].is_null() {
                            t.result = f["partialResult"].clone();
                        }
                    }
                    _ => {
                        t.state = if f["isError"] == true { Step::Error } else { Step::Done };
                        t.ended = Some(now_ms());
                        if !f["result"].is_null() {
                            t.result = f["result"].clone();
                        }
                    }
                }
            }
            "command_output" => self.note(Level::Info, as_printed(&s(&f["text"])), ""),
            "notice" => self.note(Level::of(&s(&f["level"])), s(&f["message"]), &s(&f["source"])),
            "auto_retry_start" => {
                let wait = (f["delayMs"].as_f64().unwrap_or_default() / 1000.0).round();
                self.note(Level::Warning, s(&f["errorMessage"]), &format!("Retry {} of {} in {wait}s", word(&f["attempt"]), word(&f["maxAttempts"])));
            }
            "auto_retry_end" if f["success"] != true => self.note(Level::Error, f["finalError"].as_str().unwrap_or("Every retry failed"), "Gave up"),
            "retry_fallback_applied" => self.note(Level::Warning, format!("{} → {}", word(&f["from"]), word(&f["to"])), "Switched to a fallback model"),
            "ttsr_triggered" => {
                let names: Vec<String> = f["rules"].as_array().into_iter().flatten().map(|r| s(&r["name"])).collect();
                self.note(Level::Quiet, format!("Rule applied: {}", names.join(", ")), "");
            }
            "manual_compaction_end" | "auto_compaction_end" => {
                if let Some(e) = f["errorMessage"].as_str() {
                    self.note(if f["skipped"] == true { Level::Info } else { Level::Error }, e, "Compaction");
                } else if !f["result"].is_null() {
                    self.push("c", Kind::Fold { title: "Context compacted".into(), text: s(&f["result"]["summary"]) });
                }
            }
            "extension_error" => self.note(Level::Error, s(&f["error"]), &s(&f["extensionPath"])),
            "irc_message" => {
                let mut m = f["message"].clone();
                m["role"] = "custom".into();
                self.count += 1;
                let key = format!("i{}", self.count);
                if let Some(it) = self.message(&m, &key, None) {
                    self.items.push(it);
                }
            }
            "agent_end" => self.settle(),
            _ => {}
        }
    }

    fn settle(&mut self) {
        for i in &mut self.items {
            if let Kind::Assistant { live, .. } = &mut i.kind
                && std::mem::replace(live, false)
            {
                i.rev += 1;
            }
        }
    }
    /// omp is gone: nothing here thinks or runs any more, though no word of an end came.
    pub fn cut_off(&mut self) {
        self.settle();
        self.tools.retain(|_, r| !matches!(r.state, Step::Running | Step::Waiting));
        self.items.iter_mut().for_each(|i| i.rev += 1);
    }
    /// Takes in what is saved. A message still under way stays, unless its end came while nobody listened.
    pub fn renew(&mut self, saved: Convo) {
        let live = std::mem::take(&mut self.items).into_iter().filter(|i| matches!(i.kind, Kind::Assistant { live: true, .. }) && !saved.items.iter().any(|s| s.at == i.at && matches!(s.kind, Kind::Assistant { .. }))).collect::<Vec<_>>();
        self.items = saved.items.into_iter().chain(live).collect();
        self.tools.extend(saved.tools);
    }

    fn update(&mut self, id: &str, e: &Value) {
        let at = self.items.iter().rposition(|i| i.key == id).unwrap_or_else(|| {
            // Joined mid-message: start from what is still to come; the final message fills the rest in.
            let kind = Kind::Assistant { blocks: vec![], live: true, model: String::new(), provider: String::new(), usage: Value::Null, error: None, ms: 0.0 };
            self.items.push(item(id.into(), None, now_ms(), kind));
            self.items.len() - 1
        });
        let it = &mut self.items[at];
        let Kind::Assistant { blocks, .. } = &mut it.kind else { return };
        it.rev += 1;
        let i = e["contentIndex"].as_u64().unwrap_or(0) as usize;
        // omp numbers blocks from 0 without gaps; a frame that claims far more is damaged.
        if i > 10_000 {
            return;
        }
        let delta = e["delta"].as_str().unwrap_or_default();
        match e["type"].as_str().unwrap_or_default() {
            "start" => {
                if !e["message"].is_null() {
                    *blocks = to_blocks(&e["message"]["content"]);
                }
            }
            "text_start" => fill(blocks, i, Block::Text(String::new())),
            "thinking_start" => fill(blocks, i, Block::Thinking(String::new())),
            "toolcall_start" => fill(blocks, i, Block::Tool { id: e["block"]["id"].as_str().map_or_else(|| format!("{id}:{i}"), String::from), name: s(&e["block"]["name"]), args: json!({}), raw: String::new() }),
            "text_delta" => match blocks.get_mut(i) {
                Some(Block::Text(t)) => t.push_str(delta),
                _ => fill(blocks, i, Block::Text(delta.into())),
            },
            "thinking_delta" => match blocks.get_mut(i) {
                Some(Block::Thinking(t)) => t.push_str(delta),
                _ => fill(blocks, i, Block::Thinking(delta.into())),
            },
            "toolcall_delta" => {
                if let Some(Block::Tool { raw, .. }) = blocks.get_mut(i) {
                    raw.push_str(delta);
                }
            }
            "text_end" => fill(blocks, i, Block::Text(s(&e["content"]))),
            "thinking_end" => fill(blocks, i, Block::Thinking(s(&e["content"]))),
            "toolcall_end" => fill(blocks, i, Block::Tool { id: s(&e["toolCall"]["id"]), name: s(&e["toolCall"]["name"]), args: args(&e["toolCall"]["arguments"]), raw: String::new() }),
            "image_end" => fill(blocks, i, Block::Image { data: s(&e["content"]["data"]), mime: mime(&e["content"]) }),
            _ => {}
        }
    }
}

/// What a command prints is mostly plain text: its lines, indents and backslashes stay. Some print Markdown.
pub fn as_printed(text: &str) -> String {
    let marked = |l: &str| l.starts_with("```") || l.starts_with("* ") || l.starts_with("- ") || matches!(l.len() - l.trim_start_matches('#').len(), n @ 1..=6 if l[n..].starts_with(' '));
    if text.lines().any(marked) {
        return text.into();
    }
    let kept = |l: &str| {
        let words = l.trim_start_matches(' ');
        "\u{a0}".repeat(l.len() - words.len()) + &words.replace('\\', "\\\\")
    };
    text.lines().map(kept).collect::<Vec<_>>().join("  \n")
}
fn fill(blocks: &mut Vec<Block>, i: usize, b: Block) {
    while blocks.len() <= i {
        blocks.push(Block::Text(String::new()));
    }
    blocks[i] = b;
}

/// omp reports a session's workers by id; the order they came in stays.
pub type Named = Map<String, Value>;

#[cfg(test)]
mod tests {
    use super::*;
    fn fed(frames: &[Value]) -> Convo {
        let mut c = Convo::default();
        frames.iter().for_each(|f| c.apply(f));
        c
    }

    #[test]
    fn a_reply_is_put_together_from_its_pieces() {
        let up = |e: Value| json!({ "type": "message_update", "messageId": "m", "assistantMessageEvent": e });
        let c = fed(&[
            json!({ "type": "message_start", "messageId": "m", "message": { "role": "assistant", "content": [], "timestamp": 5 } }),
            up(json!({ "type": "text_delta", "contentIndex": 0, "delta": "Hel" })),
            up(json!({ "type": "text_delta", "contentIndex": 0, "delta": "lo" })),
            up(json!({ "type": "toolcall_end", "contentIndex": 1, "toolCall": { "id": "t", "name": "bash", "arguments": { "command": "ls" } } })),
            json!({ "type": "tool_execution_end", "toolCallId": "t", "isError": true, "result": { "content": "no" } }),
            // A worker that outlives its call goes on reporting; the call stays ended.
            json!({ "type": "tool_execution_update", "toolCallId": "t", "partialResult": { "content": "more" } }),
        ]);
        let Kind::Assistant { blocks, live: true, .. } = &c.items[0].kind else { panic!() };
        assert_eq!(blocks[0], Block::Text("Hello".into()));
        assert!(matches!(&blocks[1], Block::Tool { name, .. } if name == "bash"));
        assert_eq!((c.tools["t"].state, &c.tools["t"].result["content"]), (Step::Error, &json!("more")));
    }

    #[test]
    fn the_final_message_takes_the_place_of_the_live_one() {
        let c = fed(&[
            json!({ "type": "message_start", "messageId": "m", "message": { "role": "assistant", "content": [], "timestamp": 5 } }),
            json!({ "type": "message_end", "messageId": "m", "message": { "role": "assistant", "content": "Done", "timestamp": 5, "stopReason": "aborted" } }),
            json!({ "type": "message_start", "messageId": "m", "message": { "role": "assistant", "content": "Done", "timestamp": 5 } }),
        ]);
        assert_eq!(c.items.len(), 1);
        assert!(matches!(&c.items[0].kind, Kind::Assistant { live: false, error: Some(e), .. } if e == "Stopped"));
    }

    #[test]
    fn a_thought_ends_with_omp() {
        let think = |at: u64| [
            json!({ "type": "message_start", "messageId": "m", "message": { "role": "assistant", "content": [], "timestamp": at } }),
            json!({ "type": "message_update", "messageId": "m", "assistantMessageEvent": { "type": "thinking_delta", "contentIndex": 0, "delta": "hm" } }),
            json!({ "type": "tool_execution_start", "toolCallId": "t" }),
        ];
        let mut c = fed(&think(5));
        c.cut_off();
        assert!(matches!(&c.items[0].kind, Kind::Assistant { live: false, .. }) && c.tools.is_empty());
        // The line was down while the message ended: it is saved now, and not there twice.
        let saved = || Convo::from_entries(&json!([{ "type": "message", "id": "e", "message": { "role": "assistant", "content": "Done", "timestamp": 5 } }]));
        let (mut ended, mut other) = (fed(&think(5)), fed(&think(6)));
        ended.renew(saved());
        other.renew(saved());
        assert_eq!((ended.items.len(), other.items.len()), (1, 2));
    }

    #[test]
    fn plain_command_output_keeps_its_lines() {
        assert_eq!(as_printed("a | C:\\u\\.local\n  b"), "a | C:\\\\u\\\\.local  \n\u{a0}\u{a0}b");
        assert_eq!(as_printed("## New\n\n- one\\two"), "## New\n\n- one\\two");
    }

    #[test]
    fn a_report_is_read_without_what_is_only_for_omp() {
        let of = |more: &str, body: &str| reports(&format!("<vibe-turn session=\"a\" {more}><activity tool-calls=\"17\" requests=\"2\">\n- read(x)\n</activity>\n{body}\n</vibe-turn>")).remove(0);
        let one = of("status=\"completed\" duration=\"2m10s\"", "<response truncated=\"true\" full-output=\"agent://a\">\nDone.\n</response>");
        assert_eq!(one, Report { who: "a".into(), ok: true, text: "Done.".into(), note: "2m10s, 17 steps".into(), cut: true });
        let one = of("status=\"failed\"", "<response>\n(no output)\n</response>\n<error>Refused</error>");
        assert_eq!(one, Report { who: "a".into(), ok: false, text: "Refused".into(), note: "17 steps".into(), cut: false });
    }
    #[test]
    fn saved_entries_become_items() {
        let c = Convo::from_entries(&json!([
            { "type": "model_change", "id": "0", "model": "x" },
            { "type": "message", "id": "1", "message": { "role": "user", "content": "hi" } },
            { "type": "model_change", "id": "2", "model": "y" },
            { "type": "custom_message", "id": "3", "customType": "advisor", "details": { "notes": [{ "note": "n", "severity": "nit" }] } },
            { "type": "custom_message", "id": "4", "customType": "async-result", "content": "<vibe-turn session=\"a\" status=\"completed\"><response>\nok\n</response></vibe-turn>" },
            { "type": "custom_message", "id": "5", "customType": "hidden", "display": false },
        ]));
        assert_eq!(c.items.iter().map(|i| i.key.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4"]);
        assert!(matches!(&c.items[3].kind, Kind::Reports(l) if l[0].ok && l[0].text == "ok"));
    }
}
