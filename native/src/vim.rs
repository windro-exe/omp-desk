//! Vim keys for the message box: the motions, operators and inserts people reach for in a few lines of text. The twin of `src/vim.ts`.
// shortcut: no visual mode, registers, marks, search or dot-repeat, add them if someone edits long texts here.
type Text = Vec<char>;
/// `on` means normal mode; `wait` holds the keys of a command that is not finished.
#[derive(Default, Clone, Debug)]
pub struct Vim {
    pub on: bool,
    pub wait: String,
    kept: Text,
    past: Vec<(Text, usize)>,
}

fn line_start(t: &[char], i: usize) -> usize {
    t[..i].iter().rposition(|c| *c == '\n').map_or(0, |n| n + 1)
}
fn line_end(t: &[char], i: usize) -> usize {
    t.iter().skip(i).position(|c| *c == '\n').map_or(t.len(), |n| n + i)
}
fn kind(c: Option<&char>) -> u8 {
    c.map_or(0, |c| if crate::read::blank(*c) { 0 } else if c.is_alphanumeric() || *c == '_' { 1 } else { 2 })
}

/// Where a motion goes, or nothing when the key is none.
fn motion(k: &str, t: &[char], i: usize) -> Option<usize> {
    let (start, end) = (line_start(t, i), line_end(t, i));
    Some(match k {
        "h" | "ArrowLeft" | "Backspace" => i.saturating_sub(1).max(start),
        "l" | "ArrowRight" | " " => (i + 1).min(end),
        "0" | "Home" => start,
        "^" => start + t[start..end].iter().position(|c| !crate::read::blank(*c)).unwrap_or(end - start),
        "$" | "End" => end,
        "j" | "ArrowDown" if end == t.len() => i,
        "j" | "ArrowDown" => (end + 1 + i - start).min(line_end(t, end + 1)),
        "k" | "ArrowUp" if start == 0 => i,
        "k" | "ArrowUp" => (line_start(t, start - 1) + i - start).min(start - 1),
        "gg" => 0,
        "G" => line_start(t, t.len()),
        "w" => {
            let (mut n, was) = (i, kind(t.get(i)));
            while was > 0 && n < t.len() && kind(t.get(n)) == was {
                n += 1;
            }
            while n < t.len() && kind(t.get(n)) == 0 {
                n += 1;
            }
            n
        }
        "e" => {
            let mut n = i + 1;
            while n < t.len() && kind(t.get(n)) == 0 {
                n += 1;
            }
            while n + 1 < t.len() && kind(t.get(n + 1)) == kind(t.get(n)) {
                n += 1;
            }
            n.min(t.len())
        }
        "b" => {
            let mut n = i;
            while n > 0 && kind(t.get(n - 1)) == 0 {
                n -= 1;
            }
            let was = n.checked_sub(1).map_or(0, |p| kind(t.get(p)));
            while n > 0 && kind(t.get(n - 1)) == was {
                n -= 1;
            }
            n
        }
        _ => return None,
    })
}
/// Count, operator, second count and the rest of a command.
fn parse(k: &str) -> (usize, Option<char>, &str) {
    fn number(k: &str) -> (usize, &str) {
        let n = if k.starts_with(|c: char| matches!(c, '1'..='9')) { k.bytes().take_while(u8::is_ascii_digit).count() } else { 0 };
        (k[..n].parse().unwrap_or(1), &k[n..])
    }
    let (count, rest) = number(k);
    let op = rest.chars().next().filter(|c| matches!(c, 'd' | 'c' | 'y'));
    let (more, rest) = number(if op.is_some() { &rest[1..] } else { rest });
    // Nobody means more than this, and a long count would only keep the box busy.
    (count.saturating_mul(more).min(10_000), op, rest)
}

