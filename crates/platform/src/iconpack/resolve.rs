//! Mapping an app path, moniker or file to a pack icon.

use super::scan::Entry;
use super::tokens::{score, tokens};
use super::{State, path_key};

/// Lowest overlap score that still counts as "the same app".
const MIN_SCORE: f32 = 0.6;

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
  (
    &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "svg"],
    "Preview",
  ),
  (&["mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v"], "Quicktime"),
  (&["mp3", "wav", "flac", "m4a", "aac", "ogg", "wma"], "Music"),
  (&["iso", "img"], "CD"),
  (&["torrent"], "qBittorrent"),
];

/// Icon for folders in the file list.
const FOLDER_ICON: &str = "folder docs";

const SPECIAL: &[(&str, &str)] = &[("spotlight:launchpad", "Launchpad")];

fn exe_stem(path: &str) -> String {
  let file = path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase();
  file.strip_suffix(".exe").unwrap_or(&file).to_string()
}

pub(super) fn best<'a>(entries: &'a [Entry], candidates: &[Vec<String>]) -> Option<&'a Entry> {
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

pub(super) fn by_name(s: &State, name: &str) -> Option<String> {
  best(&s.entries, &[tokens(name)]).map(|e| e.path.to_string_lossy().to_string())
}

pub(super) fn resolve(s: &State, app: &str) -> Option<String> {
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
pub(super) fn stem_ext(path: &str) -> Option<String> {
  let file = path.rsplit(['\\', '/']).next()?;
  let (stem, ext) = file.rsplit_once('.')?;
  if stem.is_empty() || ext.is_empty() || ext.len() > 5 {
    return None;
  }
  let ext = ext.to_lowercase();
  (!matches!(ext.as_str(), "exe" | "lnk" | "url")).then_some(ext)
}
