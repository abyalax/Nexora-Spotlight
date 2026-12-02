use super::*;
use super::{action_title, app_shortcut_stem, clip_time, exclude_file, url_encode};
use std::collections::HashSet;

/// Generation of the newest file search; older searches see they are stale and stop.
static LATEST_FILES_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Pause in typing before a file search starts.
const FILE_DEBOUNCE_MS: u64 = 140;

impl Spot {
  /// App suggestions: paths listed in the optional `pins.txt` and `recents.txt` of the config dir (one per line), then the
  /// rest A-Z.
  pub(super) fn suggestions(&self) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let key = |p: &str| p.replace('/', "\\").to_lowercase();
    for f in ["pins.txt", "recents.txt"] {
      let text = std::fs::read_to_string(paths::config_dir().join(f)).unwrap_or_default();
      for line in text.lines() {
        let p = key(line.split('\t').next().unwrap_or("").trim());
        if p.is_empty() {
          continue;
        }
        if let Some(i) = self.apps.iter().position(|a| key(&a.path) == p)
          && !out.contains(&i)
        {
          out.push(i);
        }
        if out.len() >= COLS {
          return out;
        }
      }
    }
    let mut rest: Vec<usize> = (0..self.apps.len()).filter(|i| !out.contains(i)).collect();
    rest.sort_by_key(|&i| self.apps[i].name.to_lowercase());
    out.extend(rest.into_iter().take(COLS - out.len()));
    out
  }

  pub(super) fn rebuild_rows(&mut self) {
    self.rows.clear();
    self.headers.clear();
    self.sections.clear();
    self.sel = 0;
    self.scroll = 0;
    if self.icon_edit.is_some() {
      self.rebuild_icon_rows();
      return;
    }
    let q = self.query.trim().to_string();
    match self.mode {
      Mode::Search => {
        if q.is_empty() {
          return;
        }
        let f = self.filter;
        if f.is_none()
          && let Some(v) = search::eval(&q)
        {
          self.rows.push(Row {
            kind: RKind::Calc,
            title: format!("= {}", search::format_number(v)),
            sub: "Calculator result".to_string(),
            path: String::new(),
          });
        }
        // System destinations (Settings pages, Recycle Bin ...). A strong match goes above the apps.
        let (sys, sys_top) = if f.is_none() {
          system_items::rank(&q, 3)
        } else {
          (vec![], 0)
        };
        let push_sys = |rows: &mut Vec<Row>| {
          for &i in &sys {
            let it = &system_items::ITEMS[i];
            rows.push(Row {
              kind: RKind::System,
              title: it.title.to_string(),
              sub: "System".to_string(),
              path: it.target.to_string(),
            });
          }
        };
        if sys_top >= 800 {
          push_sys(&mut self.rows);
        }
        // The same app or file is never suggested twice, however many shortcuts or searches turn it up.
        let app_names: HashSet<String> = self.names.iter().map(|n| n.to_lowercase()).collect();
        if f.is_none() || f == Some(Filter::Apps) {
          let mut seen: HashSet<String> = HashSet::new();
          let want = if f.is_some() { 8 } else { 5 };
          let ranked = search::rank(&q, &self.names, want + 8);
          for i in ranked
            .into_iter()
            .filter(|&i| seen.insert(self.apps[i].name.to_lowercase()))
            .take(want)
          {
            self.rows.push(Row {
              kind: RKind::App,
              title: self.apps[i].name.clone(),
              sub: "Applications".to_string(),
              path: self.apps[i].path.clone(),
            });
          }
        }
        if sys_top < 800 {
          push_sys(&mut self.rows);
        }
        if f.is_none() || f == Some(Filter::Files) {
          let mut seen: HashSet<String> = HashSet::new();
          let fresh = |h: &&Hit| {
            seen.insert(h.path.to_lowercase()) && app_shortcut_stem(&h.path).is_none_or(|s| !app_names.contains(&s))
          };
          // The backend puts at most one folder first; it gets its own slot so it never costs a file row.
          let lead = usize::from(self.files.first().is_some_and(|h| h.is_dir));
          let shown: Vec<Hit> = self
            .files
            .iter()
            .filter(fresh)
            .take(lead + if f.is_some() { 8 } else { 3 })
            .cloned()
            .collect();
          for h in shown.iter() {
            self.rows.push(Row {
              kind: RKind::File,
              title: h.name.clone(),
              sub: h.path.clone(),
              path: h.path.clone(),
            });
          }
        }
        if f.is_none() {
          self.rows.push(Row {
            kind: RKind::Web,
            title: format!("Search the web for \"{}\"", q),
            sub: "Web search".to_string(),
            path: format!("https://www.google.com/search?q={}", url_encode(&q)),
          });
        }
        self.rows.truncate(9);
      }
      Mode::Apps if q.is_empty() => {
        let push = |rows: &mut Vec<Row>,
                    sections: &mut Vec<(String, std::ops::Range<usize>)>,
                    title: String,
                    idxs: Vec<usize>,
                    apps: &[App]| {
          if idxs.is_empty() {
            return;
          }
          let start = rows.len();
          for i in idxs {
            rows.push(Row {
              kind: RKind::App,
              title: apps[i].name.clone(),
              sub: String::new(),
              path: apps[i].path.clone(),
            });
          }
          sections.push((title, start..rows.len()));
        };
        let (mut rows, mut sections) = (Vec::new(), Vec::new());
        let sugg = self.suggestions();
        push(&mut rows, &mut sections, "Suggestions".to_string(), sugg, &self.apps);
        for c in appcat::ALL {
          let mut v: Vec<usize> = (0..self.apps.len())
            .filter(|&i| appcat::guess(&self.apps[i].name, &self.apps[i].path) == c)
            .collect();
          v.sort_by_key(|&i| self.apps[i].name.to_lowercase());
          push(&mut rows, &mut sections, c.title().to_string(), v, &self.apps);
        }
        self.rows = rows;
        self.sections = sections;
        if self.expanded.len() != self.sections.len() {
          self.expanded = vec![false; self.sections.len()];
        }
      }
      Mode::Apps => {
        let mut seen: HashSet<String> = HashSet::new();
        for i in search::rank(&q, &self.names, 200) {
          let a = &self.apps[i];
          if !seen.insert(a.name.to_lowercase()) {
            continue;
          }
          self.rows.push(Row {
            kind: RKind::App,
            title: a.name.clone(),
            sub: String::new(),
            path: a.path.clone(),
          });
        }
      }
      Mode::Files => {
        let app_names: HashSet<String> = self.names.iter().map(|n| n.to_lowercase()).collect();
        let mut seen: HashSet<String> = HashSet::new();
        for h in self.files.iter().filter(|h| {
          of_type(&h.path, self.ftype)
            && seen.insert(h.path.to_lowercase())
            && app_shortcut_stem(&h.path).is_none_or(|s| !app_names.contains(&s))
        }) {
          self.rows.push(Row {
            kind: RKind::File,
            title: h.name.clone(),
            sub: h.path.clone(),
            path: h.path.clone(),
          });
        }
      }
      Mode::Actions => {
        if q.is_empty() {
          self.headers.push((0, "Suggestions".to_string()));
          let n = ACTIONS.len().min(5);
          for i in 0..n {
            self.rows.push(self.action_row(i));
          }
          let mut rest: Vec<usize> = (n..ACTIONS.len()).collect();
          rest.sort_by_key(|&i| ACTIONS[i].app.to_lowercase());
          let mut last = String::new();
          for i in rest {
            let app = ACTIONS[i].app.to_string();
            if app != last {
              self.headers.push((self.rows.len(), app.clone()));
              last = app;
            }
            self.rows.push(self.action_row(i));
          }
        } else {
          let titles = |a: &model::ActionDef| action_title(a);
          for i in model::rank_actions(ACTIONS, &q, &self.quick, &titles) {
            self.rows.push(self.action_row(i));
          }
        }
      }
      Mode::Clipboard => {
        let ql = q.to_lowercase();
        for e in clipboard::history() {
          if ql.is_empty() || e.text.to_lowercase().contains(&ql) {
            let first = e.text.lines().next().unwrap_or("").trim().to_string();
            let sub = format!("{} \u{00B7} {} {}", "text", "Copied", clip_time(e.at));
            self.rows.push(Row {
              kind: RKind::Clip,
              title: first,
              sub,
              path: e.text.clone(),
            });
          }
        }
      }
    }
  }

  pub(super) fn request_files(&mut self) {
    let q = self.query.trim().to_string();
    // The counter is process-wide, so a search of a previous panel session can never look current.
    self.files_gen = LATEST_FILES_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if q.chars().count() < 2 {
      self.files.clear();
      return;
    }
    let (r#gen, shared) = (self.files_gen, self.shared_files.clone());
    let h = CTL
      .with(|c| c.borrow().as_ref().map(|c| c.hwnd.0 as isize))
      .unwrap_or(0);
    std::thread::spawn(move || {
      use std::sync::atomic::Ordering::Relaxed;
      // Debounce: wait for the typing to pause. A newer keystroke bumps the latest generation and this one quits.
      std::thread::sleep(std::time::Duration::from_millis(FILE_DEBOUNCE_MS));
      let stale = || LATEST_FILES_GEN.load(Relaxed) != r#gen;
      if stale() {
        return;
      }
      let rules = filesearch::ExcludeRules::load_or_seed(&exclude_file());
      let hits = filesearch::search_cancellable(&q, &rules, &stale);
      if stale() {
        return;
      }
      {
        let mut g = shared.lock().unwrap();
        if r#gen >= g.0 {
          *g = (r#gen, hits);
        }
      }
      unsafe {
        let _ = PostMessageW(Some(HWND(h as *mut _)), WM_FILES, WPARAM(0), LPARAM(0));
      }
    });
  }

  pub(super) fn take_files(&mut self) -> bool {
    let g = self.shared_files.lock().unwrap();
    if g.0 == self.files_gen && g.0 != 0 {
      self.files = g.1.clone();
      true
    } else {
      false
    }
  }

  pub(super) fn action_row(&self, i: usize) -> Row {
    let a = &ACTIONS[i];
    Row {
      kind: RKind::Action(i),
      title: action_title(a),
      sub: a.app.to_string(),
      path: a.id.to_string(),
    }
  }
}
