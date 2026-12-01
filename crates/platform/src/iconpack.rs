//! The icon pack: PNG files in `%APPDATA%\nexora\icons` (seeded there by the installer or on first run, never built
//! into the exe). Every app and file icon is looked up here first and only falls back to the Windows shell icon when
//! the pack has nothing close enough.
//!
//! Matching is loose on purpose. App names and icon file names are cut into lower-case tokens (noise such as
//! `icon`, `wShadow`, `Regular`, `Night-Mode` is dropped), and the best overlap wins, so `Google Chrome`,
//! `chrome.exe` and `Chrome` all land on the Chrome icon, and `Adobe Premiere Pro (Beta)` still finds Premiere.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_DEPTH: usize = 3;
const MAX_FILES: usize = 4000;
const MAX_BYTES: u64 = 12 * 1024 * 1024;
/// Lowest overlap score that still counts as "the same app".
const MIN_SCORE: f32 = 0.6;

/// Words in icon file names that say nothing about which app the icon is for.
const NOISE: &[&str] = &[
  "icon", "icons", "wshadow", "shadow", "regular", "rgular", "night", "mode", "nightmode", "big", "sur", "bigsur",
  "macos", "alternative", "alterntavie", "altern", "alternate", "alt", "maiguris", "maiguris02", "wpaper", "new",
  "classic", "colored", "black", "white", "2x", "app", "desktop",
];

/// Vendor words: sharing only these (`Adobe`, `Microsoft`) is not a match.
const VENDORS: &[&str] = &["adobe", "microsoft", "google", "apple", "windows", "office", "ms", "mac"];

const EXE_ALIASES: &[(&str, &str)] = &[
  ("explorer", "Finder"),
  ("calc", "Calculator"),
  ("calculatorapp", "Calculator"),
  ("notepad", "TextEdit"),
  ("wordpad", "TextEdit"),
  ("taskmgr", "Activity Monitor"),
  ("perfmon", "Activity Monitor"),
  ("resmon", "Activity Monitor"),
  ("cmd", "Terminal"),
  ("powershell", "Terminal"),
  ("pwsh", "Terminal"),
  ("windowsterminal", "Terminal"),
  ("wt", "Terminal"),
  ("systemsettings", "Settings"),
  ("control", "Settings"),
  ("snippingtool", "Screenshot"),
  ("screenclippinghost", "Screenshot"),
  ("charmap", "Font Book"),
  ("msinfo32", "Hardware"),
  ("stikynot", "Stickies"),
  ("wmplayer", "Music"),
  ("mspaint", "Paint"),
  ("soundrecorder", "Voice Memos"),
  ("regedit", "Develop"),
  ("eventvwr", "Event Viewer"),
  ("taskschd", "Task Scheduler"),
  ("compmgmt", "Computer Management"),
];

const UWP_ALIASES: &[(&str, &str)] = &[
  ("windowscalculator", "Calculator"),
  ("windowsalarms", "Clock"),
  ("windowslive.mail", "Mail"),
  ("windowslive.calendar", "Calendar"),
  ("windowscommunicationsapps", "Mail"),
  ("windowsmaps", "Maps"),
  ("windows.photos", "Photos"),
  ("zunemusic", "Music"),
  ("zunevideo", "Apple TV"),
  ("bingnews", "News"),
  ("windowsstore", "App Store"),
  ("windowssoundrecorder", "Voice Memos"),
  ("windowscamera", "camera"),
  ("stickynotes", "Sticky Notes"),
  ("windowsterminal", "Terminal"),
  ("windowsnotepad", "TextEdit"),
  ("immersivecontrolpanel", "Settings"),
  ("screensketch", "Screenshot"),
  ("todos", "Reminders"),
  ("people", "Contacts"),
  ("xboxapp", "xbox"),
  ("gamingapp", "xbox"),
  ("paint", "Paint"),
];

