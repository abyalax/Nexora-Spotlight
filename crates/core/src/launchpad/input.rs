//! Single-line text editing model: caret, selection and the usual keyboard shortcuts.
//!
//! Positions are character indices (not bytes), so every operation is safe on multi-byte text.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineEdit {
  /// Caret position in characters.
  pub caret: usize,
  /// Other end of the selection; `None` when nothing is selected.
  pub anchor: Option<usize>,
}

fn byte_at(s: &str, ch: usize) -> usize {
  s.char_indices().nth(ch).map(|(i, _)| i).unwrap_or(s.len())
}

fn is_word(c: char) -> bool {
  c.is_alphanumeric() || c == '_'
}

impl LineEdit {
  pub fn at_end(text: &str) -> Self {
    Self {
      caret: text.chars().count(),
      anchor: None,
    }
  }

  pub fn clamp(&mut self, text: &str) {
    let n = text.chars().count();
    self.caret = self.caret.min(n);
    self.anchor = self.anchor.map(|a| a.min(n)).filter(|a| *a != self.caret);
  }

  /// Selected range in characters, ordered.
  pub fn range(&self) -> Option<(usize, usize)> {
    self
      .anchor
      .filter(|a| *a != self.caret)
      .map(|a| (a.min(self.caret), a.max(self.caret)))
  }

  pub fn selected<'a>(&self, text: &'a str) -> Option<&'a str> {
    let (a, b) = self.range()?;
    Some(&text[byte_at(text, a)..byte_at(text, b)])
  }

  fn delete_range(&mut self, text: &mut String) -> bool {
    let Some((a, b)) = self.range() else {
      return false;
    };
    let (ba, bb) = (byte_at(text, a), byte_at(text, b));
    text.replace_range(ba..bb, "");
    self.caret = a;
    self.anchor = None;
    true
  }

  /// Types `s` at the caret, replacing the selection.
  pub fn insert(&mut self, text: &mut String, s: &str) {
    self.clamp(text);
    self.delete_range(text);
    let at = byte_at(text, self.caret);
    text.insert_str(at, s);
    self.caret += s.chars().count();
  }

  pub fn select_all(&mut self, text: &str) {
    let n = text.chars().count();
    self.anchor = (n > 0).then_some(0);
    self.caret = n;
  }

  /// Backspace; with `word` it removes back to the start of the previous word (Ctrl+Backspace).
  pub fn backspace(&mut self, text: &mut String, word: bool) {
    self.clamp(text);
    if self.delete_range(text) || self.caret == 0 {
      return;
    }
    let from = if word { self.word_left(text) } else { self.caret - 1 };
    self.anchor = Some(from);
    self.delete_range(text);
  }

  /// Delete key; with `word` it removes up to the end of the next word (Ctrl+Delete).
  pub fn delete(&mut self, text: &mut String, word: bool) {
    self.clamp(text);
    if self.delete_range(text) || self.caret >= text.chars().count() {
      return;
    }
    let to = if word { self.word_right(text) } else { self.caret + 1 };
    self.anchor = Some(to);
    self.delete_range(text);
  }

  fn word_left(&self, text: &str) -> usize {
    let c: Vec<char> = text.chars().collect();
    let mut i = self.caret.min(c.len());
    while i > 0 && !is_word(c[i - 1]) {
      i -= 1;
    }
    while i > 0 && is_word(c[i - 1]) {
      i -= 1;
    }
    i
  }

  fn word_right(&self, text: &str) -> usize {
    let c: Vec<char> = text.chars().collect();
    let mut i = self.caret.min(c.len());
    while i < c.len() && !is_word(c[i]) {
      i += 1;
    }
    while i < c.len() && is_word(c[i]) {
      i += 1;
    }
    i
  }

  fn go(&mut self, to: usize, extend: bool) {
    if extend {
      self.anchor.get_or_insert(self.caret);
    } else {
      self.anchor = None;
    }
    self.caret = to;
  }

  /// Left arrow. Without Shift a selection collapses to its left edge, like every text field.
  pub fn left(&mut self, text: &str, extend: bool, word: bool) {
    self.clamp(text);
    if !extend && let Some((a, _)) = self.range() {
      self.caret = a;
      self.anchor = None;
      return;
    }
    let to = if word { self.word_left(text) } else { self.caret.saturating_sub(1) };
    self.go(to, extend);
  }

  pub fn right(&mut self, text: &str, extend: bool, word: bool) {
    self.clamp(text);
    if !extend && let Some((_, b)) = self.range() {
      self.caret = b;
      self.anchor = None;
      return;
    }
    let n = text.chars().count();
    let to = if word { self.word_right(text) } else { (self.caret + 1).min(n) };
    self.go(to, extend);
  }

  pub fn home(&mut self, extend: bool) {
    self.go(0, extend);
  }

  pub fn end(&mut self, text: &str, extend: bool) {
    self.go(text.chars().count(), extend);
  }
}