impl Vim {
    fn save(&mut self, t: &[char], at: usize) {
        self.past.push((t.to_vec(), at));
        let extra = self.past.len().saturating_sub(100);
        self.past.drain(..extra);
    }
    /// Takes a piece out, keeps it for `p`, and starts typing after a change.
    fn cut(&mut self, t: &[char], at: usize, from: usize, to: usize, how: char) -> (Text, usize) {
        self.kept = t[from..to].to_vec();
        if how == 'y' {
            return (t.to_vec(), from);
        }
        self.save(t, at);
        if how == 'c' {
            self.on = false;
        }
        ([&t[..from], &t[to..]].concat(), from)
    }
    fn insert(&mut self, t: &[char], at: usize, place: usize, add: &str) -> (Text, usize) {
        if !add.is_empty() {
            self.save(t, at);
        }
        self.on = false;
        let add: Text = add.chars().collect();
        ([&t[..place], &add, &t[place..]].concat(), place + add.len())
    }
    /// One key in normal mode. Nothing comes back when Vim has no use for it, and the box may take it. Places count signs, not bytes.
    pub fn press(&mut self, key: &str, text: &str, at: usize) -> Option<(String, usize)> {
        if key.chars().nth(1).is_some() && !["Arrow", "Home", "End", "Backspace"].iter().any(|k| key.starts_with(k)) {
            return None;
        }
        let t: Text = text.chars().collect();
        let (text, at) = self.run(key, &t, at.min(t.len()));
        Some((text.into_iter().collect(), at))
    }
    fn run(&mut self, key: &str, t: &[char], at: usize) -> (Text, usize) {
        let whole = format!("{}{key}", self.wait);
        let (times, op, rest) = parse(&whole);
        if rest.is_empty() || rest == "g" || rest == "r" && op.is_none() {
            self.wait += key;
            return (t.to_vec(), at);
        }
        self.wait.clear();
        let go = |k: &str| (0..times).try_fold(at, |to, _| motion(k, t, to));
        let (start, end) = (line_start(t, at), line_end(t, at));
        if let Some(op) = op {
            if rest.chars().eq([op]) {
                let last = (1..times).fold(end, |last, _| if last < t.len() { line_end(t, last + 1) } else { last });
                if op == 'c' {
                    return self.cut(t, at, start, last, op);
                }
                // The last line goes with the break before it, so no empty line is left.
                let from = if last == t.len() && op == 'd' { start.saturating_sub(1) } else { start };
                let (text, n) = self.cut(t, at, from, t.len().min(last + 1), op);
                self.kept = [&t[start..last], &['\n']].concat();
                return if op == 'y' { (text, at) } else { let n = line_start(&text, n.min(text.len())); (text, n) };
            }
            let word = op == 'c' && rest == "w" && kind(t.get(at)) > 0;
            let Some(to) = go(if word { "e" } else { rest }) else { return (t.to_vec(), at) };
            let past = (rest == "e" || word) as usize;
            return self.cut(t, at, at.min(to), t.len().min(at.max(to) + past), op);
        }
        if let Some(to) = go(rest) {
            return (t.to_vec(), to);
        }
        match rest {
            "i" => self.insert(t, at, at, ""),
            "a" => self.insert(t, at, end.min(at + 1), ""),
            "I" => self.insert(t, at, motion("^", t, at).unwrap_or(start), ""),
            "A" => self.insert(t, at, end, ""),
            "o" => self.insert(t, at, end, "\n"),
            "O" => (self.insert(t, at, start, "\n").0, start),
            "x" => self.cut(t, at, at, end.min(at + times), 'd'),
            "X" => self.cut(t, at, at.saturating_sub(times).max(start), at, 'd'),
            "s" => self.cut(t, at, at, end.min(at + times), 'c'),
            "D" => self.cut(t, at, at, end, 'd'),
            "C" => self.cut(t, at, at, end, 'c'),
            "S" => self.cut(t, at, start, end, 'c'),
            "p" | "P" => {
                self.save(t, at);
                let whole = self.kept.last() == Some(&'\n');
                let place = match (whole, rest) {
                    (true, "P") => start,
                    (true, _) => end + 1,
                    (_, "P") => at,
                    _ => end.min(at + 1),
                };
                // After a last line without a break, the break goes in front.
                let add = if whole && place > t.len() { [&['\n'], &self.kept[..self.kept.len() - 1]].concat() } else { self.kept.clone() };
                let into = place.min(t.len());
                ([&t[..into], &add, &t[into..]].concat(), if whole { place } else { into + add.len().saturating_sub(1) })
            }
            "u" => self.past.pop().unwrap_or_else(|| (t.to_vec(), at)),
            _ if rest.starts_with('r') && at < end => {
                self.save(t, at);
                let mut t = t.to_vec();
                t[at] = rest.chars().nth(1).unwrap_or(t[at]);
                (t, at)
            }
            _ => (t.to_vec(), at),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Keys one after the other, from normal mode at the start; `|` is where the cursor ends.
    fn typed(text: &str, keys: &str) -> String {
        let mut v = Vim { on: true, ..Vim::default() };
        let (mut t, mut at) = (text.to_string(), 0);
        for k in keys.chars() {
            (t, at) = v.press(&k.to_string(), &t, at).unwrap();
        }
        let mut t: Text = t.chars().collect();
        t.insert(at, '|');
        t.into_iter().collect()
    }
    #[test]
    fn commands_do_what_vim_does() {
        for (text, keys, want) in [
            ("one two three", "dw", "|two three"), ("one two three", "2dw", "|three"), ("one two three", "wcw", "one | three"), ("a\nb\nc", "jdd", "a\n|c"), ("a\nb", "jdd", "|a"),
            ("a\nb", "yyp", "a\n|a\nb"), ("a\nb", "Gyyp", "a\nb\n|b"), ("ab", "xp", "b|a"), ("abc", "$X", "ab|"), ("abc", "rx", "|xbc"), ("a b", "wD", "a |"), ("a b", "xxu", "| b"),
            ("a\nb", "o", "a\n|\nb"), ("a\nb", "jO", "a\n|\nb"), ("  x", "$^", "  |x"), ("one two", "wb", "|one two"), ("é日 x", "w", "é日 |x"), ("a\nb", "Gddgg", "|a"), ("\na", "0", "|\na"),
        ] {
            assert_eq!(typed(text, keys), want, "{keys:?} on {text:?}");
        }
    }
    #[test]
    fn answers_as_the_web_app_does() {
        let (mut ran, mut wrong) = (0, vec![]);
        for l in include_str!("../tests/recorded/vim.jsonl").lines() {
            let c: serde_json::Value = serde_json::from_str(l).unwrap();
            let a = &c["args"];
            let (Some(key), Some(text), Some(at)) = (a[1].as_str(), a[2].as_str(), a[3].as_u64()) else { continue };
            // Before a first line that is empty the web app counts one too many; and it counts in halves of signs.
            if c["fn"] != "press" || at as usize > text.len() || !text.is_ascii() || text.starts_with('\n') || !a[0]["wait"].as_str().is_some_and(|w| w.is_ascii() && w.len() < 6) || !a[0]["kept"].as_str().is_some_and(str::is_ascii) || a[0]["past"].as_array().is_some_and(|p| !p.is_empty()) {
                continue;
            }
            let mut v = Vim { on: a[0]["on"] == true, wait: a[0]["wait"].as_str().unwrap().into(), kept: a[0]["kept"].as_str().unwrap().chars().collect(), past: vec![] };
            let got = v.press(key, text, at as usize).map_or(serde_json::json!({ "$undefined": true }), |(t, i)| serde_json::json!({ "text": t, "at": i }));
            ran += 1;
            if got != c["ok"] {
                wrong.push(format!("{a}\n  want {}\n  got  {got}", c["ok"]));
            }
        }
        assert!(wrong.is_empty(), "{} of {ran} differ\n{}", wrong.len(), wrong[..wrong.len().min(6)].join("\n"));
    }
}