/// File extension -> pack icon name, for results that are files and not apps.
const EXT_ICONS: &[(&[&str], &str)] = &[
  (&["pdf"], "pdf"),
  (&["doc", "docx", "rtf", "odt"], "word"),
  (&["xls", "xlsx", "csv", "ods"], "excel"),
  (&["ppt", "pptx", "odp"], "powerpoint"),
  (&["key"], "keynote"),
  (&["txt", "md", "log"], "Textedit"),
  (&["zip", "rar", "7z", "tar", "gz"], "zip"),
  (&["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "svg"], "Preview"),
  (&["mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v"], "Quicktime"),
  (&["mp3", "wav", "flac", "m4a", "aac", "ogg", "wma"], "Music"),
  (&["iso", "img"], "CD"),
  (&["torrent"], "qBittorrent"),
];

/// Icon for folders in the file list.
const FOLDER_ICON: &str = "folder docs";

const SPECIAL: &[(&str, &str)] = &[("spotlight:launchpad", "Launchpad")];

#[derive(Clone, Debug)]
struct Entry {
  /// Display name: the file stem as it is on disk.
  name: String,
  path: PathBuf,
  tokens: Vec<String>,
  /// Lower is better: plain `Regular` icons beat shadowed, night-mode, alternative and colour variants.
  rank: u8,
}

#[derive(Default)]
struct State {
  enabled: bool,
  dir: Option<PathBuf>,
  entries: Vec<Entry>,
  /// App path (normalised) -> display name, filled by the app index.
  names: HashMap<String, String>,
  cache: HashMap<String, Option<String>>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
  let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
  f(g.get_or_insert_with(State::default))
}

fn is_year(t: &str) -> bool {
  t.len() == 4 && (t.starts_with("19") || t.starts_with("20")) && t.chars().all(|c| c.is_ascii_digit())
}

/// Lower-case tokens of an app or icon name, without noise words, years and duplicates.
pub fn tokens(name: &str) -> Vec<String> {
  let mut out: Vec<String> = Vec::new();
  for raw in name.split(|c: char| !c.is_alphanumeric()) {
    let t = raw.to_lowercase();
    if t.is_empty() || NOISE.contains(&t.as_str()) || is_year(&t) || out.contains(&t) {
      continue;
    }
    out.push(t);
  }
  out
}

fn variant_rank(stem: &str) -> u8 {
  let s = stem.to_lowercase();
  let mut r = 0;
  for (needle, cost) in [("wshadow", 1), ("night", 2), ("altern", 1), ("black", 1), ("white", 1), ("folder", 1)] {
    if s.contains(needle) {
      r += cost;
    }
  }
  r
}

/// How well icon tokens `e` describe app tokens `q`: 1.0 identical, 0.0 unrelated.
pub fn score(q: &[String], e: &[String]) -> f32 {
  if q.is_empty() || e.is_empty() {
    return 0.0;
  }
  let common: Vec<&String> = e.iter().filter(|t| q.contains(t)).collect();
  if common.len() == q.len() && common.len() == e.len() {
    return 1.0;
  }
  if common.is_empty() {
    // `googledrive` against `Google Drive`: no shared token, but one is inside the other.
    let (cq, ce) = (q.concat(), e.concat());
    let (short, long) = if ce.len() <= cq.len() { (&ce, &cq) } else { (&cq, &ce) };
    let digits = short.chars().all(|c| c.is_ascii_digit());
    let vendor = VENDORS.contains(&short.as_str());
    return if short.len() >= 5 && !digits && !vendor && long.contains(short.as_str()) {
      0.62
    } else {
      0.0
    };
  }
  if common.iter().all(|t| VENDORS.contains(&t.as_str())) {
    return 0.0;
  }
  let coverage_icon = common.len() as f32 / e.len() as f32;
  let coverage_app = common.len() as f32 / q.len() as f32;
  0.6 * coverage_icon + 0.4 * coverage_app
}

fn entry_for(path: PathBuf) -> Option<Entry> {
  let name = path.file_stem()?.to_str()?.to_string();
  let tokens = tokens(&name);
  if tokens.is_empty() {
    return None;
  }
  let rank = variant_rank(&name);
  Some(Entry {
    name,
    path,
    tokens,
    rank,
  })
}

fn scan(dir: &Path) -> Vec<Entry> {
  let mut out: Vec<Entry> = Vec::new();
  let mut level = vec![dir.to_path_buf()];
  let mut seen = 0usize;
  for _ in 0..=MAX_DEPTH {
    let mut next = Vec::new();
    for d in level {
      let Ok(rd) = std::fs::read_dir(&d) else {
        continue;
      };
      for e in rd.flatten() {
        seen += 1;
        if seen > MAX_FILES {
          return out;
        }
        let Ok(md) = std::fs::symlink_metadata(e.path()) else {
          continue;
        };
        if md.file_type().is_symlink() {
          continue;
        }
        let p = e.path();
        if md.is_dir() {
          next.push(p);
        } else if md.is_file()
          && md.len() <= MAX_BYTES
          && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))
          && let Some(entry) = entry_for(p)
        {
          out.push(entry);
        }
      }
    }
    level = next;
  }
  out
}

