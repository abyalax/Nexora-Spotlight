use crate::icons::Bitmap;
use spotlight_core::shared::font::{SUPERSAMPLE, downsample_alpha, from_supersampled, scaled_px};
use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
  ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection,
  CreateFontW, DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
  DrawTextW, FF_DONTCARE, FONT_CHARSET, GetTextExtentPoint32W, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode,
  SetTextColor, TRANSPARENT, VARIABLE_PITCH,
};
use windows::core::HSTRING;

pub const ICON_FACE: &str = "Segoe Fluent Icons";

pub fn text_face() -> &'static str {
  text_face_with_index(0)
}

/// Resolved family for a stored `display_font` index. Each option is resolved once, so changing the font
/// in Settings takes effect without a restart (a single shared cache froze the first index requested).
pub fn text_face_with_index(display_index: u8) -> &'static str {
  use spotlight_core::shared::font::NAMES;
  static FACES: [std::sync::OnceLock<&'static str>; NAMES.len()] = [const { std::sync::OnceLock::new() }; NAMES.len()];
  // An unknown index selects the first option, like `font::family`.
  let slot = if (display_index as usize) < NAMES.len() {
    display_index as usize
  } else {
    0
  };
  FACES[slot].get_or_init(|| {
    let bundled = bundled_inter();
    let face = resolve_display_font(display_index, bundled);
    crate::log::line("font", &format!("selected font: {} (bundled: {})", face, bundled));
    face
  })
}

/// Loads the fonts shipped next to the executable once per process.
fn bundled_inter() -> bool {
  static BUNDLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
  *BUNDLED.get_or_init(load_bundled_fonts)
}

fn resolve_display_font(display_index: u8, bundled_inter: bool) -> &'static str {
  use spotlight_core::shared::font;
  font::resolve(display_index, |f| font_exists(f) || (bundled_inter && f == "Inter"))
}

pub fn pick_face(bundled_inter: bool, segoe_variable: bool) -> &'static str {
  if bundled_inter {
    "Inter"
  } else if segoe_variable {
    "Segoe UI Variable Text"
  } else {
    "Segoe UI"
  }
}

fn load_bundled_fonts() -> bool {
  use windows::Win32::Graphics::Gdi::{AddFontResourceExW, FONT_RESOURCE_CHARACTERISTICS};
  use windows::core::PCWSTR;
  let Ok(exe) = std::env::current_exe() else {
    return false;
  };
  let Some(dir) = exe.parent().map(|d| d.join("fonts")) else {
    return false;
  };
  let Ok(rd) = std::fs::read_dir(dir) else {
    return false;
  };
  let mut inter = false;
  for e in rd.flatten() {
    let p = e.path();
    let ok = p
      .extension()
      .and_then(|x| x.to_str())
      .map(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf"))
      .unwrap_or(false);
    if ok {
      let w: Vec<u16> = p.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
      let added = unsafe { AddFontResourceExW(PCWSTR(w.as_ptr()), FONT_RESOURCE_CHARACTERISTICS(0x10), None) };
      let name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
      // Load all Inter font variants, not just regular
      if added > 0 && (name.starts_with("inter-") || name.starts_with("inter")) {
        inter = true;
        crate::log::line("font", &format!("loaded: {}", name));
      }
    }
  }
  if !inter {
    crate::log::line("font", "no Inter fonts loaded from bundled fonts directory");
  }
  inter
}

fn font_exists(face: &str) -> bool {
  use windows::Win32::Foundation::LPARAM;
  use windows::Win32::Graphics::Gdi::{EnumFontFamiliesExW, LOGFONTW, TEXTMETRICW};
  unsafe extern "system" fn found(_: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, lp: LPARAM) -> i32 {
    unsafe {
      *(lp.0 as *mut bool) = true;
      0
    }
  }
  unsafe {
    let dc = CreateCompatibleDC(None);
    let mut lf = LOGFONTW {
      lfCharSet: FONT_CHARSET(0),
      ..Default::default()
    }; // ANSI_CHARSET to check for Latin font specifically
    for (i, c) in face.encode_utf16().take(31).enumerate() {
      lf.lfFaceName[i] = c;
    }
    let mut hit = false;
    EnumFontFamiliesExW(dc, &lf, Some(found), LPARAM(&mut hit as *mut bool as isize), 0);
    let _ = DeleteDC(dc);
    hit
  }
}

pub struct Style {
  pub px: i32,
  pub weight: i32,
}

fn font(style: &Style, face: &str) -> windows::Win32::Graphics::Gdi::HFONT {
  unsafe {
    CreateFontW(
      -style.px,
      0,
      0,
      0,
      style.weight,
      0,
      0,
      0,
      FONT_CHARSET(0), // ANSI_CHARSET instead of DEFAULT_CHARSET to prevent Chinese font fallback
      OUT_DEFAULT_PRECIS,
      CLIP_DEFAULT_PRECIS,
      ANTIALIASED_QUALITY,
      (VARIABLE_PITCH.0 | FF_DONTCARE.0) as u32,
      &HSTRING::from(face),
    )
  }
}

fn measure_scaled_with_face(text: &str, style: &Style, face: &str, scale: f32) -> (i32, i32) {
  unsafe {
    let dc = CreateCompatibleDC(None);
    let big = Style {
      px: scaled_px(style.px, scale) * SS,
      weight: style.weight,
    };
    let f = font(&big, face);
    let old = SelectObject(dc, HGDIOBJ(f.0));
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &wide, &mut sz);
    SelectObject(dc, old);
    let _ = DeleteObject(HGDIOBJ(f.0));
    let _ = DeleteDC(dc);
    // The font is already scaled, so the extent is in output pixels once the supersampling is divided out.
    (from_supersampled(sz.cx), from_supersampled(sz.cy))
  }
}

