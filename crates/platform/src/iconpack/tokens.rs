//! Name tokenising and scoring.

/// Words in icon file names that say nothing about which app the icon is for.
const NOISE: &[&str] = &[
  "icon",
  "icons",
  "wshadow",
  "shadow",
  "regular",
  "rgular",
  "night",
  "mode",
  "nightmode",
  "big",
  "sur",
  "bigsur",
  "macos",
  "alternative",
  "alterntavie",
  "altern",
  "alternate",
  "alt",
  "maiguris",
  "maiguris02",
  "wpaper",
  "new",
  "classic",
  "colored",
  "black",
  "white",
  "2x",
  "app",
  "desktop",
];

/// Vendor words: sharing only these (`Adobe`, `Microsoft`) is not a match.
const VENDORS: &[&str] = &[
  "adobe",
  "microsoft",
  "google",
  "apple",
  "windows",
  "office",
  "ms",
  "mac",
];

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

pub(super) fn variant_rank(stem: &str) -> u8 {
  let s = stem.to_lowercase();
  let mut r = 0;
  for (needle, cost) in [
    ("wshadow", 1),
    ("night", 2),
    ("altern", 1),
    ("black", 1),
    ("white", 1),
    ("folder", 1),
  ] {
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
