//! Right-click menu of the result list. On an app: Run as administrator, Open file location, Change icon, Add new icon
//! to pack (AppData). On a file: Open file location. Esc, a click elsewhere, typing or the wheel closes it; Up/Down and
//! Enter work too.

use super::*;
use crate::spotlight::canvas::{CenteredPosition, ColorOpacity, TextPosition, TextStyle};

const MENU_ITEM_H: f32 = 34.0;
const MENU_PAD: f32 = 6.0;

impl MenuAct {
  fn label(self) -> &'static str {
    match self {
      MenuAct::Admin => "Run as administrator",
      MenuAct::Reveal => "Open file location",
      MenuAct::ChangeIcon => "Change icon",
      MenuAct::AddIcon => "Add new icon to pack (AppData)",
    }
  }

  fn glyph(self) -> &'static str {
    match self {
      MenuAct::Admin => "\u{E7EF}",
      MenuAct::Reveal => "\u{E838}",
      MenuAct::ChangeIcon => "\u{E70F}",
      MenuAct::AddIcon => "\u{E710}",
    }
  }
}

impl Spot {
  /// Opens the menu for result row `i` at window position (`x`, `y`). Returns false for rows that have no menu
  /// (calculator, web search, clipboard ...), and while the icon picker is open.
  pub(super) fn open_menu(&mut self, i: usize, x: f32, y: f32) -> bool {
    if self.icon_edit.is_some() {
      return false;
    }
    let Some(row) = self.rows.get(i).cloned() else {
      return false;
    };
    if row.path.is_empty() {
      return false;
    }
    let items = match row.kind {
      RKind::App => {
        let mut v = Vec::new();
        // Store apps are `shell:AppsFolder\..` monikers: there is no file to elevate or to show in Explorer.
        if !launch::is_store_app(&launch::target_of(&row.path)) {
          v.push(MenuAct::Admin);
          v.push(MenuAct::Reveal);
        }
        v.push(MenuAct::ChangeIcon);
        v.push(MenuAct::AddIcon);
        v
      }
      RKind::File => vec![MenuAct::Reveal],
      _ => return false,
    };
    self.sel = i;
    self.menu = Some(CtxMenu {
      x,
      y,
      path: row.path,
      name: row.title,
      items,
      sel: None,
    });
    true
  }

  /// Height of the open menu in pixels (0 when closed).
  pub(super) fn menu_h(&self) -> f32 {
    match &self.menu {
      Some(m) => (m.items.len() as f32 * MENU_ITEM_H + 2.0 * MENU_PAD) * self.dpi,
      None => 0.0,
    }
  }

  /// Up / Down inside the menu.
  pub(super) fn menu_move(&mut self, dy: i32) {
    let Some(m) = self.menu.as_mut() else { return };
    let n = m.items.len() as i32;
    if n == 0 {
      return;
    }
    let next = match m.sel {
      None if dy >= 0 => 0,
      None => n - 1,
      Some(i) => (i as i32 + dy).rem_euclid(n),
    };
    m.sel = Some(next as usize);
    self.render();
  }

  /// Enter inside the menu: runs the highlighted entry.
  pub(super) fn menu_enter(&mut self) -> Run {
    match self.menu.as_ref().and_then(|m| m.sel) {
      Some(i) => self.menu_pick(i),
      None => Run::Nothing,
    }
  }

  /// Runs entry `i` and closes the menu. Entries that start another program come back as a [`Run`], so the panel closes
  /// first; "Change icon" stays inside the panel.
  pub(super) fn menu_pick(&mut self, i: usize) -> Run {
    let Some(m) = self.menu.take() else {
      return Run::Nothing;
    };
    let Some(act) = m.items.get(i).copied() else {
      self.render();
      return Run::Nothing;
    };
    match act {
      MenuAct::Admin => Run::Admin(m.path),
      MenuAct::Reveal => Run::Reveal(m.path),
      MenuAct::AddIcon => Run::AddIcon(m.path),
      MenuAct::ChangeIcon => {
        self.start_icon_edit_for(m.path, m.name);
        Run::Nothing
      }
    }
  }

  /// Draws the menu on `body` (panel `t` is the panel rectangle in window coordinates) and returns its hit rectangles
  /// in the same panel-local space as the rest of `render_panel`.
  pub(super) fn draw_menu(&mut self, body: &ContainerVisual, t: Rect, fg: [u8; 3]) -> Vec<(Rect, HitKind)> {
    let Some(m) = self.menu.clone() else {
      return Vec::new();
    };
    let (g, d) = (self.geo, self.dpi);
    let px = (14.0 * d).round() as i32;
    let (item_h, pad, text_x) = (MENU_ITEM_H * d, MENU_PAD * d, 44.0 * d);
    let widest = m
      .items
      .iter()
      .map(|a| self.text_w(a.label(), px, 400))
      .fold(0.0_f32, f32::max);
    let mw = (widest + text_x + 18.0 * d).max(200.0 * d).min(t.2 - 16.0 * d);
    let mh = self.menu_h();
    let x = (m.x - t.0).min(t.2 - mw - 8.0 * d).max(8.0 * d);
    let y = m.y.min(t.3 - mh - 8.0 * d).max(g.h + 4.0 * d);
    let r: Rect = (x, y, mw, mh);
    if let Some(gp) = self.glass_circle(body, r) {
      let _ = gp.set_radius(14.0 * d);
      self.circles.push(gp);
    }
    let mut hits = Vec::new();
    for (i, act) in m.items.iter().enumerate() {
      let iy = y + pad + i as f32 * item_h;
      let ir: Rect = (x + 6.0 * d, iy, mw - 12.0 * d, item_h);
      if m.sel == Some(i) {
        self.rect(
          body,
          ir,
          8.0 * d,
          Color {
            A: 46,
            R: fg[0],
            G: fg[1],
            B: fg[2],
          },
        );
      }
      self.glyph(
        body,
        act.glyph(),
        CenteredPosition {
          cx: x + 24.0 * d,
          cy: iy + item_h / 2.0,
        },
        15.0 * d,
        ColorOpacity { rgb: fg, op: 0.9 },
      );
      self.text(
        body,
        act.label(),
        TextPosition {
          x: x + text_x,
          cy: iy + item_h / 2.0,
          max_w: mw - text_x - 8.0 * d,
        },
        TextStyle { px, weight: 400 },
        ColorOpacity { rgb: fg, op: 1.0 },
      );
      hits.push((ir, HitKind::Menu(i)));
    }
    // Last, so the entries (which lie inside it) are found first.
    hits.push((r, HitKind::MenuBg));
    hits
  }
}
