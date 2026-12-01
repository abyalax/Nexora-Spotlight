use super::*;

impl Spot {
  #[allow(clippy::too_many_arguments)]
  pub(super) fn draw_sections(&mut self, area: &ContainerVisual, w: f32, top: f32, ph: f32, fg: [u8; 3]) {
    let d = self.dpi;
    let cw = (w - 32.0 * d) / COLS as f32;
    // Icons grow with the panel (like macOS Launchpad) instead of staying a fixed size.
    let icon = self.icon_size(cw, 52.0, 88.0);
    let ch = icon + 42.0 * d;
    let hh = 34.0 * d;
    self.view = (top, ph);
    self.cell_y.clear();
    if self.rows.is_empty() {
      self.text(
        area,
        "No apps found",
        crate::spotlight::canvas::TextPosition {
          x: 24.0 * d,
          cy: top + 40.0 * d,
          max_w: w - 40.0 * d,
        },
        crate::spotlight::canvas::TextStyle {
          px: (15.0 * d).round() as i32,
          weight: 400,
        },
        crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.6 },
      );
      self.content_h = 0.0;
      return;
    }
    let vis = |y0: f32, h: f32| y0 + h > top && y0 < ph;
    let mut y = top + 4.0 * d - self.pscroll;
    let secs = self.sections.clone();
    for (si, (title, range)) in secs.iter().enumerate() {
      let expanded = self.expanded.get(si).copied().unwrap_or(false);
      let total = range.len();
      let shown = if expanded { total } else { total.min(COLS) };
      if vis(y, hh) {
        self.text(
          area,
          title,
          crate::spotlight::canvas::TextPosition {
            x: 18.0 * d,
            cy: y + hh / 2.0,
            max_w: w * 0.6,
          },
          crate::spotlight::canvas::TextStyle {
            px: (13.0 * d).round() as i32,
            weight: 600,
          },
          crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.62 },
        );
        if total > COLS {
          let label = if expanded { "Show Less" } else { "Show More" };
          let lpx = (12.5 * d).round() as i32;
          let lw = self.text_w(label, lpx, 500);
          let r: Rect = (w - lw - 24.0 * d, y + 4.0 * d, lw + 8.0 * d, hh - 8.0 * d);
          self.text(
            area,
            label,
            crate::spotlight::canvas::TextPosition {
              x: r.0 + 4.0 * d,
              cy: y + hh / 2.0,
              max_w: lw + 4.0 * d,
            },
            crate::spotlight::canvas::TextStyle { px: lpx, weight: 500 },
            crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.55 },
          );
          self.hits.push((r, HitKind::ShowMore(si)));
        }
      }
      y += hh;
      for k in 0..shown {
        let idx = range.start + k;
        let (r, c) = (k / COLS, k % COLS);
        let cx = 16.0 * d + c as f32 * cw + cw / 2.0;
        let y0 = y + r as f32 * ch;
        self.cell_y.push((idx, y0 + self.pscroll, ch));
        if !vis(y0, ch) {
          continue;
        }
        let row = self.rows[idx].clone();
        let sel_c;
        let area = if idx == self.sel {
          sel_c = self.sel_box(
            area,
            &row,
            Vector3 {
              X: cx,
              Y: y0 + ch / 2.0,
              Z: 0.0,
            },
            cw / 2.0,
            12.0 * d,
          );
          &sel_c
        } else {
          area
        };
        if idx == self.sel {
          self.rect(
            area,
            (cx - cw / 2.0 + 4.0 * d, y0, cw - 8.0 * d, ch - 4.0 * d),
            14.0 * d,
            Color {
              A: 26,
              R: fg[0],
              G: fg[1],
              B: fg[2],
            },
          );
        }
        let iy = y0 + 6.0 * d;
        let center = Vector3 {
          X: cx,
          Y: iy + icon / 2.0,
          Z: 0.0,
        };
        let icon_area = if idx == self.sel {
          self.icon_box(area, &row, center)
        } else {
          area.clone()
        };
        match self.icon_surface(&row.path, (icon * 1.6) as i32) {
          Some(s) => {
            self.sprite(
              &icon_area,
              &s,
              crate::spotlight::canvas::SpriteRect {
                x: cx - icon / 2.0,
                y: iy,
                w: icon,
                h: icon,
              },
              1.0,
            );
          }
          _ => self.icon_fallback(
            &icon_area,
            &row.title,
            cx - icon / 2.0,
            iy,
            icon,
            fg,
          ),
        }
        let lpx = (12.0 * d).round() as i32;
        let lw = self.text_w(&row.title, lpx, 400).min(cw - 10.0 * d);
        self.text(
          area,
          &row.title,
          crate::spotlight::canvas::TextPosition {
            x: cx - lw / 2.0,
            cy: iy + icon + 13.0 * d,
            max_w: cw - 10.0 * d,
          },
          crate::spotlight::canvas::TextStyle { px: lpx, weight: 400 },
          crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.92 },
        );
        self.hits.push(((cx - cw / 2.0, y0, cw, ch), HitKind::Cell(idx)));
      }
      y += shown.div_ceil(COLS) as f32 * ch + 6.0 * d;
      if si + 1 < secs.len() && vis(y, 1.0) {
        self.rect(
          area,
          (16.0 * d, y, w - 32.0 * d, 1.0),
          0.0,
          Color {
            A: 26,
            R: fg[0],
            G: fg[1],
            B: fg[2],
          },
        );
      }
      y += 8.0 * d;
    }
    self.content_h = y + self.pscroll - top;
  }

  pub(super) fn cell_h(&self) -> f32 {
    112.0 * self.dpi
  }

  pub(super) fn draw_grid(&mut self, content: &ContainerVisual, w: f32, top: f32, fg: [u8; 3]) {
    let d = self.dpi;
    let (cw, ch) = ((w - 40.0 * d) / COLS as f32, self.cell_h());
    let icon = self.icon_size(cw, 52.0, 72.0);
    let per = COLS * GRID_ROWS;
    let start = self.scroll * COLS;
    let n = self.rows.len();
    if n == 0 {
      self.text(
        content,
        "No apps found",
        crate::spotlight::canvas::TextPosition {
          x: w / 2.0 - 60.0 * d,
          cy: top + 60.0 * d,
          max_w: w,
        },
        crate::spotlight::canvas::TextStyle {
          px: (15.0 * d).round() as i32,
          weight: 400,
        },
        crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.6 },
      );
      return;
    }
    for i in 0..per {
      let idx = start + i;
      if idx >= n {
        break;
      }
      let (r, c) = (i / COLS, i % COLS);
      let cx = 20.0 * d + c as f32 * cw + cw / 2.0;
      let cy0 = top + 6.0 * d + r as f32 * ch;
      let row = self.rows[idx].clone();
      let sel_c;
      let content = if idx == self.sel {
        sel_c = self.sel_box(
          content,
          &row,
          Vector3 {
            X: cx,
            Y: cy0 + ch / 2.0,
            Z: 0.0,
          },
          cw / 2.0,
          16.0 * d,
        );
        &sel_c
      } else {
        content
      };
      if idx == self.sel {
        self.rect(
          content,
          (cx - cw / 2.0 + 4.0 * d, cy0, cw - 8.0 * d, ch - 4.0 * d),
          14.0 * d,
          Color {
            A: 26,
            R: fg[0],
            G: fg[1],
            B: fg[2],
          },
        );
      }
      let center = Vector3 {
        X: cx,
        Y: cy0 + 8.0 * d + icon / 2.0,
        Z: 0.0,
      };
      let icon_area = if idx == self.sel {
        self.icon_box(content, &row, center)
      } else {
        content.clone()
      };
      match self.icon_surface(&row.path, (icon * 1.6) as i32) {
        Some(s) => {
          self.sprite(
            &icon_area,
            &s,
            crate::spotlight::canvas::SpriteRect {
              x: cx - icon / 2.0,
              y: cy0 + 8.0 * d,
              w: icon,
              h: icon,
            },
            1.0,
          );
        }
        _ => self.icon_fallback(
          &icon_area,
          &row.title,
          cx - icon / 2.0,
          cy0 + 8.0 * d,
          icon,
          fg,
        ),
      }
      let lw = self
        .text_w(&row.title, (13.0 * d).round() as i32, 400)
        .min(cw - 10.0 * d);
      self.text(
        content,
        &row.title,
        crate::spotlight::canvas::TextPosition {
          x: cx - lw / 2.0,
          cy: cy0 + 8.0 * d + icon + 14.0 * d,
          max_w: cw - 10.0 * d,
        },
        crate::spotlight::canvas::TextStyle {
          px: (13.0 * d).round() as i32,
          weight: 400,
        },
        crate::spotlight::canvas::ColorOpacity { rgb: fg, op: 0.95 },
      );
      self.hits.push(((cx - cw / 2.0, cy0, cw, ch), HitKind::Cell(idx)));
    }
  }

  /// Icon edge in pixels for a cell `cw` wide: about 56% of the cell, kept between `min` and `max` (both in dp).
  fn icon_size(&self, cw: f32, min: f32, max: f32) -> f32 {
    (cw * 0.56).clamp(min * self.dpi, max * self.dpi)
  }

  /// Container that magnifies only the icon of the selected cell, like the Dock; the label stays put.
  fn icon_box(&mut self, parent: &ContainerVisual, row: &Row, center: Vector3) -> ContainerVisual {
    let Ok(c) = self.comp.CreateContainerVisual() else {
      return parent.clone();
    };
    let _ = parent.Children().and_then(|k| k.InsertAtTop(&c));
    let key = format!("{}|{}", row.title, row.path);
    if self.icon_popped.as_deref() == Some(key.as_str()) {
      let _ = c.SetCenterPoint(center);
      let _ = c.SetScale(Vector3 {
        X: motion::HOVER_ICON,
        Y: motion::HOVER_ICON,
        Z: 1.0,
      });
    } else {
      let _ = motion::hover_pop(&self.comp, &c, center, motion::HOVER_ICON);
      self.icon_popped = Some(key);
    }
    c
  }

  pub(super) fn sel_box(
    &mut self,
    parent: &ContainerVisual,
    row: &Row,
    center: Vector3,
    half: f32,
    room: f32,
  ) -> ContainerVisual {
    let k = motion::fit_pop(motion::HOVER_ROW, half, room);
    let Ok(c) = self.comp.CreateContainerVisual() else {
      return parent.clone();
    };
    let _ = parent.Children().and_then(|k| k.InsertAtTop(&c));
    let key = format!("{}|{}", row.title, row.path);
    if self.popped.as_deref() == Some(key.as_str()) {
      let _ = c.SetCenterPoint(center);
      let _ = c.SetScale(Vector3 { X: k, Y: k, Z: 1.0 });
    } else {
      let _ = motion::hover_pop(&self.comp, &c, center, k);
      self.popped = Some(key);
    }
    c
  }
}
