//! Display font choice and global scale (GEN-11, GEN-12).
//!
//! The file stores an index into [`NAMES`] (`display_font`). Text rendering asks [`resolve`] for a family that is
//! really available, so a missing font never leaves the UI without text.

/// Option names as stored in `settings.cfg` (must match the `display_font` registry row).
pub const NAMES: [&str; 5] = ["segoe_ui", "arial", "inter", "roboto", "system_ui"];

/// Family used when nothing else is available. Ships with every supported Windows version.
pub const LAST_RESORT: &str = "Segoe UI";

/// Fonts that Spotlight ships in `assets/fonts`, so they never need to be installed.
pub const BUNDLED: [&str; 1] = ["Inter"];

/// Family name for a stored choice. An unknown index selects the first option.
pub fn family(index: u8) -> &'static str {
  match index {
    1 => "Arial",
    2 => "Inter",
    3 => "Roboto",
    _ => LAST_RESORT,
  }
}

/// Family to draw with. `is_installed` answers for system fonts; bundled fonts are always available.
/// Order: the choice, then Segoe UI, then Arial, then [`LAST_RESORT`].
pub fn resolve(index: u8, is_installed: impl Fn(&str) -> bool) -> &'static str {
  let ok = |f: &str| BUNDLED.contains(&f) || is_installed(f);
  [family(index), "Segoe UI", "Arial"]
    .into_iter()
    .find(|f| ok(f))
    .unwrap_or(LAST_RESORT)
}

/// Text scale: UI scale (percent, 50–200) times font scale (percent, 75–150), as a factor clamped to 0.5–3.0.
pub fn text_scale(ui_scale_pct: u8, font_scale_pct: u16) -> f32 {
  let f = (ui_scale_pct as f32 / 100.0) * (font_scale_pct as f32 / 100.0);
  f.clamp(0.5, 3.0)
}

/// Text is drawn `SUPERSAMPLE` times larger on a canvas `SUPERSAMPLE` times larger, then box-filtered down.
pub const SUPERSAMPLE: usize = 3;

/// Pixel height of a style after the text scale. Never below 1.
pub fn scaled_px(px: i32, scale: f32) -> i32 {
  ((px as f32 * scale).round() as i32).max(1)
}

/// Output size in pixels for an extent measured on the supersampled canvas (rounded up).
pub fn from_supersampled(extent: i32) -> i32 {
  let s = SUPERSAMPLE as i32;
  (extent.max(0) + s - 1) / s
}

