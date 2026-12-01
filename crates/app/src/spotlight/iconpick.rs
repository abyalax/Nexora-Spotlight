//! Icon picker: F2 (or "Change icon" in the right-click menu) on an app opens the icon pack as a list; typing filters it, Enter applies the
//! selected image to that app, "Automatic icon" goes back to the pack match or the Windows icon.

use super::*;

fn is_image_file(p: &str) -> bool {
  let path = std::path::Path::new(p);
  path.is_file()
    && path.extension().is_some_and(|x| {
      ["png", "jpg", "jpeg", "bmp", "ico", "gif"]
        .iter()
        .any(|e| x.eq_ignore_ascii_case(e))
    })
}

impl Spot {
  /// Text shown in the input line while it is empty.
  pub(super) fn placeholder(&self) -> String {
    match &self.icon_edit {
      Some(ie) => format!("Icon for {} \u{2014} type a name, or an image path", ie.name),
      None => self.mode.title().to_string(),
    }
  }

  /// The input line changed: refresh the result list (and the file search where it applies).
  pub(super) fn query_changed(&mut self) {
    if self.icon_edit.is_none() && matches!(self.mode, Mode::Search | Mode::Files) {
      self.request_files();
    }
    self.rebuild_rows();
    self.render();
  }

  /// Opens the icon picker for the selected app row. Other rows (files, calculator, web ...) are ignored.
  pub(super) fn start_icon_edit(&mut self) {
    if self.icon_edit.is_some() {
      return;
    }
    let Some(row) = self.rows.get(self.sel).cloned() else {
      return;
    };
    if row.kind != RKind::App || row.path.is_empty() {
      return;
    }
    self.start_icon_edit_for(row.path, row.title);
  }

  /// Opens the icon picker for the app at `path` (named `name`), whichever row is selected.
  pub(super) fn start_icon_edit_for(&mut self, path: String, name: String) {
    if self.icon_edit.is_some() {
      return;
    }
    self.menu = None;
    self.icon_edit = Some(IconEdit {
      path,
      name,
      prev_mode: self.mode,
      prev_query: self.query.clone(),
    });
    self.mode = Mode::Search;
    self.query.clear();
    self.edit = LineEdit::default();
    self.filter = None;
    self.files.clear();
    self.more_open = false;
    self.editing = None;
    self.pscroll = 0.0;
    self.rebuild_rows();
    self.render();
  }

  /// The icon pack or an icon choice changed: drop the cached icons and draw again.
  pub(super) fn icons_changed(&mut self) {
    self.icon_cache.clear();
    self.icon_misses.clear();
    self.render();
  }

  /// Leaves the picker and restores the mode and query that were open before it.
  pub(super) fn end_icon_edit(&mut self) {
    let Some(ie) = self.icon_edit.take() else {
      return;
    };
    self.mode = ie.prev_mode;
    self.query = ie.prev_query;
    self.edit = LineEdit::at_end(&self.query);
    self.files.clear();
    if matches!(self.mode, Mode::Search | Mode::Files) {
      self.request_files();
    }
    self.rebuild_rows();
    self.render();
  }

  /// Saves the selected picker row as the icon of the app being edited, then leaves the picker.
  pub(super) fn apply_icon_choice(&mut self) {
    let Some(ie) = self.icon_edit.clone() else {
      return;
    };
    let Some(row) = self.rows.get(self.sel).cloned() else {
      return;
    };
    match row.kind {
      RKind::Icon => {
        let Some(img) = row.path.strip_prefix(RAW_PREFIX) else {
          return;
        };
        crate::iconedit::set(&ie.path, Some(img));
      }
      RKind::IconReset => crate::iconedit::set(&ie.path, None),
      _ => return,
    }
    self.icon_cache.clear();
    self.icon_misses.clear();
    self.end_icon_edit();
  }

  /// Rows of the picker: "Automatic icon", a typed image path if it is a file, then the matching pack icons.
  pub(super) fn rebuild_icon_rows(&mut self) {
    let q = self.query.trim().trim_matches('"').trim().to_string();
    let pack_empty = spotlight_platform::iconpack::count() == 0;
    self.rows.push(Row {
      kind: RKind::IconReset,
      title: "Automatic icon".to_string(),
      sub: if pack_empty {
        "Icon pack not found in %APPDATA%\\nexora\\icons".to_string()
      } else {
        "Best match from the icon pack, or the Windows icon".to_string()
      },
      path: String::new(),
    });
    if is_image_file(&q) {
      let name = q.rsplit(['\\', '/']).next().unwrap_or(&q).to_string();
      self.rows.push(Row {
        kind: RKind::Icon,
        title: name,
        sub: q.clone(),
        path: format!("{RAW_PREFIX}{q}"),
      });
    }
    for (name, png) in spotlight_platform::iconpack::search(&q, 60) {
      let folder = std::path::Path::new(&png)
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|f| f.to_str())
        .filter(|f| !f.eq_ignore_ascii_case("icons"))
        .unwrap_or("")
        .to_string();
      self.rows.push(Row {
        kind: RKind::Icon,
        title: name,
        sub: folder,
        path: format!("{RAW_PREFIX}{png}"),
      });
    }
    // Start on the first image, so Enter right after F2 does not just reset the icon.
    self.sel = 1.min(self.rows.len().saturating_sub(1));
  }
}
