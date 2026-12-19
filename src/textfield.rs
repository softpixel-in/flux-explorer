//! A single-line text field: cursor, selection, word jumps, clipboard.

use gpui::{Div, Modifiers, ParentElement, Rgba, Styled, div, px};

pub struct TextField {
    pub text: String,
    /// Byte offset of the caret (always on a char boundary).
    cursor: usize,
    /// Other end of the selection, if any.
    anchor: Option<usize>,
}

pub enum FieldKey {
    /// The key changed or moved something.
    Handled,
    /// Copy this text to the clipboard (ctrl+c / ctrl+x).
    Copy(String),
    /// Not a text-editing key; the caller decides.
    Unhandled,
}

impl TextField {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor = text.len();
        Self { text, cursor, anchor: None }
    }

    /// Text with `start..end` selected, caret at `end`.
    pub fn with_selection(text: impl Into<String>, start: usize, end: usize) -> Self {
        let mut f = Self::new(text);
        let end = end.min(f.text.len());
        f.cursor = end;
        f.anchor = (start < end).then_some(start);
        f
    }

    /// For file names: select the part before the extension, like most save dialogs.
    pub fn file_name(name: &str) -> Self {
        let stem = match name.rfind('.') {
            Some(i) if i > 0 => i,
            _ => name.len(),
        };
        Self::with_selection(name, 0, stem)
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        (a != self.cursor).then(|| (a.min(self.cursor), a.max(self.cursor)))
    }

    fn delete_selection(&mut self) -> bool {
        match self.selection() {
            Some((s, e)) => {
                self.text.replace_range(s..e, "");
                self.cursor = s;
                self.anchor = None;
                true
            }
            None => {
                self.anchor = None;
                false
            }
        }
    }

    pub fn insert(&mut self, s: &str) {
        self.delete_selection();
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(self.cursor, &s);
        self.cursor += s.len();
    }

    fn prev(&self, i: usize) -> usize {
        self.text[..i].char_indices().next_back().map(|(j, _)| j).unwrap_or(0)
    }

    fn next(&self, i: usize) -> usize {
        self.text[i..].chars().next().map(|c| i + c.len_utf8()).unwrap_or(i)
    }

    fn word_left(&self, mut i: usize) -> usize {
        let is_word = |c: char| c.is_alphanumeric();
        while i > 0 && !self.text[..i].chars().next_back().is_some_and(is_word) {
            i = self.prev(i);
        }
        while i > 0 && self.text[..i].chars().next_back().is_some_and(is_word) {
            i = self.prev(i);
        }
        i
    }

    fn word_right(&self, mut i: usize) -> usize {
        let is_word = |c: char| c.is_alphanumeric();
        let n = self.text.len();
        while i < n && !self.text[i..].chars().next().is_some_and(is_word) {
            i = self.next(i);
        }
        while i < n && self.text[i..].chars().next().is_some_and(is_word) {
            i = self.next(i);
        }
        i
    }

    fn move_to(&mut self, to: usize, extend: bool) {
        if extend {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }
        self.cursor = to;
    }

    /// Handle an editing key. `paste` is the clipboard text, read by the caller for ctrl+v.
    pub fn key(&mut self, key: &str, ch: Option<&str>, m: Modifiers, paste: Option<String>) -> FieldKey {
        let word = m.control || m.alt;
        let ext = m.shift;
        match key {
            "left" => {
                let to = match self.selection() {
                    Some((s, _)) if !ext => s,
                    _ if word => self.word_left(self.cursor),
                    _ => self.prev(self.cursor),
                };
                self.move_to(to, ext);
            }
            "right" => {
                let to = match self.selection() {
                    Some((_, e)) if !ext => e,
                    _ if word => self.word_right(self.cursor),
                    _ => self.next(self.cursor),
                };
                self.move_to(to, ext);
            }
            "home" => self.move_to(0, ext),
            "end" => self.move_to(self.text.len(), ext),
            "backspace" => {
                if !self.delete_selection() {
                    let from = if word { self.word_left(self.cursor) } else { self.prev(self.cursor) };
                    self.text.replace_range(from..self.cursor, "");
                    self.cursor = from;
                }
            }
            "delete" => {
                if !self.delete_selection() {
                    let to = if word { self.word_right(self.cursor) } else { self.next(self.cursor) };
                    self.text.replace_range(self.cursor..to, "");
                }
            }
            _ if m.control => match key {
                "a" => {
                    self.anchor = Some(0);
                    self.cursor = self.text.len();
                }
                "e" => self.move_to(self.text.len(), false),
                "u" => {
                    self.text.replace_range(..self.cursor, "");
                    self.cursor = 0;
                    self.anchor = None;
                }
                "w" => return self.key("backspace", None, Modifiers { control: true, ..Default::default() }, None),
                "c" | "x" => {
                    let Some((s, e)) = self.selection() else { return FieldKey::Handled };
                    let t = self.text[s..e].to_string();
                    if key == "x" {
                        self.delete_selection();
                    }
                    return FieldKey::Copy(t);
                }
                "v" => {
                    if let Some(p) = paste {
                        self.insert(p.lines().next().unwrap_or(""));
                    }
                }
                _ => return FieldKey::Unhandled,
            },
            _ => match ch.filter(|c| !c.chars().any(char::is_control)) {
                Some(c) if !m.alt => self.insert(c),
                _ => return FieldKey::Unhandled,
            },
        }
        FieldKey::Handled
    }

    /// The text with caret and selection. `caret` hides the caret when the field isn't active.
    pub fn render(&self, txt: Rgba, sel_bg: Rgba, sel_fg: Rgba, caret: Rgba) -> Div {
        let (s, e) = self.selection().unwrap_or((self.cursor, self.cursor));
        let bar = || div().flex_none().w(px(2.)).h(px(15.)).bg(caret);
        let span = |t: &str| div().flex_none().whitespace_nowrap().child(t.to_string());
        let caret_at_start = self.cursor == s && s != e;
        div()
            .flex()
            .items_center()
            .min_w_0()
            .overflow_hidden()
            .text_color(txt)
            .child(span(&self.text[..s]))
            .when_some_bar(caret_at_start, bar)
            .child(span(&self.text[s..e]).bg(sel_bg).text_color(sel_fg))
            .when_some_bar(!caret_at_start, bar)
            .child(span(&self.text[e..]))
    }
}

trait WhenBar {
    fn when_some_bar(self, cond: bool, bar: impl Fn() -> Div) -> Self;
}

impl WhenBar for Div {
    fn when_some_bar(self, cond: bool, bar: impl Fn() -> Div) -> Self {
        if cond { self.child(bar()) } else { self }
    }
}
