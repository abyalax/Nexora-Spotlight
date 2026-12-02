use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
  pub name: String,
  pub path: String,
  pub is_dir: bool,
}

/// Marker line of the current default rules. A `search_exclude.txt` written by an older build lacks it and gets the
/// new file-type rules appended once (see [`ExcludeRules::upgrade_text`]), so its own edits are kept.
pub const DEFAULTS_MARKER: &str = "# defaults: 2";

/// File types skipped by default. Appended to older exclude files by [`ExcludeRules::upgrade_text`].
const DEFAULT_FILE_RULES: &str = "\
# File types that file search skips (write `*.ext`, one per line). Delete a line to search that type again.
*.exe
*.dll
*.py
*.ts
*.js
*.html
";

/// Seeded into the config directory the first time a search runs, so the user has something to edit.
pub const DEFAULT_EXCLUDE_TEXT: &str = "\
# defaults: 2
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

# File types that file search skips (write `*.ext`, one per line). Delete a line to search that type again.
*.exe
*.dll
*.py
*.ts
*.js
*.html
";

/// Folder-name rules that decide which directories the recursive search skips.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExcludeRules {
  names: Vec<String>,
  prefixes: Vec<String>,
  suffixes: Vec<String>,
  /// File extensions without the dot, from `*.ext` rules.
  exts: Vec<String>,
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
      if let Some(ext) = rule.strip_prefix("*.")
        && !ext.is_empty()
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
      {
        rules.exts.push(ext.to_string());
      } else if let Some(prefix) = rule.strip_suffix('*') {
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

  /// The text of an exclude file written by an older build, with the current file-type rules appended once. Returns
  /// `None` when the file already carries [`DEFAULTS_MARKER`]. Nothing the user wrote is removed or reordered.
  pub fn upgrade_text(text: &str) -> Option<String> {
    if text.lines().any(|l| l.trim() == DEFAULTS_MARKER) {
      return None;
    }
    let mut out = text.trim_end().to_string();
    out.push_str("\n\n");
    out.push_str(DEFAULTS_MARKER);
    out.push('\n');
    out.push_str(DEFAULT_FILE_RULES);
    Some(out)
  }

  /// Reads the exclude file at `path`. A missing file is created from the defaults; a file from an older build gets
  /// the new file-type rules appended once; an unreadable one falls back to the defaults without touching it.
  pub fn load_or_seed(path: &Path) -> Self {
    match std::fs::read_to_string(path) {
      Ok(text) => match Self::upgrade_text(&text) {
        Some(up) => {
          let _ = std::fs::write(path, &up);
          Self::parse(&up)
        }
        None => Self::parse(&text),
      },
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

  /// True when `file_name` has an extension named by a `*.ext` rule (case-insensitive).
  pub fn is_file_excluded(&self, file_name: &str) -> bool {
    if self.exts.is_empty() {
      return false;
    }
    match file_name.rsplit_once('.') {
      Some((stem, ext)) if !stem.is_empty() => {
        let ext = ext.to_lowercase();
        self.exts.contains(&ext)
      }
      _ => false,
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

/// Folder hits kept while walking. Folders never stop the walk early, so they cannot crowd out files.
const MAX_DIR_HITS: usize = 32;

/// Breadth-first, so shallow entries are found first. Returns files and folders whose name contains every word of
/// the query; folders that the exclude rules skip are neither entered nor listed, and no path is returned twice.
/// Files come first; at most one folder (the best match) is returned, and it sits at the very top.
/// Stops at `budget` or after `max_visited` entries, whichever comes first.
pub fn search_in(
  roots: &[PathBuf],
  query: &str,
  rules: &ExcludeRules,
  budget: Duration,
  limit: usize,
  max_visited: usize,
) -> Vec<Hit> {
  search_in_cancellable(roots, query, rules, budget, limit, max_visited, &|| false)
}

/// Same as [`search_in`], but stops as soon as `cancelled()` returns true. Typing another character cancels the walk
/// of the previous query, so stale searches never keep the disk and CPU busy.
pub fn search_in_cancellable(
  roots: &[PathBuf],
  query: &str,
  rules: &ExcludeRules,
  budget: Duration,
  limit: usize,
  max_visited: usize,
  cancelled: &dyn Fn() -> bool,
) -> Vec<Hit> {
  let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
  if words.is_empty() {
    return vec![];
  }
  let start = Instant::now();
  let mut files: Vec<Hit> = Vec::new();
  let mut dirs: Vec<Hit> = Vec::new();
  let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
  let mut visited = 0usize;
  let mut queue: std::collections::VecDeque<PathBuf> = roots.iter().cloned().collect();
  while let Some(dir) = queue.pop_front() {
    if start.elapsed() > budget || visited > max_visited || files.len() >= limit * 6 || cancelled() {
      break;
    }
    let Ok(rd) = std::fs::read_dir(&dir) else {
      continue;
    };
    for e in rd.flatten() {
      visited += 1;
      let name = e.file_name().to_string_lossy().to_string();
      let Ok(ft) = e.file_type() else { continue };
      let is_dir = ft.is_dir();
      if is_dir && rules.is_excluded(&name) {
        continue;
      }
      if is_dir {
        queue.push_back(e.path());
      }
      if matches(&words, &name) && (is_dir || !rules.is_file_excluded(&name)) {
        if cancelled() {
          return vec![];
        }
        let path = e.path().to_string_lossy().to_string();
        if seen.insert(path.to_lowercase()) {
          if is_dir {
            if dirs.len() < MAX_DIR_HITS {
              dirs.push(Hit { name, path, is_dir });
            }
          } else {
            files.push(Hit { name, path, is_dir });
          }
        }
      }
    }
  }
  let q = words[0].clone();
  let rank = |h: &Hit| {
    let n = h.name.to_lowercase();
    (!n.starts_with(&q), n.len())
  };
  files.sort_by_key(rank);
  dirs.sort_by_key(rank);
  dirs.truncate(1);
  let mut found = dirs;
  found.extend(files);
  found.truncate(limit);
  found
}

pub fn search(query: &str, rules: &ExcludeRules) -> Vec<Hit> {
  search_cancellable(query, rules, &|| false)
}

pub fn search_cancellable(query: &str, rules: &ExcludeRules, cancelled: &dyn Fn() -> bool) -> Vec<Hit> {
  search_in_cancellable(&roots(), query, rules, Duration::from_millis(1200), 20, 400_000, cancelled)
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
  fn lists_folders_and_files_and_never_an_excluded_folder() {
    let base = tmp("folders");
    std::fs::create_dir_all(base.join("budget")).unwrap();
    std::fs::create_dir_all(base.join("node_modules/budget-lib")).unwrap();
    std::fs::write(base.join("budget/budget.xlsx"), b"x").unwrap();
    let hits = search_in(
      std::slice::from_ref(&base),
      "budget",
      &ExcludeRules::builtin(),
      Duration::from_secs(2),
      10,
      1000,
    );
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert!(hits.iter().any(|h| h.is_dir && h.name == "budget"));
    assert!(hits.iter().any(|h| !h.is_dir && h.name == "budget.xlsx"));
    assert!(hits.iter().all(|h| !h.path.contains("node_modules")));
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn files_win_over_folders_and_only_one_folder_leads() {
    let base = tmp("order");
    for d in ["Draft", "Draft Archive", "Draft Old", "docs/Draft Backup"] {
      std::fs::create_dir_all(base.join(d)).unwrap();
    }
    for f in ["Draft thesis.docx", "Draft notes.docx", "docs/Draft letter.doc"] {
      std::fs::write(base.join(f), b"x").unwrap();
    }
    let hits = search_in(
      std::slice::from_ref(&base),
      "draft",
      &ExcludeRules::none(),
      Duration::from_secs(2),
      10,
      1000,
    );
    assert!(hits[0].is_dir && hits[0].name == "Draft", "{hits:?}");
    assert_eq!(hits.iter().filter(|h| h.is_dir).count(), 1, "{hits:?}");
    assert_eq!(hits.len(), 4, "one folder and all three files: {hits:?}");
    assert!(hits[1..].iter().all(|h| !h.is_dir));
    // Many matching folders must not push the files out of a small limit.
    let tight = search_in(
      std::slice::from_ref(&base),
      "draft",
      &ExcludeRules::none(),
      Duration::from_secs(2),
      2,
      1000,
    );
    assert_eq!(tight.len(), 2);
    assert!(tight[0].is_dir && !tight[1].is_dir, "{tight:?}");
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn the_same_path_is_never_listed_twice() {
    let base = tmp("dupes");
    std::fs::create_dir_all(base.join("Report")).unwrap();
    std::fs::write(base.join("Report/report.txt"), b"x").unwrap();
    // Overlapping roots (a folder and its parent) walk the same entries twice.
    let roots = [base.clone(), base.join("Report"), base.clone()];
    let hits = search_in(
      &roots,
      "report",
      &ExcludeRules::none(),
      Duration::from_secs(2),
      10,
      1000,
    );
    let mut paths: Vec<String> = hits.iter().map(|h| h.path.to_lowercase()).collect();
    let n = paths.len();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), n, "{hits:?}");
    assert_eq!(n, 2);
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn excluded_folders_are_not_entered() {
    let base = tmp("exclude");
    for d in ["node_modules/zzz", ".venv/lib", "proj/build", "proj/src"] {
      std::fs::create_dir_all(base.join(d)).unwrap();
      std::fs::write(base.join(d).join("final report.txt"), b"x").unwrap();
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

  #[test]
  fn default_file_types_are_skipped_but_documents_are_not() {
    let r = ExcludeRules::builtin();
    for f in ["a.exe", "B.DLL", "script.py", "app.ts", "main.js", "index.html"] {
      assert!(r.is_file_excluded(f), "{f} should be excluded by default");
    }
    for f in [
      "report.pdf",
      "notes.txt",
      "thesis.docx",
      "photo.png",
      "exe",
      ".js",
      "dll.txt",
    ] {
      assert!(!r.is_file_excluded(f), "{f} should still be searchable");
    }
    assert!(!ExcludeRules::none().is_file_excluded("a.exe"));
    // `*.ext` is a file rule, it must not turn into a folder-suffix rule.
    assert!(!r.is_excluded("v1.exe"));
  }

  #[test]
  fn search_skips_excluded_file_types() {
    let base = tmp("types");
    for f in [
      "final report.txt",
      "final report.exe",
      "final report.html",
      "final report.py",
    ] {
      std::fs::write(base.join(f), b"x").unwrap();
    }
    let hits = search_in(
      std::slice::from_ref(&base),
      "final report",
      &ExcludeRules::builtin(),
      Duration::from_secs(2),
      10,
      1000,
    );
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].name, "final report.txt");
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn old_exclude_file_is_upgraded_once_and_keeps_user_rules() {
    let old = "# mine\nnode_modules\nmy_private\n";
    let up = ExcludeRules::upgrade_text(old).expect("old file has no marker");
    assert!(up.starts_with("# mine\nnode_modules\nmy_private"));
    assert!(ExcludeRules::upgrade_text(&up).is_none(), "second pass changes nothing");
    let r = ExcludeRules::parse(&up);
    assert!(r.is_excluded("my_private") && r.is_file_excluded("x.dll"));
    // Removing a default line after the upgrade sticks.
    let edited = up.replace("*.html\n", "");
    assert!(ExcludeRules::upgrade_text(&edited).is_none());
    assert!(!ExcludeRules::parse(&edited).is_file_excluded("a.html"));

    let base = tmp("upgrade");
    let file = base.join("search_exclude.txt");
    std::fs::write(&file, old).unwrap();
    let r = ExcludeRules::load_or_seed(&file);
    assert!(r.is_file_excluded("a.js") && r.is_excluded("my_private"));
    assert!(std::fs::read_to_string(&file).unwrap().contains(DEFAULTS_MARKER));
    let _ = std::fs::remove_dir_all(&base);
  }

  #[test]
  fn seeded_text_and_upgrade_text_define_the_same_file_types() {
    let seeded = ExcludeRules::builtin();
    let upgraded = ExcludeRules::parse(&ExcludeRules::upgrade_text("").unwrap());
    assert_eq!(seeded.exts, upgraded.exts);
  }
}