/// Single-line version of pasted text: line breaks and tabs become spaces, other control characters are dropped.
pub fn sanitize_paste(s: &str) -> String {
  s.chars()
    .filter_map(|c| match c {
      '\r' | '\n' | '\t' => Some(' '),
      c if c.is_control() => None,
      c => Some(c),
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn ed(text: &str, caret: usize) -> (String, LineEdit) {
    (text.to_string(), LineEdit { caret, anchor: None })
  }

  #[test]
  fn insert_at_caret_and_replace_selection() {
    let (mut t, mut e) = ed("helo", 3);
    e.insert(&mut t, "l");
    assert_eq!((t.as_str(), e.caret), ("hello", 4));
    e.select_all(&t);
    e.insert(&mut t, "bye");
    assert_eq!((t.as_str(), e.caret, e.anchor), ("bye", 3, None));
  }

  #[test]
  fn select_all_then_backspace_clears() {
    let (mut t, mut e) = ed("abc", 3);
    e.select_all(&t);
    assert_eq!(e.selected(&t), Some("abc"));
    e.backspace(&mut t, false);
    assert_eq!((t.as_str(), e.caret), ("", 0));
  }

  #[test]
  fn ctrl_backspace_and_delete_remove_words() {
    let (mut t, mut e) = ed("open the door", 13);
    e.backspace(&mut t, true);
    assert_eq!(t, "open the ");
    e.backspace(&mut t, true);
    assert_eq!(t, "open ");
    let (mut t, mut e) = ed("open the door", 0);
    e.delete(&mut t, true);
    assert_eq!(t, " the door");
  }

  #[test]
  fn shift_arrows_extend_and_plain_arrows_collapse() {
    let (t, mut e) = ed("abcdef", 3);
    e.left(&t, true, false);
    e.left(&t, true, false);
    assert_eq!((e.range(), e.selected(&t)), (Some((1, 3)), Some("bc")));
    e.left(&t, false, false);
    assert_eq!((e.caret, e.range()), (1, None));
    e.end(&t, true);
    assert_eq!(e.selected(&t), Some("bcdef"));
    e.right(&t, false, false);
    assert_eq!(e.caret, 6);
  }

  #[test]
  fn works_on_multibyte_text() {
    let (mut t, mut e) = ed("héllo", 2);
    e.backspace(&mut t, false);
    assert_eq!(t, "hllo");
    e.insert(&mut t, "é");
    assert_eq!(t, "héllo");
  }

  #[test]
  fn word_jumps_skip_punctuation() {
    let (t, mut e) = ed("foo, bar_baz", 12);
    e.left(&t, false, true);
    assert_eq!(e.caret, 5);
    e.left(&t, false, true);
    assert_eq!(e.caret, 0);
    e.right(&t, false, true);
    assert_eq!(e.caret, 3);
  }

  #[test]
  fn paste_becomes_one_line() {
    assert_eq!(sanitize_paste("a\r\nb\tc\u{0}"), "a  b c");
  }
}
