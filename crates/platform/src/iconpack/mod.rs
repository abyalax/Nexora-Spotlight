//! The icon pack: PNG files in `%APPDATA%\nexora\icons` (seeded there by the installer or on first run, never built
//! into the exe). Every app and file icon is looked up here first and only falls back to the Windows shell icon when
//! the pack has nothing close enough.
//!
//! Matching is loose on purpose. App names and icon file names are cut into lower-case tokens (noise such as
//! `icon`, `wShadow`, `Regular`, `Night-Mode` is dropped), and the best overlap wins, so `Google Chrome`,
//! `chrome.exe` and `Chrome` all land on the Chrome icon, and `Adobe Premiere Pro (Beta)` still finds Premiere.

mod resolve;
mod scan;
mod tokens;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use resolve::resolve;
use scan::{Entry, scan};

pub use tokens::{score, tokens};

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
      (!a.1, a.0.rank, a.0.name.len(), a.0.name.to_lowercase()).cmp(&(
        !b.1,
        b.0.rank,
        b.0.name.len(),
        b.0.name.to_lowercase(),
      ))
    });
    hits
      .into_iter()
      .take(limit)
      .map(|(e, _)| (e.name.clone(), e.path.to_string_lossy().to_string()))
      .collect()
  })
}

#[cfg(test)]
mod tests;
