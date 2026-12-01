//! The icon choices the user made with F2 (`icon_overrides.txt`), kept in memory and mirrored to the file.

use crate::paths;
use spotlight_core::iconmap;
use spotlight_platform::{iconpack, icons, log, pick};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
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

const IMAGE_EXTS: [&str; 6] = ["png", "ico", "jpg", "jpeg", "bmp", "gif"];

fn is_image(p: &Path) -> bool {
  p.extension()
    .is_some_and(|x| IMAGE_EXTS.iter().any(|e| x.eq_ignore_ascii_case(e)))
}

/// Where `name` goes inside `dir`: the same name when that is free (or already holds an identical-size file), else
/// `name (2).ext`, `name (3).ext` ...
fn pack_target(dir: &Path, src: &Path) -> PathBuf {
  let file = src.file_name().map(|n| n.to_os_string()).unwrap_or_default();
  let first = dir.join(&file);
  let src_len = std::fs::metadata(src).map(|m| m.len()).ok();
  if !first.exists() || std::fs::metadata(&first).map(|m| m.len()).ok() == src_len {
    return first;
  }
  let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("icon");
  let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png");
  (2..1000)
    .map(|n| dir.join(format!("{stem} ({n}).{ext}")))
    .find(|p| !p.exists())
    .unwrap_or(first)
}

/// Copies `src` into the icon pack folder (`%APPDATA%\nexora\icons`) and returns the copy. A file that is already in
/// the pack is used where it is.
pub fn import_into_pack(src: &Path) -> Result<PathBuf, String> {
  if !is_image(src) {
    return Err(format!("{} is not a PNG, ICO, JPG, BMP or GIF file", src.display()));
  }
  let dir = paths::icons_dir();
  std::fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
  let same_dir = match (std::fs::canonicalize(src), std::fs::canonicalize(&dir)) {
    (Ok(s), Ok(d)) => s.starts_with(d),
    _ => false,
  };
  if same_dir {
    return Ok(src.to_path_buf());
  }
  let dest = pack_target(&dir, src);
  if !dest.exists() {
    std::fs::copy(src, &dest).map_err(|e| format!("copying to {}: {e}", dest.display()))?;
  }
  Ok(dest)
}

/// "Add new icon to pack": asks for an image, copies it into the icon pack folder in AppData and uses it as the icon of
/// `app_path`. The file dialog opens on its own thread because the Spotlight panel closes when it loses focus.
pub fn add_to_pack(app_path: &str) {
  use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
  let app = app_path.to_string();
  let spawned = std::thread::Builder::new().name("spotlight-add-icon".into()).spawn(move || {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let chosen = pick::open_file(
      "Add new icon to pack",
      &[
        ("Images", "*.png;*.ico;*.jpg;*.jpeg;*.bmp;*.gif"),
        ("All files", "*.*"),
      ],
    );
    if let Some(src) = chosen {
      match import_into_pack(Path::new(&src)) {
        Ok(dest) => {
          iconpack::rescan();
          set(&app, Some(&dest.to_string_lossy()));
          log::line("icons", &format!("added {} to the pack and applied it to {app}", dest.display()));
        }
        Err(e) => log::line("icons", &format!("add icon to pack failed: {e}")),
      }
    }
    if com {
      unsafe { CoUninitialize() };
    }
  });
  if let Err(e) = spawned {
    log::line("icons", &format!("could not start the icon dialog: {e}"));
  }
}
