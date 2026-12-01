//! Puts the icon pack where the app reads it: `%APPDATA%\nexora\icons`.
//!
//! The ~35 MB of PNGs are not compiled into the exe. The installer copies them straight to that folder; for a portable
//! or a `cargo run` build this module copies them from the first folder next to the exe that has them (`icons`,
//! `assets\icons`, or the repository's `assets\icons` when run from `target\release`), once, on a background thread.
//! Files that are already there with the same size are skipped, so later starts cost one directory walk.

use crate::{paths, prefs};
use spotlight_platform::{iconpack, log};
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 3;

fn sources() -> Vec<PathBuf> {
  let mut out = Vec::new();
  if let Some(d) = std::env::var_os("SPOTLIGHT_ICONS_SRC") {
    out.push(PathBuf::from(d));
  }
  if let Ok(exe) = std::env::current_exe()
    && let Some(dir) = exe.parent()
  {
    out.push(dir.join("icons"));
    out.push(dir.join("assets").join("icons"));
    // cargo layouts: target\release and target\<triple>\release
    for up in [2usize, 3] {
      let mut p = dir.to_path_buf();
      for _ in 0..up {
        if let Some(parent) = p.parent() {
          p = parent.to_path_buf();
        }
      }
      out.push(p.join("assets").join("icons"));
    }
  }
  out
}

fn is_image(p: &Path) -> bool {
  p.extension()
    .is_some_and(|x| x.eq_ignore_ascii_case("png") || x.eq_ignore_ascii_case("ico"))
}

fn copy_tree(src: &Path, dst: &Path, depth: usize, copied: &mut usize) {
  if depth > MAX_DEPTH {
    return;
  }
  let Ok(rd) = std::fs::read_dir(src) else {
    return;
  };
  for e in rd.flatten() {
    let Ok(ft) = e.file_type() else { continue };
    let (from, to) = (e.path(), dst.join(e.file_name()));
    if ft.is_dir() {
      copy_tree(&from, &to, depth + 1, copied);
    } else if ft.is_file() && is_image(&from) {
      let have = std::fs::metadata(&to).map(|m| m.len()).ok();
      if have.is_some() && have == std::fs::metadata(&from).map(|m| m.len()).ok() {
        continue;
      }
      if let Some(dir) = to.parent() {
        let _ = std::fs::create_dir_all(dir);
      }
      match std::fs::copy(&from, &to) {
        Ok(_) => *copied += 1,
        Err(e) => log::line("icons", &format!("copy failed {}: {e}", from.display())),
      }
    }
  }
}

/// Scans the pack that is already in AppData (cheap) and, in the background, copies in whatever is missing.
pub fn start() {
  let dst = paths::icons_dir();
  iconpack::configure(&dst, prefs::get().icon_pack);
  log::line(
    "icons",
    &format!("pack: {} icons in {}", iconpack::count(), dst.display()),
  );
  std::thread::spawn(move || {
    let dst_real = std::fs::canonicalize(&dst).unwrap_or_else(|_| dst.clone());
    let Some(src) = sources()
      .into_iter()
      .find(|s| s.is_dir() && std::fs::canonicalize(s).map(|c| c != dst_real).unwrap_or(true))
    else {
      return;
    };
    let mut copied = 0usize;
    copy_tree(&src, &dst, 0, &mut copied);
    if copied > 0 {
      log::line(
        "icons",
        &format!("copied {copied} icons from {} to {}", src.display(), dst.display()),
      );
      iconpack::rescan();
    }
  });
}
