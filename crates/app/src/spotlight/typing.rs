//! Keyboard shortcuts of the input line: select all, copy, cut and paste.

use super::*;
use spotlight_core::input::sanitize_paste;

impl Spot {
  /// Handles Ctrl+A (0x41), Ctrl+C (0x43), Ctrl+V (0x56) and Ctrl+X (0x58).
  pub(super) fn shortcut(&mut self, vk: u16) {
    if self.editing.is_some() {
      return;
    }
    self.edit.clamp(&self.query);
    match vk {
      0x41 => {
        self.edit.select_all(&self.query);
        self.render();
      }
      0x43 => {
        if let Some(t) = self.edit.selected(&self.query) {
          clipboard::copy_text(t);
        }
      }
      0x58 => {
        if let Some(t) = self.edit.selected(&self.query).map(str::to_owned) {
          clipboard::copy_text(&t);
          self.edit.backspace(&mut self.query, false);
          self.query_changed();
        }
      }
      0x56 => {
        if let Some(t) = clipboard::paste_text().map(|t| sanitize_paste(&t)).filter(|t| !t.is_empty()) {
          self.edit.insert(&mut self.query, &t);
          self.query_changed();
        }
      }
      _ => {}
    }
  }

  /// True while the caret is not at the end of the text or a range is selected.
  pub(super) fn edit_in_middle(&mut self) -> bool {
    self.edit.clamp(&self.query);
    self.edit.range().is_some() || self.edit.caret < self.query.chars().count()
  }
}
