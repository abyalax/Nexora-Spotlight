use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
  pub name: String,
  pub path: String,
  pub is_dir: bool,
}

/// Seeded into the config directory the first time a search runs, so the user has something to edit.
pub const DEFAULT_EXCLUDE_TEXT: &str = "\
# Folders that file search never enters (one rule per line, matched against the folder name, case-insensitive).
# `*` works at the start or end of a rule: `.*` skips every hidden folder (.git, .venv, .cache ...), `*_cache` skips
# every folder ending in _cache. Lines starting with `#` are comments. Edits apply to the next search.
.*
node_modules
target
build
dist
out
venv
__pycache__
AppData
$RECYCLE.BIN
System Volume Information
";

/// Folder-name rules that decide which directories the recursive search skips.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExcludeRules {
  names: Vec<String>,
  prefixes: Vec<String>,
  suffixes: Vec<String>,
}

impl ExcludeRules {
  /// Rules that exclude nothing.
  pub fn none() -> Self {
    Self::default()
  }

  /// Parses the exclude file. Blank lines and `#` comments are ignored; a lone `*` is ignored so a typo cannot
  /// switch the whole search off.
  pub fn parse(text: &str) -> Self {
    let mut rules = Self::default();
    for line in text.lines() {
      let rule = line.trim().to_lowercase();
      if rule.is_empty() || rule.starts_with('#') || rule.chars().all(|c| c == '*') {
        continue;
      }
      if let Some(prefix) = rule.strip_suffix('*') {
        rules.prefixes.push(prefix.to_string());
      } else if let Some(suffix) = rule.strip_prefix('*') {
        rules.suffixes.push(suffix.to_string());
      } else {
        rules.names.push(rule);
      }
    }
    rules
  }

  /// The built-in rules, the same ones [`DEFAULT_EXCLUDE_TEXT`] seeds.
  pub fn builtin() -> Self {
    Self::parse(DEFAULT_EXCLUDE_TEXT)
  }

  /// Reads the exclude file at `path`. A missing file is created from the defaults; an unreadable one falls back to
  /// the defaults without touching it.
  pub fn load_or_seed(path: &Path) -> Self {
    match std::fs::read_to_string(path) {
      Ok(text) => Self::parse(&text),
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
        if let Some(dir) = path.parent() {
          let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, DEFAULT_EXCLUDE_TEXT);
        Self::builtin()
      }
      Err(_) => Self::builtin(),
    }
  }

  pub fn is_excluded(&self, dir_name: &str) -> bool {
    let n = dir_name.to_lowercase();
    self.names.contains(&n)
      || self.prefixes.iter().any(|p| n.starts_with(p.as_str()))
      || self.suffixes.iter().any(|s| n.ends_with(s.as_str()))
  }
}

/// The only search root is the user's profile folder; the search recurses through all of it.
pub fn roots() -> Vec<PathBuf> {
  ["USERPROFILE", "HOME"]
    .iter()
    .filter_map(|k| std::env::var_os(k).map(PathBuf::from))
    .find(|p| p.is_dir())
    .into_iter()
    .collect()
}

fn matches(words: &[String], name: &str) -> bool {
  let n = name.to_lowercase();
  words.iter().all(|w| n.contains(w.as_str()))
}

/// Breadth-first, so shallow files are found first. Returns files only: folders are walked but never listed.
/// Stops at `budget` or after `max_visited` entries, whichever comes first.
pub fn search_in(
  roots: &[PathBuf],
  query: &str,
  rules: &ExcludeRules,
  budget: Duration,
  limit: usize,
  max_visited: usize,
) -> Vec<Hit> {
  let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
  if words.is_empty() {
    return vec![];
  }
  let start = Instant::now();
  let mut found: Vec<Hit> = Vec::new();
  let mut visited = 0usize;
  let mut queue: std::collections::VecDeque<PathBuf> = roots.iter().cloned().collect();
  while let Some(dir) = queue.pop_front() {
    if start.elapsed() > budget || visited > max_visited || found.len() >= limit * 6 {
      break;
    }
    let Ok(rd) = std::fs::read_dir(&dir) else {
      continue;
    };
    for e in rd.flatten() {
      visited += 1;
      let name = e.file_name().to_string_lossy().to_string();
      let Ok(ft) = e.file_type() else { continue };
      if ft.is_dir() {
        if !rules.is_excluded(&name) {
          queue.push_back(e.path());
        }
      } else if matches(&words, &name) {
        found.push(Hit {
          name,
          path: e.path().to_string_lossy().to_string(),
          is_dir: false,
        });
      }
    }
  }
  let q = words[0].clone();
  found.sort_by_key(|h| {
    let n = h.name.to_lowercase();
    (!n.starts_with(&q), n.len())
  });
  found.truncate(limit);
  found
}

