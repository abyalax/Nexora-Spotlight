use crate::paths;
use spotlight_core::settings::{self, Look, Settings, Theme};
use spotlight_platform::{log, sys};
use spotlight_ui::glass::GlassParams;
use std::sync::Mutex;
use windows::UI::Color;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_PREFS: u32 = WM_APP + 40;

static CUR: Mutex<Option<Settings>> = Mutex::new(None);
/// `browser=` from `settings.cfg`: the executable that opens web links, `None` for the Windows default browser. Kept
/// here because `Settings` is `Copy`; written back by `update` so saving a setting does not drop it.
static BROWSER: Mutex<Option<String>> = Mutex::new(None);
static LISTENERS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

fn file() -> std::path::PathBuf {
  paths::config_dir().join("settings.cfg")
}

/// The `browser=` line of a settings file. `default`, `system` and an empty value mean the Windows default browser.
pub fn browser_from(text: &str) -> Option<String> {
  text.lines().find_map(|l| {
    let (k, v) = l.split_once('=')?;
    if k.trim() != "browser" {
      return None;
    }
    let v = v.trim().trim_matches('"').trim();
    (!v.is_empty() && !v.eq_ignore_ascii_case("default") && !v.eq_ignore_ascii_case("system")).then(|| v.to_string())
  })
}

/// Applies what lives outside `Settings`: the icon pack switch, the icon choices and the browser.
fn apply_runtime(text: &str, s: &Settings) {
  let browser = browser_from(text);
  spotlight_platform::launch::set_browser(browser.clone());
  *BROWSER.lock().unwrap() = browser;
  spotlight_platform::iconpack::configure(&paths::icons_dir(), s.icon_pack);
  crate::iconedit::load();
}

pub fn init() {
  let text = std::fs::read_to_string(file()).unwrap_or_default();
  let s = Settings::parse(&text);
  log::line("prefs", &format!("loaded: {s:?}"));
  *CUR.lock().unwrap() = Some(s);
  apply_runtime(&text, &s);
}

pub fn get() -> Settings {
  let mut g = CUR.lock().unwrap();
  *g.get_or_insert_with(Settings::default)
}

/// Re-reads `settings.cfg`. Listeners are told only when something changed.
pub fn reload() {
  let Ok(text) = std::fs::read_to_string(file()) else {
    return;
  };
  let fresh = Settings::parse(&text);
  apply_runtime(&text, &fresh);
  let changed = {
    let mut g = CUR.lock().unwrap();
    let changed = *g != Some(fresh);
    *g = Some(fresh);
    changed
  };
  if changed {
    broadcast();
  }
}

/// Flips light/dark (Spotlight action "dark") and saves the change.
pub fn toggle_dark() {
  update(|s| {
    s.theme = if s.theme == Theme::Dark {
      Theme::Light
    } else {
      Theme::Dark
    }
  });
}

pub fn listen(h: HWND) {
  LISTENERS.lock().unwrap().push(h.0 as isize);
}

pub fn unlisten(h: HWND) {
  LISTENERS.lock().unwrap().retain(|x| *x != h.0 as isize);
}

pub fn update(f: impl FnOnce(&mut Settings)) {
  let before = get();
  let mut s = before;
  f(&mut s);
  if s == before {
    return;
  }
  *CUR.lock().unwrap() = Some(s);
  let _ = std::fs::create_dir_all(paths::config_dir());
  let mut text = s.serialize();
  if let Some(b) = BROWSER.lock().unwrap().as_ref() {
    text.push_str(&format!("browser={b}\n"));
  }
  if let Err(e) = std::fs::write(file(), text) {
    log::line("prefs", &format!("save failed: {e}"));
  }
  broadcast();
}

pub fn broadcast() {
  for h in LISTENERS.lock().unwrap().iter() {
    unsafe {
      let _ = PostMessageW(Some(HWND(*h as *mut _)), WM_PREFS, WPARAM(0), LPARAM(0));
    }
  }
}

/// Glass look of the Spotlight panel for the current settings.
pub fn look() -> Look {
  settings::look(&get(), sys::apps_dark())
}

fn c(a: [u8; 4]) -> Color {
  Color {
    A: a[0],
    R: a[1],
    G: a[2],
    B: a[3],
  }
}

pub fn apply(base: GlassParams, l: &Look) -> GlassParams {
  GlassParams {
    blur_sigma: l.blur_sigma,
    saturation: l.saturation,
    tint: c(l.tint),
    rim: c(l.rim),
    solid: c(l.solid),
    highlight: l.highlight,
    liquify: l.liquify,
    ..base
  }
}

pub fn search_glass(size: (f32, f32), radius: f32) -> GlassParams {
  let s = get();
  let transparency = s.search_transparency as f32 / 100.0;
  let mut params = GlassParams::dark(size, radius);
  params.tint.A = ((1.0 - transparency) * 255.0).round() as u8;
  params
}

pub fn search_anim_multiplier() -> f32 {
  match get().search_anim_speed {
    0 => 0.5,
    1 => 0.75,
    2 => 1.0,
    3 => 1.25,
    4 => 1.5,
    _ => 1.0,
  }
}

pub fn search_scale() -> f32 {
  get().search_scale.clamp(50, 200) as f32 / 100.0
}

pub fn accent() -> [u8; 3] {
  let a = get().accent;
  if a == settings::ACCENT_MULTI {
    return sys::accent_color().unwrap_or(settings::ACCENTS[0]);
  }
  settings::ACCENTS[(a as usize).min(settings::ACCENTS.len() - 1)]
}

pub fn icon_dark() -> bool {
  match get().icon_variant {
    1 => false,
    2 => true,
    _ => look().dark,
  }
}

pub fn accent_c(a: u8) -> Color {
  let c = accent();
  Color {
    A: a,
    R: c[0],
    G: c[1],
    B: c[2],
  }
}

#[cfg(test)]
mod tests {
  use super::browser_from;

  #[test]
  fn browser_line_is_read_and_default_means_none() {
    assert_eq!(
      browser_from("theme=dark\nbrowser=C:\\x\\helium.exe\n").as_deref(),
      Some("C:\\x\\helium.exe")
    );
    assert_eq!(
      browser_from("browser=\"C:\\Program Files\\h\\h.exe\"\n").as_deref(),
      Some("C:\\Program Files\\h\\h.exe")
    );
    assert_eq!(browser_from("browser=default\n"), None);
    assert_eq!(browser_from("browser=\n"), None);
    assert_eq!(browser_from("theme=dark\n"), None);
  }
}
