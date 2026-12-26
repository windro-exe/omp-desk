//! What the paperclip opens: files, folders and images on the computer, and links. The twin of `src/Attach.tsx`.
use crate::{
    art,
    composer::{rank, write_in},
    convo::Level,
    desk::{Desk, Extra, Hand, Image, name_of, same},
    pen::*,
};
use eframe::egui::*;
use serde_json::json;
use std::path::MAIN_SEPARATOR_STR as SEP;

pub struct Attach {
    kind: &'static str,
    /// The folder that is open; nothing stands for the project, `RECENT` for the files changed last.
    at: Option<String>,
    find: String,
    link: String,
}
impl Default for Attach {
    fn default() -> Self {
        Self { kind: "file", at: None, find: String::new(), link: String::new() }
    }
}
const RECENT: &str = "\0recent";
/// Something to put with the message, or to take out again if it is there.
pub enum Take {
    Extra(Extra),
    Image(Image),
}
pub fn toggle(images: &mut Vec<Image>, extras: &mut Vec<Extra>, t: Take) {
    match t {
        Take::Image(i) => images.push(i),
        Take::Extra(x) => if extras.contains(&x) { extras.retain(|y| *y != x) } else { extras.push(x) },
    }
}
/// Inside the project the short path is enough.
pub fn inside(cwd: &str, path: &str) -> String {
    let root = format!("{}{SEP}", cwd.trim_end_matches(['/', '\\']));
    match path.get(..root.len()) {
        Some(head) if same(head) == same(&root) && path.len() > root.len() => path[root.len()..].replace('\\', "/"),
        _ => path.into(),
    }
}
/// A web address as it was meant, or nothing.
pub fn as_link(text: &str) -> Option<String> {
    let t = text.trim();
    let low = t.to_ascii_lowercase();
    let url = url::Url::parse(&if low.starts_with("http://") || low.starts_with("https://") { t.to_string() } else { format!("https://{t}") }).ok()?;
    let host = url.host_str()?;
    (!t.contains(char::is_whitespace) && (host.contains('.') || host == "localhost")).then(|| url.to_string())
}
fn picture(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    })
}
fn extra(kind: &'static str, value: &str) -> Extra {
    let name = if kind == "link" { value.split_once("://").map_or(value, |x| x.1).trim_start_matches("www.").trim_end_matches('/') } else { name_of(value) };
    Extra { kind, name: name.into(), text: value.into() }
}
/// Files and folders let go over the window: pictures go in as pictures, the rest by their place on disk.
pub fn dropped(h: &Hand, cwd: String, paths: Vec<String>, put: impl Fn(&mut Desk, Take) + Send + 'static) {
    let me = h.clone();
    h.run(async move {
        for path in paths.into_iter().take(50) {
            let t = if std::path::Path::new(&path).is_dir() { Take::Extra(extra("folder", &inside(&cwd, &path))) } else { read(&me, &cwd, path).await? };
            me.with(|d| put(d, t));
        }
        Ok(())
    });
}
/// A picture from the clipboard.
pub fn pasted(h: &Hand, pic: std::sync::Arc<ColorImage>, put: impl FnOnce(&mut Desk, Image) + Send + 'static) {
    let me = h.clone();
    h.run(async move {
        let data = tokio::task::spawn_blocking(move || {
            let mut png = vec![];
            let raw: Vec<u8> = pic.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut png), &raw, pic.width() as u32, pic.height() as u32, image::ExtendedColorType::Rgba8).map(|()| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, png))
        });
        let data = data.await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        me.with(|d| put(d, Image { data, mime: "image/png".into() }));
        Ok(())
    });
}
async fn read(h: &Hand, cwd: &str, path: String) -> Result<Take, String> {
    if let Some(mime) = picture(&path) {
        let f = h.ask("file", json!({ "path": path })).await?;
        if let Some(data) = f["base64"].as_str() {
            return Ok(Take::Image(Image { data: data.into(), mime: mime.into() }));
        }
    }
    Ok(Take::Extra(extra("file", &inside(cwd, &path))))
}

