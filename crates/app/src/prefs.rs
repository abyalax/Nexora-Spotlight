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
static LISTENERS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

fn file() -> std::path::PathBuf {
  paths::config_dir().join("settings.cfg")
}

pub fn init() {
  let s = std::fs::read_to_string(file())
    .map(|t| Settings::parse(&t))
    .unwrap_or_default();
  log::line("prefs", &format!("loaded: {s:?}"));
  *CUR.lock().unwrap() = Some(s);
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
  update(|s| s.theme = if s.theme == Theme::Dark { Theme::Light } else { Theme::Dark });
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
  if let Err(e) = std::fs::write(file(), s.serialize()) {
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
