//! The icon choices the user made with F2 (`icon_overrides.txt`), kept in memory and mirrored to the file.

use crate::paths;
use spotlight_core::iconmap;
use spotlight_platform::{icons, log};
use std::collections::BTreeMap;
use std::sync::Mutex;

static MAP: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn pack_dir() -> String {
  paths::icons_dir().to_string_lossy().to_string()
}

/// Reads `icon_overrides.txt` and installs every choice in the icon loader.
pub fn load() {
  let text = std::fs::read_to_string(paths::icon_overrides_file()).unwrap_or_default();
  let map = iconmap::parse(&text);
  let dir = pack_dir();
  icons::clear_overrides();
  for (app, stored) in &map {
    icons::set_override(app, Some(iconmap::from_ref(stored, &dir)));
  }
  *MAP.lock().unwrap_or_else(|e| e.into_inner()) = map;
}

/// Uses `image` (a PNG, JPG, BMP or ICO file) as the icon of `app_path`, or goes back to the automatic icon with
/// `None`. Saved right away.
pub fn set(app_path: &str, image: Option<&str>) {
  let dir = pack_dir();
  let mut map = MAP.lock().unwrap_or_else(|e| e.into_inner());
  let key = iconmap::key(app_path);
  match image {
    Some(img) => {
      map.insert(key, iconmap::to_ref(img, &dir));
      icons::set_override(app_path, Some(img.to_string()));
    }
    None => {
      map.remove(&key);
      icons::set_override(app_path, None);
    }
  }
  let _ = std::fs::create_dir_all(paths::config_dir());
  if let Err(e) = std::fs::write(paths::icon_overrides_file(), iconmap::to_text(&map)) {
    log::line("icons", &format!("saving icon choices failed: {e}"));
  }
}