#[derive(Clone)]
struct Entry {
    value: String,
    full: String,
    name: String,
    dir: bool,
    hint: String,
}
#[allow(clippy::too_many_arguments)]
pub fn page(ui: &mut Ui, kit: &mut Kit, d: &Desk, s: &mut Attach, cwd: &str, extras: &[Extra], w: f32, put: impl Fn(&mut Desk, Take) + Clone + Send + 'static) {
    let look = kit.look;
    let (_, r) = ui.allocate_space(vec2(w, 40.0));
    let mut x = r.min.x - 4.0;
    for (id, icon, name) in [("file", "file", "File"), ("folder", "folder", "Folder"), ("image", "image", "Image"), ("link", "link", "Link")] {
        let b = Rect::from_min_size(pos2(x, r.min.y), vec2(wide(ui.painter(), name, mid(14.0)) + 48.0, 34.0));
        let hit = press(ui, b, ("kind", id), name);
        let on = s.kind == id;
        if on || hit.hovered() {
            ui.painter().rect_filled(b, 12.0, if on { look.glow } else { look.wash });
        }
        art::icon(ui.painter(), icon, pos2(b.min.x + 20.0, b.center().y), 15.0, if on { look.fg } else { look.ink2 });
        ui.painter().text(pos2(b.min.x + 34.0, b.center().y), Align2::LEFT_CENTER, name, mid(14.0), if on { look.fg } else { look.ink2 });
        if hit.clicked() {
            s.kind = id;
            s.find.clear();
            if id != "file" && s.at.as_deref() == Some(RECENT) {
                s.at = None;
            }
        }
        x = b.max.x + 4.0;
    }
    if s.kind == "link" {
        let (id, r) = (Id::unique("link field"), ui.allocate_space(vec2(w, 44.0)).1);
        art::icon(ui.painter(), "link", pos2(r.min.x + 12.0, r.center().y), 15.0, look.ink3);
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.min.x + 30.0, r.min.y + 12.0), r.max)));
        let out = write_in(&mut c, kit, id, &mut s.link, "Paste a web address", 14.0, w - 110.0, false);
        if ui.memory(|m| m.focused().is_none()) {
            out.response.request_focus();
        }
        let good = as_link(&s.link);
        let add = good.is_some() && (link(ui, kit, pos2(r.max.x - 40.0, r.center().y), "Add", look.accent_text).clicked() || ui.input(|i| i.key_pressed(Key::Enter)));
        if let Some(url) = good.filter(|_| add) {
            s.link.clear();
            let x = extra("link", &url);
            if !extras.contains(&x) {
                kit.later(move |_, d, _| put(d, Take::Extra(x)));
            }
        }
        let (_, r) = ui.allocate_space(vec2(w, 28.0));
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "omp opens the page and reads it: docs, an issue, a pull request, a gist.", sans(12.6), look.ink3);
        return;
    }

    // where to look
    let list = |v: Option<crate::pen::Said>| v.and_then(Result::ok).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let mut places: Vec<(String, Option<String>)> = vec![("Project".into(), None)];
    if s.kind == "file" {
        places.push(("Recent".into(), Some(RECENT.into())));
    }
    places.extend(list(kit.get("places", json!({}), 60)).iter().map(|p| (p["name"].as_str().unwrap_or_default().into(), p["path"].as_str().map(String::from))));
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    let mut x = r.min.x;
    for (name, path) in &places {
        let tw = wide(ui.painter(), name, mid(14.0));
        if x + tw > r.max.x {
            break;
        }
        let hit = press(ui, Rect::from_min_size(pos2(x - 8.0, r.min.y + 2.0), vec2(tw + 16.0, 32.0)), ("place", name), name);
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, name, mid(14.0), if s.at == *path { look.accent_text } else if hit.hovered() { look.fg } else { look.ink2 });
        if hit.clicked() {
            s.at = path.clone();
            s.find.clear();
        }
        x += tw + 20.0;
    }
    let recent = s.at.as_deref() == Some(RECENT);
    let below = s.at.clone().filter(|a| a != RECENT && !a.is_empty()).unwrap_or_else(|| cwd.into());
    let (_, r) = ui.allocate_space(vec2(w, 40.0));
    art::icon(ui.painter(), "search", pos2(r.min.x + 12.0, r.center().y), 15.0, look.ink3);
    let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.min.x + 30.0, r.min.y + 10.0), r.max)));
    let what = if s.kind == "image" { "an image" } else if s.kind == "folder" { "a folder" } else { "a file" };
    let hint = format!("Find {what} in {}", if recent { "Recent" } else { name_of(&below) });
    let out = write_in(&mut c, kit, Id::unique("find file"), &mut s.find, &hint, 14.0, w - 40.0, false);
    if ui.memory(|m| m.focused().is_none()) {
        out.response.request_focus();
    }

    let find = s.find.trim().to_string();
    let line = |full: String, dir: bool| {
        let value = inside(cwd, &full);
        Entry { name: name_of(&value).into(), hint: value.rsplit_once(['/', '\\']).map_or(String::new(), |x| x.0.replace('\\', "/")), value, full, dir }
    };
    let (mut wait, mut error) = (false, String::new());
    let mut up = None;
    let rows: Vec<Entry> = if recent {
        let l = kit.get("recent", json!({ "cwd": cwd }), 10);
        wait = l.is_none();
        rank(&list(l).iter().filter_map(|f| f.as_str().map(|f| line(f.into(), false))).collect::<Vec<_>>(), &find, |e| e.value.clone())
    } else if !find.is_empty() {
        let l = kit.get("files", json!({ "cwd": below }), 30);
        wait = l.is_none();
        let mut all: Vec<String> = list(l).iter().filter_map(|f| f.as_str().map(String::from)).collect();
        if s.kind == "folder" {
            let mut dirs = std::collections::BTreeSet::new();
            for f in &all {
                f.match_indices('/').for_each(|(i, _)| { dirs.insert(f[..i].to_string()); });
            }
            all = dirs.into_iter().collect();
        } else if s.kind == "image" {
            all.retain(|f| picture(f).is_some());
        }
        rank(&all, &find, String::clone).into_iter().take(60).map(|f| line(format!("{}{SEP}{}", below.trim_end_matches(['/', '\\']), f.replace('/', SEP)), s.kind == "folder")).collect()
    } else {
        let path = s.at.clone().unwrap_or_else(|| cwd.into());
        match kit.get("ls", json!({ "path": path }), 5) {
            None => { wait = true; vec![] }
            Some(Err(e)) => { error = e; vec![] }
            Some(Ok(v)) => {
                up = Some(v["parent"].as_str().unwrap_or_default().to_string());
                let dir = v["path"].as_str().unwrap_or(&path).trim_end_matches(['/', '\\']).to_string();
                v["entries"].as_array().into_iter().flatten().filter_map(|e| {
                    let (name, is) = (e["name"].as_str()?, e["dir"] == true);
                    if !is && (s.kind == "folder" || s.kind == "image" && picture(name).is_none()) {
                        return None;
                    }
                    Some(Entry { hint: String::new(), name: name.into(), ..line(if dir.is_empty() { name.into() } else { format!("{dir}{SEP}{name}") }, is) })
                }).collect()
            }
        }
    };
    if find.is_empty() && !recent {
        let (_, r) = ui.allocate_space(vec2(w, 38.0));
        let path = s.at.clone().unwrap_or_else(|| cwd.into());
        if button(ui, kit, pos2(r.min.x + 13.0, r.center().y), 30.0, "arrow-up", "Up one folder").clicked() && let Some(up) = &up {
            s.at = Some(up.clone());
        }
        cut(ui.painter(), pos2(r.min.x + 36.0, r.center().y), &if path.is_empty() { "Computer".into() } else { d.short(&path) }, mono(12.6), look.ink2, w - if s.kind == "folder" { 200.0 } else { 50.0 });
        if s.kind == "folder" && !path.is_empty() {
            let x = extra("folder", &inside(cwd, &path));
            let label = if extras.contains(&x) { "Attached" } else { "Attach this folder" };
            if link(ui, kit, pos2(r.max.x - wide(ui.painter(), label, sans(14.0)) - 4.0, r.center().y), label, look.accent_text).clicked() {
                let put = put.clone();
                kit.later(move |_, d, _| put(d, Take::Extra(x)));
            }
        }
    }
    if rows.is_empty() {
        let (_, r) = ui.allocate_space(vec2(w, 38.0));
        let text = if !error.is_empty() { &error } else if wait { "Loading…" } else if !find.is_empty() { "Nothing here has that name." } else { "Nothing in here." };
        cut(ui.painter(), pos2(r.min.x + 12.0, r.center().y), text, sans(14.0), look.ink3, w - 24.0);
    }
    let first = !find.is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let mut done = first.then(|| rows.first().cloned()).flatten();
    let tall = (rows.len() as f32 * 34.0).min((ui.ctx().content_rect().height() * 0.26).clamp(102.0, 218.0));
    let place = s.at.clone();
    ScrollArea::vertical().id_salt(("entries", s.kind, &place, &find)).max_height(tall).auto_shrink(false).show_rows(ui, 34.0, rows.len(), |ui, range| {
        for e in &rows[range] {
            let (_, r) = ui.allocate_space(vec2(w, 34.0));
            let on = extras.iter().any(|x| x.text == e.value);
            let opens = e.dir && find.is_empty();
            let row = if opens && s.kind == "folder" { r.with_max_x(r.max.x - 70.0) } else { r };
            let hit = press(ui, row, &e.full, &e.name);
            if hit.hovered() {
                ui.painter().rect_filled(r, 10.0, look.wash);
            }
            let y = r.center().y;
            art::icon(ui.painter(), if e.dir { "folder" } else if picture(&e.name).is_some() { "image" } else { "file" }, pos2(r.min.x + 19.0, y), 15.0, if on { look.accent } else { look.ink2 });
            let end = cut(ui.painter(), pos2(r.min.x + 38.0, y), &e.name, sans(14.0), if on { look.accent_text } else { look.fg }, w * 0.6).max.x;
            cut(ui.painter(), pos2(end + 10.0, y), &e.hint, sans(12.25), look.ink3, row.max.x - end - 44.0);
            if row != r {
                let label = if on { "Remove" } else { "Attach" };
                if link(ui, kit, pos2(r.max.x - 62.0, y), label, look.accent_text).clicked() {
                    done = Some(Entry { name: String::new(), ..e.clone() });
                }
            } else if on || opens {
                art::icon(ui.painter(), if on { "check" } else { "chevron-right" }, pos2(r.max.x - 18.0, y), 13.0, look.ink3);
            }
            if hit.clicked() {
                if opens { (s.at, s.find) = (Some(e.full.clone()), String::new()) } else { done = Some(e.clone()) }
            }
        }
    });
    if let Some(e) = done {
        if s.kind == "image" {
            let (h, cwd) = (kit.hand.clone(), cwd.to_string());
            kit.hand.run(async move {
                match read(&h, &cwd, e.full).await? {
                    t @ Take::Image(_) => h.with(|d| put(d, t)),
                    Take::Extra(_) => h.with(|d| d.toast("This picture could not be read", Level::Warning)),
                }
                Ok(())
            });
        } else {
            let x = extra(if e.dir { "folder" } else { "file" }, &e.value);
            kit.later(move |_, d, _| put(d, Take::Extra(x)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_and_short_paths() {
        assert_eq!(as_link("example.com/a").as_deref(), Some("https://example.com/a"));
        assert!(as_link("two words.com").is_none() && as_link("word").is_none() && as_link("").is_none());
        let cwd = format!("{SEP}a{SEP}b");
        assert_eq!(inside(&cwd, &format!("{cwd}{SEP}c{SEP}d.rs")), "c/d.rs");
        assert_eq!(inside(&cwd, &format!("{SEP}a{SEP}bc")), format!("{SEP}a{SEP}bc"));
        assert_eq!(extra("link", "https://www.x.org/").name, "x.org");
    }
}
