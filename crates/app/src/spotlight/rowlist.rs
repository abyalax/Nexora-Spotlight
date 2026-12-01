use super::action_glyph;
use super::*;

impl Spot {
  #[allow(clippy::too_many_arguments)]
  pub(super) fn draw_rows(&mut self, area: &ContainerVisual, w: f32, top: f32, row_h: f32, bottom: f32, fg: [u8; 3]) {
    let d = self.dpi;
    if self.rows.is_empty() {
      if self.mode != Mode::Search {
        let msg = match self.mode {
          Mode::Clipboard => "Nothing copied in the last 8 hours.",
          Mode::Actions => "No actions yet. Automation will appear here.",
          _ => "No results",
        };
        let hint = if self.mode == Mode::Files && self.query.trim().chars().count() < 2 {
          "Type to search files."
        } else {
          msg
        };
        self.text(
          area,
          hint,
          crate::spotlight::canvas::TextPosition {
            x: 26.0 * d,
            cy: top + row_h / 2.0,
            max_w: w - 40.0 * d,
          },
          crate::spotlight::canvas::TextStyle {
            px: (15.0 * d).round() as i32,
            weight: 400,
          },
          crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.6 },
        );
      }
      return;
    }
    let first = self.scroll.min(self.rows.len().saturating_sub(1));
    let headers = self.headers.clone();
    let mut ry = top + 4.0 * d;
    for i in first..self.rows.len() {
      if ry > bottom {
        break;
      }
      if let Some((_, title)) = headers.iter().find(|(at, _)| *at == i) {
        self.text(
          area,
          title,
          crate::spotlight::canvas::TextPosition {
            x: 20.0 * d,
            cy: ry + 15.0 * d,
            max_w: w * 0.6,
          },
          crate::spotlight::canvas::TextStyle {
            px: (13.0 * d).round() as i32,
            weight: 600,
          },
          crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.6 },
        );
        ry += 30.0 * d;
      }
      let row = self.rows[i].clone();
      let sel_c;
      let area = if i == self.sel {
        sel_c = self.sel_box(
          area,
          &row,
          Vector3 {
            X: w / 2.0,
            Y: ry + row_h / 2.0,
            Z: 0.0,
          },
          w / 2.0 - 8.0 * d,
          8.0 * d,
        );
        &sel_c
      } else {
        area
      };
      if i == self.sel {
        self.rect(
          area,
          (8.0 * d, ry, w - 16.0 * d, row_h - 2.0 * d),
          12.0 * d,
          Color {
            A: 28,
            R: fg[0],
            G: fg[1],
            B: fg[2],
          },
        );
      }
      let ic = 32.0 * d;
      let (icx, icy) = (22.0 * d + ic / 2.0, ry + (row_h - 2.0 * d) / 2.0);
      match &row.kind {
        RKind::App | RKind::File | RKind::Icon => {
          if let Some(s) = self.icon_surface(&row.path, (ic * 2.0) as i32) {
            self.sprite(
              area,
              &s,
              crate::spotlight::canvas::SpriteRect {
                x: icx - ic / 2.0,
                y: icy - ic / 2.0,
                w: ic,
                h: ic,
              },
              1.0,
            );
          }
        }
        RKind::IconReset => {
          self.rect(
            area,
            (icx - ic / 2.0, icy - ic / 2.0, ic, ic),
            8.0 * d,
            Color {
              A: 60,
              R: fg[0],
              G: fg[1],
              B: fg[2],
            },
          );
          self.glyph(
            area,
            "\u{E7A7}",
            crate::spotlight::canvas::CenteredPosition { cx: icx, cy: icy },
            17.0 * d,
            crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.9 },
          );
        }
        RKind::Calc => {
          self.rect(
            area,
            (icx - ic / 2.0, icy - ic / 2.0, ic, ic),
            8.0 * d,
            Color {
              A: 255,
              R: 255,
              G: 149,
              B: 0,
            },
          );
          self.glyph(
            area,
            "\u{E8EF}",
            crate::spotlight::canvas::CenteredPosition { cx: icx, cy: icy },
            17.0 * d,
            crate::spotlight::canvas::ColorOpacity {
              rgb: [255, 255, 255],
              op: 1.0,
            },
          );
        }
        RKind::Web => {
          self.rect(
            area,
            (icx - ic / 2.0, icy - ic / 2.0, ic, ic),
            8.0 * d,
            crate::prefs::accent_c(255),
          );
          self.glyph(
            area,
            "\u{E774}",
            crate::spotlight::canvas::CenteredPosition { cx: icx, cy: icy },
            17.0 * d,
            crate::spotlight::canvas::ColorOpacity {
              rgb: [255, 255, 255],
              op: 1.0,
            },
          );
        }
        RKind::System => {
          let g = system_items::ITEMS
            .iter()
            .find(|i| i.target == row.path)
            .map(|i| i.glyph)
            .unwrap_or("\u{E713}");
          self.rect(
            area,
            (icx - ic / 2.0, icy - ic / 2.0, ic, ic),
            8.0 * d,
            Color {
              A: 255,
              R: 88,
              G: 96,
              B: 110,
            },
          );
          self.glyph(
            area,
            g,
            crate::spotlight::canvas::CenteredPosition { cx: icx, cy: icy },
            17.0 * d,
            crate::spotlight::canvas::ColorOpacity {
              rgb: [255, 255, 255],
              op: 1.0,
            },
          );
        }
        RKind::Action(_) => {
          let (g, col) = action_glyph(&row.path);
          self.rect(
            area,
            (icx - ic / 2.0, icy - ic / 2.0, ic, ic),
            8.0 * d,
            Color {
              A: 255,
              R: col[0],
              G: col[1],
              B: col[2],
            },
          );
          self.glyph(
            area,
            g,
            crate::spotlight::canvas::CenteredPosition { cx: icx, cy: icy },
            17.0 * d,
            crate::spotlight::canvas::ColorOpacity {
              rgb: [255, 255, 255],
              op: 1.0,
            },
          );
        }
        RKind::Clip => {
          self.rect(
            area,
            (icx - ic * 0.36, icy - ic / 2.0, ic * 0.72, ic),
            4.0 * d,
            Color {
              A: 240,
              R: 250,
              G: 250,
              B: 252,
            },
          );
          self.glyph(
            area,
            "\u{E8A5}",
            crate::spotlight::canvas::CenteredPosition { cx: icx, cy: icy },
            14.0 * d,
            crate::spotlight::canvas::ColorOpacity {
              rgb: [120, 120, 128],
              op: 1.0,
            },
          );
        }
      }
      let tx = 22.0 * d + ic + 14.0 * d;
      let max_w = w
        - tx
        - if matches!(row.kind, RKind::Clip) {
          64.0 * d
        } else {
          150.0 * d
        };
      self.text(
        area,
        &row.title,
        crate::spotlight::canvas::TextPosition {
          x: tx,
          cy: icy - 9.0 * d,
          max_w,
        },
        crate::spotlight::canvas::TextStyle {
          px: (15.0 * d).round() as i32,
          weight: 400,
        },
        crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 1.0 },
      );
      if !row.sub.is_empty() {
        self.text(
          area,
          &row.sub,
          crate::spotlight::canvas::TextPosition {
            x: tx,
            cy: icy + 11.0 * d,
            max_w,
          },
          crate::spotlight::canvas::TextStyle {
            px: (12.0 * d).round() as i32,
            weight: 400,
          },
          crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.55 },
        );
      }
      if let RKind::Action(ai) = row.kind {
        let key = model::key_of(&ACTIONS[ai], &self.quick).to_string();
        let editing = self.editing == Some(ai);
        let label = if editing {
          self.edit_buf.clone()
        } else if key.is_empty() {
          "Add quick keys".to_string()
        } else {
          key
        };
        let cpx = (12.0 * d).round() as i32;
        // While editing, the chip is a real input: the text is followed by the blinking caret, not a typed "|".
        let caret_w = (1.0 * d).round().max(1.0);
        let text_w = if label.is_empty() { 0.0 } else { self.text_w(&label, cpx, 500) };
        let cw = text_w + 18.0 * d + if editing { caret_w + 3.0 * d } else { 0.0 };
        let r: Rect = (w - cw - 24.0 * d, icy - 11.0 * d, cw, 22.0 * d);
        self.rect(
          area,
          r,
          6.0 * d,
          Color {
            A: if editing { 80 } else { 36 },
            R: fg[0],
            G: fg[1],
            B: fg[2],
          },
        );
        self.text(
          area,
          &label,
          crate::spotlight::canvas::TextPosition {
            x: r.0 + 9.0 * d,
            cy: icy,
            max_w: cw,
          },
          crate::spotlight::canvas::TextStyle { px: cpx, weight: 500 },
          crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.75 },
        );
        if editing {
          self.caret(area, r.0 + 9.0 * d + text_w - 2.0 * d, icy, (cpx as f32 * 1.3).round(), caret_w, fg);
        }
      }
      if matches!(row.kind, RKind::Clip) {
        let r: Rect = (w - 48.0 * d, icy - 13.0 * d, 26.0 * d, 26.0 * d);
        self.rect(
          area,
          r,
          13.0 * d,
          Color {
            A: 30,
            R: fg[0],
            G: fg[1],
            B: fg[2],
          },
        );
        self.glyph(
          area,
          "\u{E8C8}",
          crate::spotlight::canvas::CenteredPosition {
            cx: r.0 + 13.0 * d,
            cy: icy,
          },
          12.0 * d,
          crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.8 },
        );
        self.hits.push((r, HitKind::CopyRow(i)));
      }
      self.hits.push(((0.0, ry, w, row_h), HitKind::Row(i)));
      ry += row_h;
    }
  }
}
