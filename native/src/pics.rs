//! Pictures inside a message that is being written. The text holds omp's own mark for each, `[Image #1]`,
//! and a chip with the picture stands over it.
use crate::{art, desk::Image, pen::*};
use eframe::egui::*;
use std::ops::Range;

const TALL: f32 = 26.0;

/// The marks in a text, as bytes, and which picture each stands for, counted from 0.
pub fn marks(text: &str) -> Vec<(Range<usize>, usize)> {
    text.match_indices("[Image #").filter_map(|(at, head)| {
        let from = at + head.len();
        let end = from + text[from..].find(']')?;
        let n: usize = text[from..end].parse().ok().filter(|n| *n > 0)?;
        Some((at..end + 1, n - 1))
    }).collect()
}
fn each(text: &str, mut put: impl FnMut(usize, &str) -> String) -> String {
    let (mut out, mut from) = (String::new(), 0);
    for (r, n) in marks(text) {
        out += &text[from..r.start];
        let new = put(n, &text[r.clone()]);
        // With a mark goes the space that kept it apart.
        from = r.end + usize::from(new.is_empty() && text[r.end..].starts_with(' '));
        out += &new;
    }
    out + &text[from..]
}
/// Without the marks that no picture belongs to, when there are `n` of them.
pub fn strip(text: &str, n: usize) -> String {
    each(text, |i, was| if i < n { was.into() } else { String::new() })
}
/// The same text when `by` pictures stand before its own.
pub fn shift(text: &str, by: usize) -> String {
    each(text, |i, _| format!("[Image #{}]", i + by + 1))
}
/// What is sent: the pictures that are still in the text, numbered as they come.
pub fn settle(text: &str, all: &[Image]) -> (String, Vec<Image>) {
    let mut kept: Vec<usize> = vec![];
    let text = each(text, |i, was| {
        if i >= all.len() {
            return was.into();
        }
        let at = kept.iter().position(|k| *k == i).unwrap_or_else(|| { kept.push(i); kept.len() - 1 });
        format!("[Image #{}]", at + 1)
    });
    (text, kept.into_iter().map(|i| all[i].clone()).collect())
}
fn byte(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |c| c.0)
}
fn caret(ctx: &Context, id: Id) -> Option<text::CCursorRange> {
    text_edit::TextEditState::load(ctx, id)?.cursor.char_range()
}
pub fn set_caret(ctx: &Context, id: Id, to: text::CCursorRange) {
    let mut st = text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(to));
    st.store(ctx, id);
    ctx.request_repaint();
}
fn at(n: usize) -> text::CCursor {
    text::CCursor::new(n)
}
/// Pictures that came since the last look get their mark where the caret is.
pub fn place(ctx: &Context, id: Id, kept: &mut Kept, view: &str, text: &mut String, n: usize) {
    let seen = kept.placed.insert(view.into(), n).unwrap_or(0);
    let there: Vec<usize> = marks(text).into_iter().map(|m| m.1).collect();
    for i in (seen..n).filter(|i| !there.contains(i)) {
        let now = caret(ctx, id).map_or(usize::MAX, |c| usize::from(c.primary.index)).min(text.chars().count());
        let b = byte(text, now);
        let gap = if text[..b].chars().next_back().is_some_and(|c| !c.is_whitespace()) { " " } else { "" };
        let new = format!("{gap}[Image #{}]{}", i + 1, if text[b..].starts_with(char::is_whitespace) { "" } else { " " });
        text.insert_str(b, &new);
        set_caret(ctx, id, text::CCursorRange::one(at(now + new.chars().count())));
    }
}
/// A mark is one thing for the keys: Backspace and Delete take all of it. Called before the field reads them.
pub fn whole(ctx: &Context, id: Id, text: &str, n: usize) {
    let Some(c) = caret(ctx, id).filter(|c| c.is_empty()).map(|c| usize::from(c.primary.index)) else { return };
    let hit = |k: Key| ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key, pressed: true, .. } if *key == k)));
    let (back, del) = (hit(Key::Backspace), hit(Key::Delete));
    let b = byte(text, c);
    if let Some((r, _)) = marks(text).into_iter().find(|(r, i)| *i < n && (back && r.end == b || del && r.start == b)) {
        let from = text[..r.start].chars().count();
        set_caret(ctx, id, text::CCursorRange::two(at(from), at(from + text[r].chars().count())));
    }
}
/// The caret never stands inside a mark.
fn step_over(ctx: &Context, id: Id, text: &str, n: usize) {
    let Some(c) = caret(ctx, id) else { return };
    let b = byte(text, usize::from(c.primary.index));
    let Some((r, _)) = marks(text).into_iter().find(|(r, i)| *i < n && r.start < b && b < r.end) else { return };
    let to = if ctx.input(|i| i.key_down(Key::ArrowLeft)) { r.start } else { r.end };
    let to = at(text[..to].chars().count());
    set_caret(ctx, id, if c.is_empty() { text::CCursorRange::one(to) } else { text::CCursorRange { primary: to, ..c } });
}
/// How a mark is set in the box: unseen, and as wide as its chip.
pub fn room(ui: &Painter, mark: &str) -> TextFormat {
    let font = sans(14.0);
    let chip = 4.0 + 20.0 + 7.0 + wide(ui, "Image", sans(13.0)) + 26.0;
    let own = wide(ui, mark, font.clone());
    TextFormat { font_id: font, color: Color32::TRANSPARENT, line_height: Some(TALL + 2.0), valign: Align::Center, extra_letter_spacing: ((chip + 2.0 - own) / mark.chars().count() as f32).max(0.0), ..Default::default() }
}
/// Draws the chips over their marks. A press on one shows its picture; only its cross takes it out.
pub fn chips(ui: &mut Ui, kit: &mut Kit, id: Id, text: &mut String, images: &[Image], galley: &Galley, from: Pos2) {
    step_over(ui.ctx(), id, text, images.len());
    let look = kit.look;
    let mut gone = None;
    for (n, (r, i)) in marks(text).into_iter().filter(|m| m.1 < images.len()).enumerate() {
        let start = text[..r.start].chars().count();
        let place = |c: usize| galley.pos_from_cursor(at(c)).translate(from.to_vec2());
        let (a, b) = (place(start), place(start + text[r.clone()].chars().count()));
        let chip = Rect::from_min_max(pos2(a.min.x + 1.0, a.center().y - TALL / 2.0), pos2(b.min.x - 1.0, a.center().y + TALL / 2.0));
        let (body, x) = chip.split_left_right_at_x(chip.max.x - 24.0);
        let see = press(ui, body, (id, "see", n), "Show image").on_hover_cursor(CursorIcon::PointingHand);
        let out = press(ui, x, (id, "out", n), "Remove image").on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect_filled(chip, 8.0, if see.hovered() || out.hovered() { look.glow } else { look.lift2 });
        let small = Rect::from_min_size(chip.min + vec2(3.0, 3.0), Vec2::splat(20.0));
        match crate::chat::texture(ui.ctx(), kit, &images[i].data) {
            Some(t) => {
                // The middle of the picture, cut square.
                let s = t.resolution_vec2();
                let k = vec2(s.y / s.x, s.x / s.y).min(Vec2::splat(1.0));
                let part = Rect::from_center_size(pos2(0.5, 0.5), k);
                ui.painter().add(epaint::RectShape::filled(small, 6.0, Color32::WHITE).with_texture(t.id(), part));
            }
            None => art::icon(ui.painter(), "image", small.center(), 14.0, look.ink2),
        }
        ui.painter().text(pos2(small.max.x + 7.0, chip.center().y), Align2::LEFT_CENTER, "Image", sans(13.0), look.fg);
        art::icon(ui.painter(), "x", pos2(chip.max.x - 13.0, chip.center().y), 12.0, if out.hovered() { look.fg } else { look.ink3 });
        if see.clicked() {
            kit.kept.looking = Some(images[i].data.clone());
        }
        if out.clicked() {
            gone = Some((r, start));
        }
    }
    if let Some((r, start)) = gone {
        let end = r.end + usize::from(text[r.end..].starts_with(' '));
        text.replace_range(r.start..end, "");
        set_caret(ui.ctx(), id, text::CCursorRange::one(at(start)));
    }
}
/// A picture over the whole window. Escape, its cross or any press shuts it.
pub fn show(ui: &Ui, kit: &mut Kit) {
    let Some(data) = kit.kept.looking.clone() else { return };
    let window = ui.ctx().content_rect();
    Area::new(Id::unique("looking")).order(Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
        let back = ui.allocate_rect(window, Sense::click());
        ui.painter().rect_filled(window, 0.0, Color32::from_black_alpha(190));
        if let Some(t) = crate::chat::texture(ui.ctx(), kit, &data) {
            let (s, room) = (t.resolution_vec2() / ui.ctx().pixels_per_point(), window.shrink2(vec2(48.0, 56.0)).size());
            let r = Rect::from_center_size(window.center(), s * (room.x / s.x).min(room.y / s.y).min(1.0));
            ui.painter().add(epaint::RectShape::filled(r, 12.0, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))));
        }
        let x = button(ui, kit, pos2(window.max.x - 34.0, window.min.y + 62.0), 36.0, "x", "Close").clicked();
        if x || back.clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            kit.kept.looking = None;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_keep_to_their_marks() {
        let pics: Vec<Image> = ["a", "b", "c"].map(|d| Image { data: d.into(), mime: String::new() }).to_vec();
        let (text, sent) = settle("hi [Image #3] and [Image #1], [Image #3] not [Image #9]", &pics);
        assert_eq!(text, "hi [Image #1] and [Image #2], [Image #1] not [Image #9]");
        assert_eq!(sent.iter().map(|p| p.data.as_str()).collect::<Vec<_>>(), ["c", "a"]);
        assert_eq!(strip("é [Image #1] or [Image #2] [Image #x]", 1), "é [Image #1] or [Image #x]");
        assert_eq!(shift("[Image #1][Image #2]", 2), "[Image #3][Image #4]");
        assert!(marks("[Image #0] [Image #] [Image #2").is_empty());
    }
}