pub fn search(query: &str, rules: &ExcludeRules) -> Vec<Hit> {
  search_in(&roots(), query, rules, Duration::from_millis(1500), 20, 400_000)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn tmp(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("spotlight-fs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
  }

  #[test]
  fn finds_files_recursively_by_all_words_and_prefers_prefix() {
    let base = tmp("find");
    std::fs::create_dir_all(base.join("a/b/c/d/e/f/g")).unwrap();
    std::fs::write(base.join("Report Final.txt"), b"x").unwrap();
    std::fs::write(base.join("a/b/c/d/e/f/g/final report notes.md"), b"x").unwrap();
    std::fs::write(base.join("a/other.txt"), b"x").unwrap();
    let hits = search_in(
      std::slice::from_ref(&base),
      "report FINAL",
      &ExcludeRules::none(),
      Duration::from_secs(2),
      10,
      100_000,
    );
    let names: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(
      names,
      ["Report Final.txt", "final report notes.md"],
      "depth is unlimited"
    );
    assert!(
      search_in(
        std::slice::from_ref(&base),
        "",
        &ExcludeRules::none(),
        Duration::from_secs(1),
        10,
        100
      )
      .is_empty()
    );
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn lists_files_only_never_folders() {
    let base = tmp("files-only");
    std::fs::create_dir_all(base.join("budget")).unwrap();
    std::fs::write(base.join("budget/budget.xlsx"), b"x").unwrap();
    let hits = search_in(
      std::slice::from_ref(&base),
      "budget",
      &ExcludeRules::none(),
      Duration::from_secs(2),
      10,
      1000,
    );
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].is_dir);
    assert_eq!(hits[0].name, "budget.xlsx");
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn excluded_folders_are_not_entered() {
    let base = tmp("exclude");
    for d in ["node_modules/zzz", ".venv/lib", "proj/build", "proj/src"] {
      std::fs::create_dir_all(base.join(d)).unwrap();
      std::fs::write(base.join(d).join("final report.js"), b"x").unwrap();
    }
    let hits = search_in(
      std::slice::from_ref(&base),
      "final report",
      &ExcludeRules::builtin(),
      Duration::from_secs(2),
      10,
      1000,
    );
    assert_eq!(hits.len(), 1, "only proj/src is searched: {hits:?}");
    assert!(hits[0].path.contains("src"));
    let all = search_in(
      std::slice::from_ref(&base),
      "final report",
      &ExcludeRules::none(),
      Duration::from_secs(2),
      10,
      1000,
    );
    assert_eq!(all.len(), 4);
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn exclude_rules_parse_comments_wildcards_and_case() {
    let r = ExcludeRules::parse("# note\n\nNode_Modules\n.*\n*_cache\nbuild_*\n*\n");
    assert!(r.is_excluded("node_modules"));
    assert!(r.is_excluded("NODE_MODULES"));
    assert!(r.is_excluded(".venv"));
    assert!(r.is_excluded("pip_cache"));
    assert!(r.is_excluded("build_x86"));
    assert!(!r.is_excluded("src"));
    assert!(!r.is_excluded("documents"), "a lone * must not exclude everything");
  }

  #[test]
  fn builtin_rules_cover_the_usual_build_and_env_folders() {
    let r = ExcludeRules::builtin();
    for d in [
      "node_modules",
      ".venv",
      "venv",
      "target",
      "build",
      "dist",
      "__pycache__",
      ".git",
      "AppData",
    ] {
      assert!(r.is_excluded(d), "{d} should be excluded by default");
    }
    assert!(!r.is_excluded("Documents"));
  }

  #[test]
  fn missing_exclude_file_is_seeded_with_the_defaults() {
    let base = tmp("seed");
    let file = base.join("cfg").join("search_exclude.txt");
    assert_eq!(ExcludeRules::load_or_seed(&file), ExcludeRules::builtin());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), DEFAULT_EXCLUDE_TEXT);
    std::fs::write(&file, "only_me\n").unwrap();
    let r = ExcludeRules::load_or_seed(&file);
    assert!(r.is_excluded("only_me") && !r.is_excluded("node_modules"));
    let _ = std::fs::remove_dir_all(&base);
  }
}
