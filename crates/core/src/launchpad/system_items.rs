//! Built-in Windows destinations that the search offers next to apps and files: Settings pages, classic control
//! panel tools and special folders such as the Recycle Bin.
//!
//! `target` is what the launcher opens: a URI (`ms-settings:display`) or `run:<file>|<params>` for a program.

use super::search::score;

pub struct SysItem {
  pub title: &'static str,
  pub keywords: &'static [&'static str],
  pub target: &'static str,
  /// Segoe Fluent Icons glyph shown in the result row.
  pub glyph: &'static str,
}

const GEAR: &str = "\u{E713}";

macro_rules! item {
  ($t:expr, [$($k:expr),*], $target:expr) => {
    SysItem { title: $t, keywords: &[$($k),*], target: $target, glyph: GEAR }
  };
  ($t:expr, [$($k:expr),*], $target:expr, $g:expr) => {
    SysItem { title: $t, keywords: &[$($k),*], target: $target, glyph: $g }
  };
}

pub const ITEMS: &[SysItem] = &[
  item!(
    "Recycle Bin",
    ["trash", "deleted files", "tempat sampah"],
    "run:explorer.exe|shell:RecycleBinFolder",
    "\u{E74D}"
  ),
  item!(
    "Environment Variables",
    ["env", "environment", "path variable", "system variables", "edit environment variables"],
    "run:rundll32.exe|sysdm.cpl,EditEnvironmentVariables"
  ),
  item!("This PC", ["my computer", "computer"], "run:explorer.exe|shell:MyComputerFolder", "\u{E977}"),
  item!("Startup Folder", ["autostart", "shell:startup"], "run:explorer.exe|shell:startup", "\u{E8B7}"),
  item!("System Properties", ["sysdm", "advanced system settings", "performance options"], "run:control.exe|sysdm.cpl"),
  item!("Settings", ["windows settings", "ms-settings"], "ms-settings:"),
  item!("Display Settings", ["screen", "resolution", "brightness", "scale"], "ms-settings:display"),
  item!("Sound Settings", ["audio", "volume", "speaker", "microphone", "output"], "ms-settings:sound"),
  item!("Bluetooth & Devices", ["bluetooth", "devices", "pairing"], "ms-settings:bluetooth"),
  item!("Network & Internet", ["network", "internet", "ethernet"], "ms-settings:network"),
  item!("Wi-Fi Settings", ["wifi", "wireless"], "ms-settings:network-wifi"),
  item!("VPN Settings", ["vpn"], "ms-settings:network-vpn"),
  item!("Personalization", ["theme", "wallpaper", "lock screen"], "ms-settings:personalization"),
  item!("Background Settings", ["wallpaper", "desktop background"], "ms-settings:personalization-background"),
  item!("Colors (Dark Mode)", ["dark mode", "light mode", "accent color"], "ms-settings:colors"),
  item!("Taskbar Settings", ["taskbar", "start menu"], "ms-settings:taskbar"),
  item!("Installed Apps", ["apps and features", "uninstall", "programs"], "ms-settings:appsfeatures"),
  item!("Default Apps", ["default browser", "file associations"], "ms-settings:defaultapps"),
  item!("Startup Apps", ["startup", "autorun", "boot apps"], "ms-settings:startupapps"),
  item!("Accounts", ["account", "your info", "user", "sign in"], "ms-settings:yourinfo"),
  item!("Date & Time", ["clock", "time zone", "timezone"], "ms-settings:dateandtime"),
  item!("Language & Region", ["language", "region", "locale"], "ms-settings:regionlanguage"),
  item!("Typing & Keyboard", ["keyboard", "autocorrect", "typing"], "ms-settings:typing"),
  item!("Mouse Settings", ["mouse", "pointer", "cursor", "touchpad"], "ms-settings:mousetouchpad"),
  item!("Privacy & Security", ["privacy", "permissions", "camera access"], "ms-settings:privacy"),
  item!("Windows Update", ["update", "upgrade", "patch"], "ms-settings:windowsupdate"),
  item!("Windows Security", ["defender", "antivirus", "virus", "firewall protection"], "windowsdefender:"),
  item!("Power & Battery", ["power", "sleep", "battery", "energy saver"], "ms-settings:powersleep"),
  item!("Storage", ["disk space", "storage sense", "cleanup", "drive"], "ms-settings:storagesense"),
  item!("Notifications", ["notification", "focus assist", "do not disturb"], "ms-settings:notifications"),
  item!("Printers & Scanners", ["printer", "scanner", "print"], "ms-settings:printers"),
  item!("Accessibility", ["ease of access", "narrator", "magnifier", "contrast"], "ms-settings:easeofaccess"),
  item!("About This PC", ["about", "specs", "device name", "windows version"], "ms-settings:about"),
  item!("Task Manager", ["processes", "performance", "end task"], "run:taskmgr.exe|"),
  item!("Control Panel", ["control"], "run:control.exe|"),
  item!("Device Manager", ["drivers", "hardware", "devmgmt"], "run:devmgmt.msc|"),
  item!("Disk Management", ["partition", "volumes", "diskmgmt"], "run:diskmgmt.msc|"),
  item!("Services", ["services.msc", "windows services"], "run:services.msc|"),
  item!("Event Viewer", ["logs", "eventvwr"], "run:eventvwr.msc|"),
  item!("Computer Management", ["compmgmt"], "run:compmgmt.msc|"),
  item!("Registry Editor", ["regedit", "registry"], "run:regedit.exe|"),
  item!("Task Scheduler", ["scheduled tasks", "taskschd"], "run:taskschd.msc|"),
  item!("Resource Monitor", ["resmon", "disk activity"], "run:resmon.exe|"),
  item!("Network Connections", ["ncpa", "adapters"], "run:control.exe|ncpa.cpl"),
  item!("Programs and Features", ["appwiz", "uninstall program"], "run:control.exe|appwiz.cpl"),
  item!("Power Options", ["powercfg", "power plan"], "run:control.exe|powercfg.cpl"),
  item!("Windows Features", ["optional features", "turn windows features on or off"], "run:optionalfeatures.exe|"),
  item!("Windows Firewall", ["firewall", "wf.msc"], "run:wf.msc|"),
];

