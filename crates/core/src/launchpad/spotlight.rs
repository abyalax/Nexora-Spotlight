use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
  Search,
  Apps,
  Files,
  Actions,
  Clipboard,
}

impl Mode {
  pub fn from_digit(d: u32) -> Option<Mode> {
    match d {
      1 => Some(Mode::Apps),
      2 => Some(Mode::Files),
      3 => Some(Mode::Actions),
      4 => Some(Mode::Clipboard),
      _ => None,
    }
  }

  pub fn digit(self) -> u32 {
    match self {
      Mode::Search => 0,
      Mode::Apps => 1,
      Mode::Files => 2,
      Mode::Actions => 3,
      Mode::Clipboard => 4,
    }
  }

  pub fn title(self) -> &'static str {
    match self {
      Mode::Search => "Quick Search",
      Mode::Apps => "Applications",
      Mode::Files => "Files",
      Mode::Actions => "Actions",
      Mode::Clipboard => "Clipboard",
    }
  }
}

pub struct ActionDef {
  pub id: &'static str,
  pub title: &'static str,
  pub app: &'static str,
  pub default_key: &'static str,
}

/// Intentionally empty: the Actions tab is a placeholder until the automation feature lands.
pub const ACTIONS: &[ActionDef] = &[];

pub fn parse_quick_keys(actions: &[ActionDef], text: &str) -> HashMap<String, String> {
  let mut m = HashMap::new();
  for line in text.lines() {
    let Some((id, key)) = line.split_once('=') else {
      continue;
    };
    let (id, key) = (id.trim(), key.trim().to_lowercase());
    if actions.iter().any(|a| a.id == id) && key.chars().all(|c| c.is_ascii_alphanumeric()) && key.len() <= 6 {
      m.insert(id.to_string(), key);
    }
  }
  m
}

pub fn quick_keys_to_text(m: &HashMap<String, String>) -> String {
  let mut lines: Vec<String> = m.iter().map(|(k, v)| format!("{k}={v}")).collect();
  lines.sort();
  lines.join("\n")
}

pub fn key_of<'a>(a: &'a ActionDef, user: &'a HashMap<String, String>) -> &'a str {
  user.get(a.id).map(|s| s.as_str()).unwrap_or(a.default_key)
}

pub fn rank_actions(
  actions: &[ActionDef],
  query: &str,
  user: &HashMap<String, String>,
  titles: &dyn Fn(&ActionDef) -> String,
) -> Vec<usize> {
  let q = query.trim().to_lowercase();
  if q.is_empty() {
    return (0..actions.len()).collect();
  }
  let mut scored: Vec<(u32, usize)> = Vec::new();
  for (i, a) in actions.iter().enumerate() {
    let key = key_of(a, user);
    let title = titles(a).to_lowercase();
    let app = a.app.to_lowercase();
    let s = if !key.is_empty() && key == q {
      0
    } else if title.starts_with(&q) {
      1
    } else if title.split_whitespace().any(|w| w.starts_with(&q)) {
      2
    } else if title.contains(&q) || app.contains(&q) {
      3
    } else {
      continue;
    };
    scored.push((s, i));
  }
  scored.sort();
  scored.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Fixture for the generic action helpers; the shipped `ACTIONS` list is empty.
  const FIXTURE: &[ActionDef] = &[
    ActionDef {
      id: "note",
      title: "Create Note",
      app: "Notepad",
      default_key: "nn",
    },
    ActionDef {
      id: "lock",
      title: "Lock Screen",
      app: "System",
      default_key: "lk",
    },
    ActionDef {
      id: "settings",
      title: "Open Windows Settings",
      app: "Settings",
      default_key: "st",
    },
  ];

  fn title(a: &ActionDef) -> String {
    a.title.to_string()
  }

  #[test]
  fn digits_map_to_modes_like_cmd_1_to_4() {
    assert_eq!(Mode::from_digit(1), Some(Mode::Apps));
    assert_eq!(Mode::from_digit(4), Some(Mode::Clipboard));
    assert_eq!(Mode::from_digit(0), None);
    assert_eq!(Mode::Actions.digit(), 3);
  }

  #[test]
  fn shipped_action_list_is_an_empty_placeholder() {
    assert!(ACTIONS.is_empty());
    assert!(rank_actions(ACTIONS, "", &HashMap::new(), &title).is_empty());
  }

  #[test]
  fn quick_keys_parse_validate_and_round_trip() {
    let m = parse_quick_keys(FIXTURE, "note=NN\nbogus=zz\nlock=l k\nsettings=toolongkey\n\nlock=lk");
    assert_eq!(m.get("note").map(|s| s.as_str()), Some("nn"));
    assert!(!m.contains_key("bogus"));
    assert_eq!(
      m.get("lock").map(|s| s.as_str()),
      Some("lk"),
      "the invalid 'l k' line is skipped"
    );
    assert!(!m.contains_key("settings"), "too long");
    let t = quick_keys_to_text(&m);
    assert_eq!(parse_quick_keys(FIXTURE, &t), m);
  }

  #[test]
  fn exact_quick_key_comes_first_then_prefix_then_contains() {
    let user = HashMap::new();
    let r = rank_actions(FIXTURE, "nn", &user, &title);
    assert_eq!(FIXTURE[r[0]].id, "note");
    let r = rank_actions(FIXTURE, "lock", &user, &title);
    assert_eq!(FIXTURE[r[0]].id, "lock");
    let r = rank_actions(FIXTURE, "settings", &user, &title);
    assert!(r.iter().any(|i| FIXTURE[*i].id == "settings"));
    assert_eq!(rank_actions(FIXTURE, "", &user, &title).len(), FIXTURE.len());
    assert!(rank_actions(FIXTURE, "zzzzqq", &user, &title).is_empty());
  }

  #[test]
  fn user_key_overrides_default() {
    let mut user = HashMap::new();
    user.insert("lock".to_string(), "xx".to_string());
    let a = FIXTURE.iter().find(|a| a.id == "lock").unwrap();
    assert_eq!(key_of(a, &user), "xx");
    let b = FIXTURE.iter().find(|a| a.id == "note").unwrap();
    assert_eq!(key_of(b, &user), "nn");
    assert_eq!(FIXTURE[rank_actions(FIXTURE, "xx", &user, &title)[0]].id, "lock");
  }
}
