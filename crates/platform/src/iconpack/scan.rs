//! Scanning the icon folder into entries.

use std::path::{Path, PathBuf};

use super::tokens::{tokens, variant_rank};

const MAX_DEPTH: usize = 3;

const MAX_FILES: usize = 4000;

const MAX_BYTES: u64 = 12 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(super) struct Entry {
  /// Display name: the file stem as it is on disk.
  pub(super) name: String,
  pub(super) path: PathBuf,
  pub(super) tokens: Vec<String>,
  /// Lower is better: plain `Regular` icons beat shadowed, night-mode, alternative and colour variants.
  pub(super) rank: u8,
}

pub(super) fn entry_for(path: PathBuf) -> Option<Entry> {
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

pub(super) fn scan(dir: &Path) -> Vec<Entry> {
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
