use super::{recolor, tail_chars};
use super::*;

#[derive(Clone, Copy)]
pub struct TextStyle {
  pub px: i32,
  pub weight: i32,
}

#[derive(Clone, Copy)]
pub struct TextPosition {
  pub x: f32,
  pub cy: f32,
  pub max_w: f32,
}

#[derive(Clone, Copy)]
pub struct ColorOpacity {
  pub rgb: [u8; 3],
  pub op: f32,
}

#[derive(Clone, Copy)]
pub struct SpriteRect {
  pub x: f32,
  pub y: f32,
  pub w: f32,
  pub h: f32,
}

#[derive(Clone, Copy)]
pub struct CenteredPosition {
  pub cx: f32,
  pub cy: f32,
}

impl Spot {
  pub(super) fn text(
    &mut self,
    parent: &ContainerVisual,
    s: &str,
    pos: TextPosition,
    style: TextStyle,
    color: ColorOpacity,
  ) -> f32 {
    if s.is_empty() {
      return 0.0;
    }
    let key = format!("{}|{}|{:?}|{}|{s}", style.px, style.weight, color.rgb, pos.max_w as i32);
    let hit = self.text_cache.get(&key).cloned();
    let (surf, w, h) = match hit {
      Some(v) => v,
      None => {
        let st = Style { px: style.px, weight: style.weight };
        let (tw, th) = measure(s, &st);
        let tw = (tw + 2).min(pos.max_w as i32).max(2);
        let Some(bmp) = render(s, &st, tw, th) else {
          return 0.0;
        };
        let Ok(sf) = self.gfx.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, color.rgb)) else {
          return 0.0;
        };
        if self.text_cache.len() > 300 {
          self.text_cache.clear();
        }
        let v = (sf, tw, th);
        self.text_cache.insert(key, v.clone());
        v
      }
    };
    self.sprite(
      parent,
      &surf,
      SpriteRect {
        x: pos.x,
        y: pos.cy - h as f32 / 2.0,
        w: w as f32,
        h: h as f32,
      },
      color.op,
    );
    w as f32
  }

  pub(super) fn text_w(&self, s: &str, px: i32, weight: i32) -> f32 {
    measure(s, &Style { px, weight }).0 as f32 + 2.0
  }

  /// Longest tail of `s` that fits in `max_w` (at least one character) and its width. Long input is drawn from its
  /// end, so the newest characters and the caret stay visible and no oversized text surface is ever built.
  pub(super) fn fit_tail<'a>(&self, s: &'a str, px: i32, weight: i32, max_w: f32) -> (&'a str, f32) {
    let n = s.chars().count();
    let (mut lo, mut hi) = (1usize.min(n), n);
    while lo < hi {
      let mid = (lo + hi).div_ceil(2);
      if self.text_w(super::tail_chars(s, mid), px, weight) <= max_w {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    let tail = if lo == 0 { "" } else { super::tail_chars(s, lo) };
    (tail, self.text_w(tail, px, weight))
  }

  pub(super) fn sprite(
    &self,
    parent: &ContainerVisual,
    s: &CompositionDrawingSurface,
    rect: SpriteRect,
    op: f32,
  ) {
    let go = || -> windows_core::Result<()> {
      let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
      b.SetStretch(CompositionStretch::Uniform)?;
      let v = self.comp.CreateSpriteVisual()?;
      v.SetBrush(&b)?;
      v.SetSize(Vector2 { X: rect.w, Y: rect.h })?;
      v.SetOffset(Vector3 { X: rect.x, Y: rect.y, Z: 0.0 })?;
      v.SetOpacity(op)?;
      parent.Children()?.InsertAtTop(&v)
    };
    let _ = go();
  }

  pub(super) fn rect(&self, parent: &ContainerVisual, r: Rect, radius: f32, c: Color) {
    let go = || -> windows_core::Result<()> {
      let v = self.comp.CreateSpriteVisual()?;
      v.SetSize(Vector2 { X: r.2, Y: r.3 })?;
      v.SetOffset(Vector3 { X: r.0, Y: r.1, Z: 0.0 })?;
      v.SetBrush(&self.comp.CreateColorBrushWithColor(c)?)?;
      if radius > 0.0 {
        let g = self.comp.CreateRoundedRectangleGeometry()?;
        g.SetSize(Vector2 { X: r.2, Y: r.3 })?;
        g.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
        let clip = self.comp.CreateGeometricClip()?;
        clip.SetGeometry(&g)?;
        v.SetClip(&clip)?;
      }
      parent.Children()?.InsertAtTop(&v)
    };
    let _ = go();
  }

  pub(super) fn icon_surface(&mut self, path: &str, px: i32) -> Option<CompositionDrawingSurface> {
    const MAX_MISSES: u8 = 3;
    let key = format!("{px}|{path}");
    if let Some(Some(s)) = self.icon_cache.get(&key) {
      return Some(s.clone());
    }
    // A failed load is retried a few times (the shell can fail while it is still warming up) before giving up,
    // instead of being cached as "no icon" forever.
    if self.icon_misses.get(&key).copied().unwrap_or(0) >= MAX_MISSES {
      return None;
    }
    let plates = prefs::get().icon_plates;
    if let Some(img) = path.strip_prefix(RAW_PREFIX) {
      // Icon picker preview: the image itself, no plate and no styling.
      let s = icons::load_image(img, px).and_then(|b| self.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok());
      match &s {
        Some(_) => {
          self.icon_cache.insert(key, s.clone());
        }
        None => *self.icon_misses.entry(key).or_insert(0) += 1,
      }
      return s;
    }
    let s = icons::load(path, px).and_then(|mut b| {
      if !icons::is_themed(path) {
        if plates {
          // Wide or tall icons are centered on a square first, so every app ends up on the same macOS-style plate.
          let (square, n) = spotlight_core::iconplate::pad_square(&b.bgra, b.w, b.h);
          (b.bgra, b.w, b.h) = (spotlight_core::iconplate::plate(&square, n), n, n);
        }
        let p = prefs::get();
        b.bgra = spotlight_core::iconplate::style_icon_v(&b.bgra, p.icon_style, p.icon_tint, prefs::icon_dark());
      }
      self.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok()
    });
    if self.icon_cache.len() > 200 {
      self.icon_cache.clear();
      self.icon_misses.clear();
    }
    match &s {
      Some(_) => {
        self.icon_cache.insert(key, s.clone());
      }
      None => *self.icon_misses.entry(key).or_insert(0) += 1,
    }
    s
  }

  /// Placeholder for an app whose icon could not be loaded: a rounded plate with the first letter of its name.
  pub(super) fn icon_fallback(
    &mut self,
    parent: &ContainerVisual,
    title: &str,
    x: f32,
    y: f32,
    size: f32,
    fg: [u8; 3],
  ) {
    self.rect(
      parent,
      (x, y, size, size),
      size * 0.23,
      Color {
        A: 60,
        R: fg[0],
        G: fg[1],
        B: fg[2],
      },
    );
    let initial: String = title
      .chars()
      .find(|c| c.is_alphanumeric())
      .into_iter()
      .flat_map(|c| c.to_uppercase())
      .collect();
    if !initial.is_empty() {
      let px = (size * 0.45).round() as i32;
      let w = self.text_w(&initial, px, 600);
      self.text(
        parent,
        &initial,
        TextPosition {
          x: x + (size - w) / 2.0,
          cy: y + size / 2.0,
          max_w: size,
        },
        TextStyle { px, weight: 600 },
        ColorOpacity { rgb: fg, op: 0.85 },
      );
    }
  }

  pub(super) fn sym(&mut self, parent: &ContainerVisual, s: Sym, pos: CenteredPosition, size: f32, color: ColorOpacity) {
    let n = size.round().max(8.0) as u32;
    let key = format!("sym|{s:?}|{n}|{:?}", color.rgb);
    let hit = self.text_cache.get(&key).cloned();
    let (surf, w, h) = match hit {
      Some(v) => v,
      None => {
        let data = symbols::render(s, n, color.rgb);
        let Some((cd, cw, ch)) = symbols::crop_ink(&data, n, n) else {
          return;
        };
        let Ok(sf) = self.gfx.surface_from_bgra(cw, ch, &cd) else {
          return;
        };
        let v = (sf, cw as i32, ch as i32);
        self.text_cache.insert(key, v.clone());
        v
      }
    };
    self.sprite(
      parent,
      &surf,
      SpriteRect {
        x: pos.cx - w as f32 / 2.0,
        y: pos.cy - h as f32 / 2.0,
        w: w as f32,
        h: h as f32,
      },
      color.op,
    );
  }

  pub(super) fn glyph(
    &mut self,
    parent: &ContainerVisual,
    g: &str,
    pos: CenteredPosition,
    size: f32,
    color: ColorOpacity,
  ) {
    let px = size.round() as i32;
    let b = (size * 1.6).round() as i32;
    let key = format!("g|{px}|{:?}|{g}", color.rgb);
    let hit = self.text_cache.get(&key).cloned();
    let (surf, w, h) = match hit {
      Some(v) => v,
      None => {
        let Some(bmp) = render_face(g, &Style { px, weight: 400 }, ICON_FACE, b, b) else {
          return;
        };
        let Some((cd, cw, ch)) = symbols::crop_ink(&recolor(&bmp, color.rgb), bmp.w, bmp.h) else {
          return;
        };
        let Ok(sf) = self.gfx.surface_from_bgra(cw, ch, &cd) else {
          return;
        };
        let v = (sf, cw as i32, ch as i32);
        self.text_cache.insert(key, v.clone());
        v
      }
    };
    self.sprite(
      parent,
      &surf,
      SpriteRect {
        x: pos.cx - w as f32 / 2.0,
        y: pos.cy - h as f32 / 2.0,
        w: w as f32,
        h: h as f32,
      },
      color.op,
    );
  }

  pub(super) fn mode_icon(
    &mut self,
    parent: &ContainerVisual,
    m: Mode,
    pos: CenteredPosition,
    size: f32,
    color: ColorOpacity,
  ) {
    match m {
      Mode::Search => self.sym(parent, Sym::Search, pos, size, color),
      Mode::Apps => self.sym(parent, Sym::Grid, pos, size * 0.95, color),
      Mode::Files => self.glyph(parent, "\u{E8B7}", pos, size * 0.95, color),
      Mode::Actions => self.sym(parent, Sym::Windows, pos, size, color),
      Mode::Clipboard => self.glyph(parent, "\u{E77F}", pos, size * 0.95, color),
    }
  }

  pub(super) fn glass_circle(&self, parent: &ContainerVisual, r: Rect) -> Option<GlassPanel> {
    let base = GlassParams::dark((r.2, r.3), r.2 / 2.0);
    let p = GlassPanel::new(&self.comp, parent, prefs::apply(base, &prefs::look())).ok()?;
    let _ = p.set_rect(r.0, r.1, r.2, r.3);
    let _ = p.set_radius(r.2 / 2.0);
    Some(p)
  }

  /// Text caret: a thin bar that stays solid for half a second, then off for half a second, forever. It is built
  /// again with every redraw, so it is solid right after each key press and only starts blinking when typing stops.
  pub(super) fn caret(&self, parent: &ContainerVisual, x: f32, cy: f32, h: f32, w: f32, rgb: [u8; 3]) {
    let go = || -> windows_core::Result<()> {
      let v = self.comp.CreateSpriteVisual()?;
      v.SetSize(Vector2 { X: w, Y: h })?;
      v.SetOffset(Vector3 {
        X: x,
        Y: cy - h / 2.0,
        Z: 0.0,
      })?;
      v.SetBrush(&self.comp.CreateColorBrushWithColor(Color {
        A: 255,
        R: rgb[0],
        G: rgb[1],
        B: rgb[2],
      })?)?;
      let a = self.comp.CreateScalarKeyFrameAnimation()?;
      a.InsertKeyFrame(0.0, 1.0)?;
      a.InsertKeyFrame(0.49, 1.0)?;
      a.InsertKeyFrame(0.5, 0.0)?;
      a.InsertKeyFrame(0.99, 0.0)?;
      a.InsertKeyFrame(1.0, 1.0)?;
      a.SetDuration(windows::Foundation::TimeSpan {
        Duration: 1060 * 10_000,
      })?;
      a.SetIterationBehavior(windows::UI::Composition::AnimationIterationBehavior::Forever)?;
      v.cast::<CompositionObject>()?
        .StartAnimation(&HSTRING::from("Opacity"), &a)?;
      parent.Children()?.InsertAtTop(&v)
    };
    let _ = go();
  }

  /// The end of `s` that can ever be visible in a lane `need` pixels wide when the text is pushed left so that its end
  /// stays in view: just enough characters to fill `need`. Very long input is then drawn from this tail, not as one
  /// huge image.
  pub(super) fn visible_tail(&self, s: &str, px: i32, weight: i32, need: f32) -> String {
    if self.text_w(s, px, weight) <= need {
      return s.to_string();
    }
    let (mut lo, mut hi) = (1usize, s.chars().count());
    while lo < hi {
      let mid = (lo + hi) / 2;
      if self.text_w(tail_chars(s, mid), px, weight) >= need {
        hi = mid;
      } else {
        lo = mid + 1;
      }
    }
    tail_chars(s, lo).to_string()
  }

  /// A text input line: `s` followed by the blinking caret, inside a clipped lane `avail` pixels wide that starts at
  /// `x`. When the text is longer than the lane it slides left, so the newest characters and the caret are always
  /// visible. Returns the width of the drawn text and how far it was pushed left (0 when it fits).
  #[allow(clippy::too_many_arguments)]
  pub(super) fn input_line(
    &mut self,
    parent: &ContainerVisual,
    s: &str,
    x: f32,
    cy: f32,
    lane_h: f32,
    avail: f32,
    px: i32,
    fg: [u8; 3],
  ) -> (f32, f32) {
    let d = self.dpi;
    let (caret_w, caret_h) = ((2.0 * d).round().max(1.0), (px as f32 * 1.3).round());
    let q = self.visible_tail(s, px, 400, avail + 2.0 * px as f32);
    let tw = self.text_w(&q, px, 400);
    // Room kept free right of the caret, so it never sits flush against the clip edge.
    let over = (tw + 1.0 * d + caret_w + 4.0 * d - avail).max(0.0);
    if let Ok(lane) = self.comp.CreateContainerVisual() {
      let _ = lane.SetOffset(Vector3 { X: x, Y: 0.0, Z: 0.0 });
      let _ = lane.SetSize(Vector2 { X: avail, Y: lane_h });
      if let Ok(c) = self.comp.CreateInsetClip() {
        let _ = lane.SetClip(&c);
      }
      let _ = parent.Children().and_then(|k| k.InsertAtTop(&lane));
      self.text(
        &lane,
        &q,
        TextPosition { x: -over, cy, max_w: tw + 64.0 },
        TextStyle { px, weight: 400 },
        ColorOpacity { rgb: fg, op: 1.0 },
      );
      self.caret(&lane, tw - over + 1.0 * d, cy, caret_h, caret_w, fg);
    }
    (tw, over)
  }
}