/// Points the pack at `dir` (scanned once) and switches it on or off.
pub fn configure(dir: &Path, enabled: bool) {
  with(|s| {
    if s.dir.as_deref() != Some(dir) {
      s.entries = if dir.is_dir() { scan(dir) } else { Vec::new() };
      s.dir = Some(dir.to_path_buf());
      s.cache.clear();
    }
    if s.enabled != enabled {
      s.enabled = enabled;
      s.cache.clear();
    }
  });
}

/// Scans the folder again, for example after the first-run copy into AppData finished.
pub fn rescan() {
  with(|s| {
    if let Some(dir) = s.dir.clone() {
      s.entries = if dir.is_dir() { scan(&dir) } else { Vec::new() };
      s.cache.clear();
    }
  });
}

pub fn count() -> usize {
  with(|s| s.entries.len())
}

fn path_key(path: &str) -> String {
  path.split('?').next().unwrap_or(path).replace('/', "\\").to_lowercase()
}

/// Tells the pack which display name belongs to which app path, so `C:\...\chrome.exe` can be matched as
/// `Google Chrome` and not only by its file name.
pub fn set_app_names<'a>(apps: impl IntoIterator<Item = (&'a str, &'a str)>) {
  with(|s| {
    s.names = apps.into_iter().map(|(p, n)| (path_key(p), n.to_string())).collect();
    s.cache.clear();
  });
}

fn exe_stem(path: &str) -> String {
  let file = path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase();
  file.strip_suffix(".exe").unwrap_or(&file).to_string()
}

fn best<'a>(entries: &'a [Entry], candidates: &[Vec<String>]) -> Option<&'a Entry> {
  let mut pick: Option<(i32, &Entry)> = None;
  for e in entries {
    let s = candidates.iter().map(|q| score(q, &e.tokens)).fold(0.0f32, f32::max);
    if s < MIN_SCORE {
      continue;
    }
    // Score first, then the plainer variant, then the shorter file name.
    let key = (s * 1000.0).round() as i32 * 1000 - e.rank as i32 * 100 - (e.name.len() as i32).min(99);
    if pick.is_none_or(|(k, _)| key > k) {
      pick = Some((key, e));
    }
  }
  pick.map(|(_, e)| e)
}

fn by_name(s: &State, name: &str) -> Option<String> {
  best(&s.entries, &[tokens(name)]).map(|e| e.path.to_string_lossy().to_string())
}

fn resolve(s: &State, app: &str) -> Option<String> {
  let path = app.split('?').next().unwrap_or(app).to_lowercase();
  if let Some((_, n)) = SPECIAL.iter().find(|(k, _)| *k == path) {
    return by_name(s, n);
  }
  let shown = s.names.get(&path_key(app)).cloned();
  let mut candidates: Vec<Vec<String>> = Vec::new();
  if let Some(rest) = path.strip_prefix("shell:appsfolder\\") {
    if let Some((_, n)) = UWP_ALIASES.iter().find(|(tok, _)| rest.contains(tok)) {
      return by_name(s, n);
    }
  } else if path.starts_with("shell:") {
    return None;
  } else {
    let stem = exe_stem(&path);
    if let Some((_, n)) = EXE_ALIASES.iter().find(|(e, _)| *e == stem) {
      return by_name(s, n);
    }
    let ext = stem_ext(&path);
    if let Some(ext) = ext
      && let Some((_, n)) = EXT_ICONS.iter().find(|(exts, _)| exts.contains(&ext.as_str()))
    {
      return by_name(s, n);
    }
    // Only programs are matched by name. A document or a folder that happens to be called "Chrome" must not
    // get the Chrome icon: it gets its type icon (above) or the folder icon.
    let program = path.ends_with(".exe") || path.ends_with(".lnk") || path.ends_with(".url");
    if !program && shown.is_none() {
      return if std::path::Path::new(app).is_dir() {
        by_name(s, FOLDER_ICON)
      } else {
        None
      };
    }
    candidates.push(tokens(&stem));
  }
  if let Some(n) = shown {
    candidates.insert(0, tokens(&n));
  }
  candidates.retain(|c| !c.is_empty());
  best(&s.entries, &candidates).map(|e| e.path.to_string_lossy().to_string())
}