/// Box-filters a supersampled BGRA canvas into a `w x h` coverage bitmap (every channel holds the coverage).
///
/// The canvas must be exactly `w * SUPERSAMPLE` by `h * SUPERSAMPLE` pixels. Any other size returns `None`,
/// because reading it with the wrong stride is what shears and clips the text.
pub fn downsample_alpha(big: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
  let s = SUPERSAMPLE;
  let big_w = w * s;
  if w == 0 || h == 0 || big.len() != big_w * h * s * 4 {
    return None;
  }
  let mut out = vec![0u8; w * h * 4];
  for y in 0..h {
    for x in 0..w {
      let mut sum = 0u32;
      for dy in 0..s {
        let row = ((y * s + dy) * big_w + x * s) * 4;
        for dx in 0..s {
          sum += big[row + dx * 4 + 3] as u32;
        }
      }
      let a = (sum / (s * s) as u32) as u8;
      out[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[a, a, a, a]);
    }
  }
  Some(out)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn family_matches_each_stored_option() {
    let f: Vec<_> = (0..5).map(family).collect();
    assert_eq!(f, ["Segoe UI", "Arial", "Inter", "Roboto", "Segoe UI"]);
    assert_eq!(family(200), "Segoe UI");
  }

  #[test]
  fn installed_choice_is_used() {
    assert_eq!(resolve(3, |f| f == "Roboto"), "Roboto");
  }

  #[test]
  fn missing_choice_falls_back_to_segoe_then_arial() {
    assert_eq!(resolve(3, |f| f == "Segoe UI"), "Segoe UI");
    assert_eq!(resolve(3, |f| f == "Arial"), "Arial");
    assert_eq!(
      resolve(1, |_| false),
      LAST_RESORT,
      "nothing installed still yields a family"
    );
  }

  #[test]
  fn bundled_font_needs_no_install() {
    assert_eq!(resolve(2, |_| false), "Inter");
  }

  #[test]
  fn text_scale_multiplies_and_clamps() {
    assert_eq!(text_scale(100, 100), 1.0);
    assert!((text_scale(125, 120) - 1.5).abs() < 1e-6);
    assert_eq!(text_scale(200, 150), 3.0);
    assert_eq!(text_scale(0, 0), 0.5);
  }

  /// Builds a BGRA canvas of `w x h` pixels whose coverage comes from `f(x, y)`.
  fn canvas(w: usize, h: usize, f: impl Fn(usize, usize) -> u8) -> Vec<u8> {
    let mut v = Vec::with_capacity(w * h * 4);
    for y in 0..h {
      for x in 0..w {
        v.extend_from_slice(&[0, 0, 0, f(x, y)]);
      }
    }
    v
  }

  #[test]
  fn downsample_keeps_position_and_size() {
    // 4x2 output; only the right-most output column is fully covered.
    let big = canvas(4 * SUPERSAMPLE, 2 * SUPERSAMPLE, |x, _| {
      if x >= 3 * SUPERSAMPLE { 255 } else { 0 }
    });
    let out = downsample_alpha(&big, 4, 2).unwrap();
    assert_eq!(out.len(), 4 * 2 * 4);
    for y in 0..2 {
      for x in 0..4 {
        let px = &out[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        let want = if x == 3 { 255 } else { 0 };
        assert_eq!(px, [want; 4], "pixel ({x},{y})");
      }
    }
  }

  #[test]
  fn downsample_averages_partial_coverage() {
    // One of nine samples is covered: 255 / 9 = 28.
    let big = canvas(SUPERSAMPLE, SUPERSAMPLE, |x, y| if x == 0 && y == 0 { 255 } else { 0 });
    assert_eq!(downsample_alpha(&big, 1, 1).unwrap(), [28; 4]);
  }

  #[test]
  fn downsample_reaches_the_whole_canvas() {
    // Regression: a canvas that was not `SUPERSAMPLE` times larger left the right two thirds empty.
    let big = canvas(6 * SUPERSAMPLE, 2 * SUPERSAMPLE, |_, _| 255);
    let out = downsample_alpha(&big, 6, 2).unwrap();
    assert!(out.as_chunks::<4>().0.iter().all(|p| *p == [255; 4]));
  }

  #[test]
  fn downsample_rejects_a_canvas_of_the_wrong_size() {
    let small = canvas(6, 2, |_, _| 255);
    assert!(downsample_alpha(&small, 6, 2).is_none(), "canvas is not supersampled");
    assert!(downsample_alpha(&[], 0, 0).is_none());
  }

  #[test]
  fn scaled_px_rounds_and_never_reaches_zero() {
    assert_eq!(scaled_px(13, 1.0), 13);
    assert_eq!(scaled_px(13, 1.5), 20);
    assert_eq!(scaled_px(13, 0.5), 7);
    assert_eq!(scaled_px(1, 0.5), 1);
    assert_eq!(scaled_px(0, 1.0), 1);
  }

  #[test]
  fn measured_extent_rounds_up_without_applying_the_scale_twice() {
    assert_eq!(from_supersampled(30), 10);
    assert_eq!(from_supersampled(31), 11);
    assert_eq!(from_supersampled(0), 0);
    assert_eq!(from_supersampled(-4), 0);
    // A 13 px label at 150% is measured at 20 * 3 px per em; the result must stay in scaled pixels.
    assert_eq!(from_supersampled(scaled_px(13, 1.5) * SUPERSAMPLE as i32), 20);
  }
}
