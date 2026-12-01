use super::*;

pub fn union(a: Rect, b: Rect) -> Rect {
  let (l, t) = (a.0.min(b.0), a.1.min(b.1));
  let (r, bt) = ((a.0 + a.2).max(b.0 + b.2), (a.1 + a.3).max(b.1 + b.3));
  (l, t, r - l, bt - t)
}

pub fn spring(comp: &Compositor, obj: &CompositionObject, prop: &str, v: f32, ratio: f32, period_ms: u32) {
  let go = || -> windows_core::Result<()> {
    let a = comp.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(ratio)?;
    a.SetPeriod(windows::Foundation::TimeSpan {
      Duration: period_ms as i64 * 10_000,
    })?;
    a.SetFinalValue(
      &windows::Foundation::PropertyValue::CreateSingle(v)?.cast::<windows::Foundation::IReference<f32>>()?,
    )?;
    obj.StartAnimation(&HSTRING::from(prop), &a)
  };
  let _ = go();
}

pub fn recolor(b: &Bitmap, rgb: [u8; 3]) -> Vec<u8> {
  let mut out = b.bgra.clone();
  for px in out.as_chunks_mut::<4>().0 {
    let a = px[3] as u32;
    px[0] = (rgb[2] as u32 * a / 255) as u8;
    px[1] = (rgb[1] as u32 * a / 255) as u8;
    px[2] = (rgb[0] as u32 * a / 255) as u8;
  }
  out
}

pub fn url_encode(s: &str) -> String {
  let mut out = String::new();
  for b in s.bytes() {
    if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
      out.push(b as char);
    } else if b == b' ' {
      out.push('+');
    } else {
      out.push_str(&format!("%{b:02X}"));
    }
  }
  out
}

pub fn hit(r: Rect, x: f32, y: f32) -> bool {
  x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

pub fn quick_file() -> std::path::PathBuf {
  paths::config_dir().join("actions.txt")
}

/// Folder names the Files search skips; created with defaults on first use (see `filesearch::ExcludeRules`).
pub fn exclude_file() -> std::path::PathBuf {
  paths::config_dir().join("search_exclude.txt")
}

pub fn action_title(a: &model::ActionDef) -> String {
  a.title.to_string()
}

pub fn action_glyph(_id: &str) -> (&'static str, [u8; 3]) {
  ("\u{E74D}", [255, 69, 58])
}

/// The last `n` characters of `s` (all of it when shorter). Very long input is drawn from its tail.
pub fn tail_chars(s: &str, n: usize) -> &str {
  let count = s.chars().count();
  if count <= n {
    return s;
  }
  let skip = count - n;
  s.char_indices().nth(skip).map(|(i, _)| &s[i..]).unwrap_or(s)
}

/// Lower-case name of a shortcut or program file (`C:\x\Notepad++.lnk` -> `notepad++`), `None` for other files. A file
/// search hit like that is the same thing as the app of that name, so it is not listed next to it.
pub fn app_shortcut_stem(path: &str) -> Option<String> {
  let file = path.rsplit(['\\', '/']).next()?;
  let (stem, ext) = file.rsplit_once('.')?;
  matches!(ext.to_ascii_lowercase().as_str(), "lnk" | "url" | "appref-ms" | "exe").then(|| stem.to_lowercase())
}