/// Extension of a document path (`C:\a\b.PDF` -> `pdf`); `None` for `.exe`, `.lnk` and extension-less names.
fn stem_ext(path: &str) -> Option<String> {
  let file = path.rsplit(['\\', '/']).next()?;
  let (stem, ext) = file.rsplit_once('.')?;
  if stem.is_empty() || ext.is_empty() || ext.len() > 5 {
    return None;
  }
  let ext = ext.to_lowercase();
  (!matches!(ext.as_str(), "exe" | "lnk" | "url")).then_some(ext)
}

/// Path of the pack PNG that stands in for `app` (an app path, a `shell:AppsFolder\...` moniker or a file), if any.
pub fn lookup(app: &str) -> Option<String> {
  with(|s| {
    if !s.enabled || s.entries.is_empty() {
      return None;
    }
    let k = app.to_lowercase();
    if let Some(hit) = s.cache.get(&k) {
      return hit.clone();
    }
    let r = resolve(s, app);
    if s.cache.len() > 1024 {
      s.cache.clear();
    }
    s.cache.insert(k, r.clone());
    r
  })
}

/// Icons whose name contains every word of `query` (all icons when it is empty), best first. `(name, png path)`.
pub fn search(query: &str, limit: usize) -> Vec<(String, String)> {
  let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
  with(|s| {
    let mut hits: Vec<(&Entry, bool)> = s
      .entries
      .iter()
      .filter_map(|e| {
        let n = e.name.to_lowercase();
        words
          .iter()
          .all(|w| n.contains(w.as_str()))
          .then(|| (e, words.first().is_some_and(|w| n.starts_with(w.as_str()))))
      })
      .collect();
    hits.sort_by(|a, b| {
      (!a.1, a.0.rank, a.0.name.len(), a.0.name.to_lowercase())
        .cmp(&(!b.1, b.0.rank, b.0.name.len(), b.0.name.to_lowercase()))
    });
    hits
      .into_iter()
      .take(limit)
      .map(|(e, _)| (e.name.clone(), e.path.to_string_lossy().to_string()))
      .collect()
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn state_with(names: &[&str]) -> State {
    State {
      enabled: true,
      entries: names
        .iter()
        .filter_map(|n| entry_for(Path::new("pack").join(format!("{n}.png"))))
        .collect(),
      ..Default::default()
    }
  }

  fn hit(s: &State, app: &str) -> String {
    resolve(s, app).unwrap_or_default().rsplit(['\\', '/']).next().unwrap_or("").to_string()
  }

  #[test]
  fn noise_words_and_years_are_dropped() {
    assert_eq!(tokens("Big Sur Netflix Altern Regular"), ["netflix"]);
    assert_eq!(tokens("BigSur Spotify White wShadow"), ["spotify"]);
    assert_eq!(tokens("Microsoft Word icon Regular"), ["microsoft", "word"]);
    assert_eq!(tokens("Adobe Photoshop 2024"), ["adobe", "photoshop"]);
    assert_eq!(tokens("trashempty@2x"), ["trashempty"]);
  }

  #[test]
  fn exe_and_uwp_aliases_map_windows_tools_to_pack_icons() {
    let s = state_with(&["Finder", "Calculator", "Terminal", "Mail", "Launchpad", "Settings"]);
    assert_eq!(hit(&s, "C:\\Windows\\explorer.exe"), "Finder.png");
    assert_eq!(hit(&s, "C:\\Windows\\System32\\calc.exe"), "Calculator.png");
    assert_eq!(hit(&s, "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), "Calculator.png");
    assert_eq!(
      hit(
        &s,
        "shell:AppsFolder\\microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.mail"
      ),
      "Mail.png"
    );
    assert_eq!(hit(&s, "spotlight:launchpad"), "Launchpad.png");
    assert_eq!(hit(&s, "C:\\Windows\\ImmersiveControlPanel\\SystemSettings.exe"), "Settings.png");
  }

  #[test]
  fn similar_names_redirect_to_the_pack_icon() {
    let mut s = state_with(&[
      "Chrome",
      "Visual Studio Code Regular",
      "Adobe Photoshop Regular",
      "Big Sur Telegram wShadow",
      "googledrive",
      "7-zip",
      "Brave Browser Alterntavie icon Regular",
    ]);
    let apps = [
      ("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", "Google Chrome"),
      ("C:\\Users\\a\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe", "Visual Studio Code"),
      ("shell:AppsFolder\\Adobe.Photoshop", "Adobe Photoshop 2025"),
      ("C:\\Apps\\Telegram.exe", "Telegram Desktop"),
      ("shell:AppsFolder\\Google.Drive", "Google Drive"),
      ("C:\\Program Files\\7-Zip\\7zFM.exe", "7-Zip File Manager"),
      ("C:\\Program Files\\BraveSoftware\\brave.exe", "Brave"),
    ];
    s.names = apps.iter().map(|(p, n)| (path_key(p), n.to_string())).collect();
    assert_eq!(hit(&s, apps[0].0), "Chrome.png");
    assert_eq!(hit(&s, apps[1].0), "Visual Studio Code Regular.png");
    assert_eq!(hit(&s, apps[2].0), "Adobe Photoshop Regular.png");
    assert_eq!(hit(&s, apps[3].0), "Big Sur Telegram wShadow.png");
    assert_eq!(hit(&s, apps[4].0), "googledrive.png");
    assert_eq!(hit(&s, apps[5].0), "7-zip.png");
    assert_eq!(hit(&s, apps[6].0), "Brave Browser Alterntavie icon Regular.png");
  }

  #[test]
  fn sharing_only_a_vendor_word_is_not_a_match() {
    let mut s = state_with(&["Adobe Photoshop Regular", "Microsoft Word icon Regular", "Windows"]);
    s.names.insert(path_key("C:\\a\\acro.exe"), "Adobe Acrobat".to_string());
    s.names.insert(path_key("C:\\a\\edge.exe"), "Microsoft Edge".to_string());
    s.names.insert(path_key("C:\\a\\sec.exe"), "Windows Security".to_string());
    assert!(resolve(&s, "C:\\a\\acro.exe").is_none());
    assert!(resolve(&s, "C:\\a\\edge.exe").is_none());
    assert!(resolve(&s, "C:\\a\\sec.exe").is_none());
    // The exe name `windowssecurity` contains the vendor word `windows`; that is no match either.
    assert!(resolve(&s, "C:\\a\\windowssecurity.exe").is_none());
  }

  #[test]
  fn plain_variant_wins_over_shadow_and_night_mode() {
    let mut s = state_with(&[
      "Big Sur Telegram wShadow",
      "Big Sur Telegram Night-Mode Regular",
      "Big Sur Telegram Regular",
    ]);
    s.names.insert(path_key("C:\\a\\tg.exe"), "Telegram".to_string());
    assert_eq!(hit(&s, "C:\\a\\tg.exe"), "Big Sur Telegram Regular.png");
  }

  #[test]
  fn exact_match_beats_a_looser_one() {
    let mut s = state_with(&["Chrome", "google chrome", "Google_Chrome 2"]);
    s.names.insert(path_key("C:\\a\\c.exe"), "Google Chrome".to_string());
    assert_eq!(hit(&s, "C:\\a\\c.exe"), "google chrome.png");
  }

  #[test]
  fn files_use_their_type_icon_and_unknown_files_get_none() {
    let s = state_with(&["pdf", "word", "excel", "Preview", "Textedit"]);
    assert_eq!(hit(&s, "C:\\docs\\thesis.PDF"), "pdf.png");
    assert_eq!(hit(&s, "C:\\docs\\thesis.docx"), "word.png");
    assert_eq!(hit(&s, "C:\\docs\\budget.xlsx"), "excel.png");
    assert_eq!(hit(&s, "C:\\pics\\a.jpg"), "Preview.png");
    assert_eq!(hit(&s, "C:\\docs\\notes.md"), "Textedit.png");
    assert!(resolve(&s, "C:\\docs\\data.weird").is_none());
    assert!(resolve(&s, "C:\\Windows\\System32\\unknownthing.exe").is_none());
  }

  #[test]
  fn folders_and_documents_are_never_matched_by_name() {
    let s = state_with(&["Chrome", "folder docs"]);
    let dir = std::env::temp_dir().join(format!("iconpack-chrome-{}", std::process::id()));
    let folder = dir.join("Chrome");
    std::fs::create_dir_all(&folder).unwrap();
    assert_eq!(hit(&s, &folder.to_string_lossy()), "folder docs.png");
    assert!(resolve(&s, "C:\\docs\\Chrome notes.weird").is_none());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn editor_search_matches_all_words_and_prefers_prefix() {
    let mut g = STATE.lock().unwrap();
    *g = Some(state_with(&["Big Sur Netflix Regular", "Netflix", "Adobe Netflix Tool", "Hulu"]));
    drop(g);
    let r = search("netflix", 10);
    let names: Vec<&str> = r.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names[0], "Netflix");
    assert_eq!(names.len(), 3);
    assert_eq!(search("", 2).len(), 2);
    assert!(search("zzz", 5).is_empty());
  }
}
