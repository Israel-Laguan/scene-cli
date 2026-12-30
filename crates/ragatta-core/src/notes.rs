//! Lines of a note that can be ticked. They are plain text in the note of the cut, so nothing else is stored.
//! Adapted from Il Teatrino.
//!
//! `[ ] fix the hand @48` is open and is about frame 48. `[x]` is done. Every other line stays as it is.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tick {
    /// The line in the note, from 1.
    pub line: usize,
    pub done: bool,
    pub text: String,
    pub frame: Option<u32>,
}

fn read(line: &str) -> Option<(bool, &str)> {
    let (mark, rest) = (line.get(..3)?, &line[3..]);
    let done = match mark {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| (done, rest.trim()))
}

/// The frame at the end of a line, and the words before it.
fn frame(text: &str) -> (&str, Option<u32>) {
    let (words, last) = text.rsplit_once(char::is_whitespace).unwrap_or(("", text));
    match last.strip_prefix('@').filter(|n| n.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.parse().ok()) {
        Some(frame) => (words.trim_end(), Some(frame)),
        None => (text, None),
    }
}

pub fn ticks(notes: &str) -> Vec<Tick> {
    let one = |(line, words): (usize, &str)| {
        let (done, words) = read(words)?;
        let (text, frame) = frame(words);
        Some(Tick { line, done, text: text.to_owned(), frame })
    };
    (1..).zip(notes.split('\n')).filter_map(one).collect()
}

/// The note with one line changed. The others stay byte for byte.
fn with_line(notes: &str, number: usize, change: impl FnOnce(&str) -> Option<String>) -> Result<String, String> {
    let mut lines: Vec<String> = notes.split('\n').map(str::to_owned).collect();
    let at = number.checked_sub(1).filter(|at| lines.get(*at).is_some_and(|l| read(l).is_some()));
    let Some(at) = at else {
        let known: Vec<_> = ticks(notes).iter().map(|t| t.line.to_string()).collect();
        let known = if known.is_empty() { "The note has none".into() } else { format!("There are ticks in line {}", known.join(", ")) };
        return Err(format!("line {number} has no tick. {known}"));
    };
    match change(&lines[at]) {
        Some(new) => lines[at] = new,
        None => _ = lines.remove(at),
    }
    Ok(lines.join("\n"))
}

/// The note with another open line, about a frame of a cut that has `frames` of them.
pub fn add(notes: &str, words: &str, at: Option<u32>, frames: u32) -> Result<String, String> {
    let words = words.trim();
    if words.is_empty() || words.contains(char::is_control) {
        return Err("a new line needs words on one line".into());
    }
    let last = frames.max(1) - 1;
    if at.or(frame(words).1).is_some_and(|f| f > last) {
        return Err(format!("the frame must be one of the cut, from 0 to {last}"));
    }
    let line = at.map_or(format!("[ ] {words}"), |f| format!("[ ] {words} @{f}"));
    let end = if notes.is_empty() || notes.ends_with('\n') { "" } else { "\n" };
    Ok(format!("{notes}{end}{line}"))
}

/// Ticks a line, or opens one that is done. Only the mark changes.
pub fn tick(notes: &str, line: usize) -> Result<String, String> {
    with_line(notes, line, |l| Some(format!("{}{}", if l.starts_with("[ ]") { "[x]" } else { "[ ]" }, &l[3..])))
}

pub fn remove(notes: &str, line: usize) -> Result<String, String> {
    with_line(notes, line, |_| None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lines_with_a_mark_are_ticks() {
        let notes = "Slower here\n[ ] fix the hand @48\n[x]\n[X] mail a@7 \n [ ] not at the start\n[x]no\n[ ] @3\n[ ] at @4x\né[ ]";
        let all: Vec<_> = ticks(notes).into_iter().map(|t| (t.line, t.done, t.text, t.frame)).collect();
        let wanted =
            [(2, false, "fix the hand", Some(48)), (3, true, "", None), (4, true, "mail a@7", None), (7, false, "", Some(3)), (8, false, "at @4x", None)];
        assert_eq!(all, wanted.map(|(l, d, t, f)| (l, d, t.to_owned(), f)));
        assert!(ticks("").is_empty() && ticks("[ ] too long @99999999999").first().unwrap().frame.is_none());
    }

    #[test]
    fn one_line_changes_and_the_others_stay() {
        let notes = "a\r\n[ ]  b  @2\r\n\n[x] c\n";
        assert_eq!(tick(notes, 2).unwrap(), "a\r\n[x]  b  @2\r\n\n[x] c\n");
        assert_eq!(tick(notes, 4).unwrap(), "a\r\n[ ]  b  @2\r\n\n[ ] c\n");
        assert_eq!(remove(notes, 4).unwrap(), "a\r\n[ ]  b  @2\r\n\n");
        for wrong in [0, 1, 3, 5, 9] {
            assert_eq!(tick(notes, wrong).unwrap_err(), format!("line {wrong} has no tick. There are ticks in line 2, 4"));
        }
        assert!(tick("", 1).unwrap_err().ends_with("The note has none"));
    }

    #[test]
    fn a_new_line_is_about_a_frame_of_the_cut() {
        assert_eq!(add("", " look up ", Some(4), 5).unwrap(), "[ ] look up @4");
        assert_eq!(add("a", "b", None, 5).unwrap(), "a\n[ ] b");
        assert_eq!(add("a\n", "b @2", None, 5).unwrap(), "a\n[ ] b @2");
        for (words, at) in [("b", Some(5)), ("b @5", None), (" ", None), ("a\nb", None)] {
            assert!(add("", words, at, 5).is_err(), "{words:?}");
        }
    }
}