pub fn measure(text: &str, style: &Style) -> (i32, i32) {
  measure_scaled_with_face(text, style, text_face(), 1.0)
}

pub fn render(text: &str, style: &Style, w: i32, h: i32) -> Option<Bitmap> {
  render_with_scale(text, style, text_face(), 1.0, w, h)
}

pub fn render_with_font_and_scale(
  text: &str,
  style: &Style,
  display_index: u8,
  scale: f32,
  w: i32,
  h: i32,
) -> Option<Bitmap> {
  render_with_scale(text, style, text_face_with_index(display_index), scale, w, h)
}

pub fn measure_with_font_and_scale(text: &str, style: &Style, display_index: u8, scale: f32) -> (i32, i32) {
  let face = text_face_with_index(display_index);
  measure_scaled_with_face(text, style, face, scale)
}

pub fn render_with_scale(text: &str, style: &Style, face: &str, scale: f32, w: i32, h: i32) -> Option<Bitmap> {
  if w <= 0 || h <= 0 || text.is_empty() {
    return None;
  }
  // `w` x `h` is the output size (as returned by `measure_*`). The canvas is exactly `SS` times larger and the
  // scale only changes the font size, so the glyphs are never cropped, ellipsized or sampled with a wrong stride.
  let big = render_raw(
    text,
    &Style {
      px: scaled_px(style.px, scale) * SS,
      weight: style.weight,
    },
    face,
    w * SS,
    h * SS,
  )?;
  let bgra = downsample_alpha(&big.bgra, w as usize, h as usize)?;
  Some(Bitmap {
    w: w as u32,
    h: h as u32,
    bgra,
  })
}

pub fn render_face(text: &str, style: &Style, face: &str, w: i32, h: i32) -> Option<Bitmap> {
  render_with_scale(text, style, face, 1.0, w, h)
}

const SS: i32 = SUPERSAMPLE as i32;

