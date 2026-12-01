//! Per-app icon choices (`icon_overrides.txt`): which image replaces the icon of which app.
//!
//! One entry per line, `app path<TAB>image`. The app path is normalised (`/` -> `\\`, lower case) so the same app is
//! found however its path was spelled. An image inside the icon pack folder is stored as `pack:relative\\path.png`,
//! so the file keeps working when the folder moves (for example when `%APPDATA%` is on another drive).

use std::collections::BTreeMap;

const PACK_PREFIX: &str = "pack:";

/// Normalised key of an app path.
pub fn key(app_path: &str) -> String {
  app_path.replace('/', "\\").to_lowercase()
}

/// Parses the file. Blank lines, `#` comments and lines without a tab are ignored; the last entry for an app wins.
pub fn parse(text: &str) -> BTreeMap<String, String> {
  let mut map = BTreeMap::new();
  for line in text.lines() {
    if line.trim().is_empty() || line.trim_start().starts_with('#') {
      continue;
    }
    let Some((app, image)) = line.split_once('\t') else {
      continue;
    };
    let (app, image) = (app.trim(), image.trim());
    if !app.is_empty() && !image.is_empty() {
      map.insert(key(app), image.to_string());
    }
  }
  map
}

pub fn to_text(map: &BTreeMap<String, String>) -> String {
  let mut out = String::from(
    "# app path<TAB>icon image. Edit with F2 in Spotlight, or delete a line to go back to the automatic icon.\n",
  );
  for (app, image) in map {
    out.push_str(app);
    out.push('\t');
    out.push_str(image);
    out.push('\n');
  }
  out
}

/// `image` as it is written to the file: relative to `pack_dir` (as `pack:...`) when it lives inside it.
pub fn to_ref(image: &str, pack_dir: &str) -> String {
  let (img, dir) = (image.replace('/', "\\"), pack_dir.replace('/', "\\"));
  let dir = dir.trim_end_matches('\\');
  if !dir.is_empty()
    && img.len() > dir.len() + 1
    && img[..dir.len()].eq_ignore_ascii_case(dir)
    && img.as_bytes()[dir.len()] == b'\\'
  {
    format!("{PACK_PREFIX}{}", &img[dir.len() + 1..])
  } else {
    image.to_string()
  }
}

/// Inverse of [`to_ref`]: the full path of a stored image.
pub fn from_ref(stored: &str, pack_dir: &str) -> String {
  match stored.strip_prefix(PACK_PREFIX) {
    Some(rel) => format!("{}\\{}", pack_dir.trim_end_matches(['\\', '/']), rel),
    None => stored.to_string(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn round_trip_and_normalised_keys() {
    let mut m = BTreeMap::new();
    m.insert(key("C:/Apps/Foo.exe"), "pack:Extra\\Chrome.png".to_string());
    m.insert(key("shell:AppsFolder\\X!App"), "D:\\my icons\\x.png".to_string());
    let text = to_text(&m);
    assert_eq!(parse(&text), m);
    assert!(parse(&text).contains_key("c:\\apps\\foo.exe"));
  }

  #[test]
  fn garbage_comments_and_blank_lines_are_ignored_and_last_wins() {
    let m = parse("# c\n\nno tab here\n\tonly image\nonly app\t\nC:\\a.exe\tone.png\nc:\\A.EXE\ttwo.png\n");
    assert_eq!(m.len(), 1);
    assert_eq!(m["c:\\a.exe"], "two.png");
  }

  #[test]
  fn images_inside_the_pack_are_stored_relative() {
    let dir = "C:\\Users\\a\\AppData\\Roaming\\nexora\\icons";
    let img = "C:\\Users\\a\\AppData\\Roaming\\nexora\\icons\\Extra\\Chrome.png";
    let stored = to_ref(img, dir);
    assert_eq!(stored, "pack:Extra\\Chrome.png");
    assert_eq!(from_ref(&stored, dir), img);
    assert_eq!(from_ref(&stored, &format!("{dir}\\")), img, "trailing slash is fine");
    assert_eq!(to_ref("D:\\mine\\x.png", dir), "D:\\mine\\x.png");
    assert_eq!(from_ref("D:\\mine\\x.png", dir), "D:\\mine\\x.png");
    assert_eq!(
      to_ref("C:\\Users\\a\\AppData\\Roaming\\nexora\\icons2\\x.png", dir),
      "C:\\Users\\a\\AppData\\Roaming\\nexora\\icons2\\x.png"
    );
  }
}