/// Best score of `query` against the title (full weight) or any keyword (slightly lower).
fn best(query: &str, it: &SysItem) -> Option<u32> {
  let t = score(query, it.title);
  let k = it.keywords.iter().filter_map(|k| score(query, k)).max().map(|s| s.saturating_sub(40));
  t.into_iter().chain(k).max()
}

/// Minimum score for a hit: whole words or substrings only, so a 2-3 letter query does not match loosely scattered
/// letters ("env" must not find "Event Viewer").
const MIN_SCORE: u32 = 590;

/// Indices into [`ITEMS`] that match `query`, best first, together with the best score.
pub fn rank(query: &str, limit: usize) -> (Vec<usize>, u32) {
  if query.trim().chars().count() < 2 {
    return (vec![], 0);
  }
  let mut v: Vec<(usize, u32)> = ITEMS
    .iter()
    .enumerate()
    .filter_map(|(i, it)| best(query, it).filter(|s| *s >= MIN_SCORE).map(|s| (i, s)))
    .collect();
  v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
  let top = v.first().map(|x| x.1).unwrap_or(0);
  (v.into_iter().take(limit).map(|(i, _)| i).collect(), top)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn first(q: &str) -> Option<&'static str> {
    rank(q, 3).0.first().map(|i| ITEMS[*i].title)
  }

  #[test]
  fn recycle_bin_opens_the_windows_recycle_bin() {
    assert_eq!(first("recycle bin"), Some("Recycle Bin"));
    assert_eq!(first("Recycle"), Some("Recycle Bin"));
    let it = &ITEMS[rank("recycle bin", 1).0[0]];
    assert!(it.target.contains("RecycleBinFolder"));
  }

  #[test]
  fn environment_finds_the_variables_dialog() {
    assert_eq!(first("environment"), Some("Environment Variables"));
    assert_eq!(first("env"), Some("Environment Variables"));
    assert!(ITEMS[rank("environment", 1).0[0]].target.contains("EditEnvironmentVariables"));
  }

  #[test]
  fn settings_pages_match_by_keyword() {
    assert_eq!(first("bluetooth"), Some("Bluetooth & Devices"));
    assert_eq!(first("dark mode"), Some("Colors (Dark Mode)"));
    assert_eq!(first("regedit"), Some("Registry Editor"));
  }

  #[test]
  fn short_or_unrelated_queries_find_nothing() {
    assert!(rank("e", 3).0.is_empty());
    assert!(rank("zzqqxx", 3).0.is_empty());
  }

  #[test]
  fn every_target_is_a_uri_or_a_run_spec() {
    for it in ITEMS {
      assert!(
        it.target.starts_with("ms-settings:") || it.target.starts_with("run:") || it.target.ends_with(':'),
        "{}",
        it.title
      );
      if let Some(spec) = it.target.strip_prefix("run:") {
        assert!(spec.contains('|'), "{}", it.title);
      }
    }
  }
}
