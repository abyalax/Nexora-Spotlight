use std::path::PathBuf;

/// Directory holding `settings.cfg`, `actions.txt` and the log. `SPOTLIGHT_CONFIG_DIR` overrides the default
/// `%APPDATA%\nexora`.
pub fn config_dir() -> PathBuf {
  if let Some(d) = std::env::var_os("SPOTLIGHT_CONFIG_DIR") {
    return PathBuf::from(d);
  }
  std::env::var_os("APPDATA")
    .map(PathBuf::from)
    .unwrap_or_else(std::env::temp_dir)
    .join("nexora")
}

/// Per-config-dir suffix for process-wide names (mutexes, events), so two copies run with `SPOTLIGHT_CONFIG_DIR` set
/// do not collide.
pub fn instance_suffix() -> String {
  match std::env::var("SPOTLIGHT_CONFIG_DIR") {
    Ok(d) if !d.is_empty() => {
      let mut h = 0xcbf29ce484222325u64;
      for b in d.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
      }
      format!("_{h:016x}")
    }
    _ => String::new(),
  }
}

/// The icon pack (`%APPDATA%\nexora\icons`). The icons are not embedded in the exe: the installer, or the first run
/// (see `iconseed`), copies them here, and the exe only reads from this folder.
pub fn icons_dir() -> PathBuf {
  config_dir().join("icons")
}

/// Per-app icon choices made with F2 (see `iconedit`).
pub fn icon_overrides_file() -> PathBuf {
  config_dir().join("icon_overrides.txt")
}

pub fn log() -> PathBuf {
  config_dir().join("nexora-spotlight.log")
}