fn render_raw(text: &str, style: &Style, face: &str, w: i32, h: i32) -> Option<Bitmap> {
  if w <= 0 || h <= 0 || text.is_empty() {
    return None;
  }
  unsafe {
    let dc = CreateCompatibleDC(None);
    let info = BITMAPINFO {
      bmiHeader: BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
      },
      ..Default::default()
    };
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    if bits.is_null() {
      let _ = DeleteDC(dc);
      return None;
    }
    let old_bmp = SelectObject(dc, HGDIOBJ(dib.0));
    let f = font(style, face);
    let old_font = SelectObject(dc, HGDIOBJ(f.0));
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(0x00FF_FFFF));
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut rc = RECT {
      left: 0,
      top: 0,
      right: w,
      bottom: h,
    };
    DrawTextW(
      dc,
      &mut wide,
      &mut rc,
      DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
    let mut out = vec![0u8; src.len()];
    for (s, d) in src.as_chunks::<4>().0.iter().zip(out.as_chunks_mut::<4>().0.iter_mut()) {
      let a = s[0].max(s[1]).max(s[2]);
      d.copy_from_slice(&[a, a, a, a]);
    }
    SelectObject(dc, old_font);
    SelectObject(dc, old_bmp);
    let _ = DeleteObject(HGDIOBJ(f.0));
    let _ = DeleteObject(HGDIOBJ(dib.0));
    let _ = DeleteDC(dc);
    Some(Bitmap {
      w: w as u32,
      h: h as u32,
      bgra: out,
    })
  }
}

#[cfg(test)]
mod tests {
  use super::pick_face;

  #[test]
  fn never_picks_fonts_installed_by_the_user() {
    assert_eq!(pick_face(true, true), "Inter");
    assert_eq!(pick_face(false, true), "Segoe UI Variable Text");
    assert_eq!(pick_face(false, false), "Segoe UI");
    for f in [pick_face(true, false), pick_face(false, true), pick_face(false, false)] {
      assert!(!f.contains("SF Pro"));
    }
  }
}

#[cfg(all(test, windows))]
mod render_tests {
  use super::*;

  const FACE: &str = "Segoe UI";
  const TEXT: &str = "Spotlight";

  /// First and last column that carries any ink.
  fn ink_span(b: &Bitmap) -> Option<(usize, usize)> {
    let w = b.w as usize;
    let cols: Vec<usize> = (0..w)
      .filter(|&x| (0..b.h as usize).any(|y| b.bgra[(y * w + x) * 4 + 3] > 0))
      .collect();
    Some((*cols.first()?, *cols.last()?))
  }

  #[test]
  fn ink_spans_the_measured_width_at_every_scale() {
    let style = Style { px: 16, weight: 400 };
    for scale in [0.75_f32, 1.0, 1.5, 2.0] {
      let (w, h) = measure_scaled_with_face(TEXT, &style, FACE, scale);
      let bmp = render_with_scale(TEXT, &style, FACE, scale, w, h).expect("bitmap");
      assert_eq!((bmp.w as i32, bmp.h as i32), (w, h), "scale {scale}");
      let (first, last) = ink_span(&bmp).expect("text has ink");
      assert!(first < (w as usize) / 4, "scale {scale}: text starts at {first} of {w}");
      assert!(
        last >= (w as usize) * 3 / 4,
        "scale {scale}: text ends at {last} of {w}"
      );
    }
  }

  #[test]
  fn measured_size_follows_the_scale() {
    let style = Style { px: 16, weight: 400 };
    let (w1, h1) = measure_scaled_with_face(TEXT, &style, FACE, 1.0);
    let (w2, h2) = measure_scaled_with_face(TEXT, &style, FACE, 2.0);
    assert!((w2 - 2 * w1).abs() <= 4, "width {w1} -> {w2}");
    assert!((h2 - 2 * h1).abs() <= 4, "height {h1} -> {h2}");
  }

  #[test]
  fn each_display_font_index_resolves_on_its_own() {
    // Index 1 must not return the face cached for index 0.
    let first = text_face_with_index(0);
    let second = text_face_with_index(1);
    assert_eq!(first, resolve_display_font(0, bundled_inter()));
    assert_eq!(second, resolve_display_font(1, bundled_inter()));
  }
}
