//! Spotlight settings: the options read from `settings.cfg` and the glass [`Look`] they resolve to.
//!
//! The file is plain `key=value` lines. Unknown keys and bad values are ignored, numbers are clamped to their range,
//! and a missing file means defaults.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
  Auto,
  Light,
  Dark,
}

impl Theme {
  pub fn parse(s: &str) -> Option<Theme> {
    match s.trim().to_ascii_lowercase().as_str() {
      "auto" | "system" => Some(Theme::Auto),
      "light" => Some(Theme::Light),
      "dark" => Some(Theme::Dark),
      _ => None,
    }
  }

  pub fn key(self) -> &'static str {
    match self {
      Theme::Auto => "auto",
      Theme::Light => "light",
      Theme::Dark => "dark",
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlurStyle {
  Frosted,
  Clear,
  Vivid,
}

impl BlurStyle {
  pub fn parse(s: &str) -> Option<BlurStyle> {
    match s.trim().to_ascii_lowercase().as_str() {
      "frosted" => Some(BlurStyle::Frosted),
      "clear" => Some(BlurStyle::Clear),
      "vivid" => Some(BlurStyle::Vivid),
      _ => None,
    }
  }

  pub fn key(self) -> &'static str {
    match self {
      BlurStyle::Frosted => "frosted",
      BlurStyle::Clear => "clear",
      BlurStyle::Vivid => "vivid",
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
  Blur,
  Glass,
  Black,
}

impl Material {
  pub fn parse(s: &str) -> Option<Material> {
    match s.trim().to_ascii_lowercase().as_str() {
      "blur" | "frosted" | "translucent" => Some(Material::Blur),
      "glass" | "liquid" | "liquidglass" | "clear" | "transparent" => Some(Material::Glass),
      "black" | "opaque" => Some(Material::Black),
      _ => None,
    }
  }

  pub fn key(self) -> &'static str {
    match self {
      Material::Blur => "blur",
      Material::Glass => "glass",
      Material::Black => "black",
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconStyle {
  Default,
  Dark,
  Clear,
  Tinted,
}

impl IconStyle {
  pub fn parse(s: &str) -> Option<IconStyle> {
    match s.trim().to_ascii_lowercase().as_str() {
      "default" => Some(IconStyle::Default),
      "dark" => Some(IconStyle::Dark),
      "clear" => Some(IconStyle::Clear),
      "tinted" => Some(IconStyle::Tinted),
      _ => None,
    }
  }

  pub fn key(self) -> &'static str {
    match self {
      IconStyle::Default => "default",
      IconStyle::Dark => "dark",
      IconStyle::Clear => "clear",
      IconStyle::Tinted => "tinted",
    }
  }
}

/// `accent` value that follows the Windows accent colour.
pub const ACCENT_MULTI: u8 = 255;

pub const ACCENTS: [[u8; 3]; 8] = [
  [10, 132, 255],
  [175, 82, 222],
  [255, 55, 95],
  [255, 69, 58],
  [255, 149, 10],
  [255, 204, 0],
  [48, 209, 88],
  [142, 142, 147],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
  pub theme: Theme,
  pub material: Material,
  pub style: BlurStyle,
  /// Glass blur amount, 0-100.
  pub blur: u8,
  /// Glass transparency, 0-100.
  pub transparency: u8,
  pub refraction: bool,
  /// Index into [`ACCENTS`], or [`ACCENT_MULTI`].
  pub accent: u8,
  pub icon_style: IconStyle,
  pub icon_tint: u8,
  /// 0 = follow the theme, 1 = light icons, 2 = dark icons.
  pub icon_variant: u8,
  /// Draw a plate behind app icons.
  pub icon_plates: bool,
  /// Use the icon pack in `%APPDATA%\nexora\icons` instead of the Windows icons when it has a close match.
  pub icon_pack: bool,
  pub clock_24h: bool,
  pub clipboard_history: bool,
  /// 0 = none, 1 = Alt, 2 = Ctrl, 4 = Shift, 8 = Win.
  pub search_hotkey_mod: u8,
  /// Virtual-key code of the main hot key (32 = Space).
  pub search_hotkey_vk: u8,
  /// Window transparency, 0-100.
  pub search_transparency: u8,
  /// UI scale in percent, 50-200.
  pub search_scale: u16,
  /// 0 = 0.5x, 1 = 0.75x, 2 = 1.0x, 3 = 1.25x, 4 = 1.5x.
  pub search_anim_speed: u8,
}

impl Default for Settings {
  fn default() -> Self {
    Settings {
      theme: Theme::Auto,
      material: Material::Glass,
      style: BlurStyle::Clear,
      blur: 60,
      transparency: 50,
      refraction: true,
      accent: 0,
      icon_style: IconStyle::Default,
      icon_tint: 0,
      icon_variant: 0,
      icon_plates: true,
      icon_pack: true,
      clock_24h: true,
      clipboard_history: true,
      search_hotkey_mod: 1,
      search_hotkey_vk: 32,
      search_transparency: 88,
      search_scale: 100,
      search_anim_speed: 2,
    }
  }
}

fn parse_bool(v: &str) -> Option<bool> {
  match v.trim().to_ascii_lowercase().as_str() {
    "true" | "1" | "yes" | "on" => Some(true),
    "false" | "0" | "no" | "off" => Some(false),
    _ => None,
  }
}

fn parse_num(v: &str, min: u16, max: u16) -> Option<u16> {
  v.trim().parse::<u16>().ok().map(|n| n.clamp(min, max))
}

impl Settings {
  pub fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    for line in text.lines() {
      let Some((key, value)) = line.split_once('=') else {
        continue;
      };
      let (key, value) = (key.trim(), value.trim());
      match key {
        "theme" => s.theme = Theme::parse(value).unwrap_or(s.theme),
        "material" => s.material = Material::parse(value).unwrap_or(s.material),
        "style" => s.style = BlurStyle::parse(value).unwrap_or(s.style),
        "blur" => s.blur = parse_num(value, 0, 100).map_or(s.blur, |n| n as u8),
        "transparency" => s.transparency = parse_num(value, 0, 100).map_or(s.transparency, |n| n as u8),
        "refraction" => s.refraction = parse_bool(value).unwrap_or(s.refraction),
        "accent" => {
          s.accent = match value.parse::<u16>() {
            Ok(n) if n >= ACCENT_MULTI as u16 => ACCENT_MULTI,
            Ok(n) => n.min(ACCENTS.len() as u16 - 1) as u8,
            Err(_) => s.accent,
          }
        }
        "icon_style" => s.icon_style = IconStyle::parse(value).unwrap_or(s.icon_style),
        "icon_tint" => s.icon_tint = parse_num(value, 0, 255).map_or(s.icon_tint, |n| n as u8),
        "icon_variant" => s.icon_variant = parse_num(value, 0, 2).map_or(s.icon_variant, |n| n as u8),
        "icon_plates" => s.icon_plates = parse_bool(value).unwrap_or(s.icon_plates),
        "icon_pack" => s.icon_pack = parse_bool(value).unwrap_or(s.icon_pack),
        "clock_24h" => s.clock_24h = parse_bool(value).unwrap_or(s.clock_24h),
        "clipboard_history" => s.clipboard_history = parse_bool(value).unwrap_or(s.clipboard_history),
        "search_hotkey_mod" => {
          s.search_hotkey_mod = parse_num(value, 0, 8).map_or(s.search_hotkey_mod, |n| n as u8);
        }
        "search_hotkey_vk" => {
          s.search_hotkey_vk = parse_num(value, 0, 255).map_or(s.search_hotkey_vk, |n| n as u8);
        }
        "search_transparency" => {
          s.search_transparency = parse_num(value, 0, 100).map_or(s.search_transparency, |n| n as u8);
        }
        "search_scale" => s.search_scale = parse_num(value, 50, 200).unwrap_or(s.search_scale),
        "search_anim_speed" => {
          s.search_anim_speed = parse_num(value, 0, 4).map_or(s.search_anim_speed, |n| n as u8);
        }
        _ => {}
      }
    }
    s
  }

  pub fn serialize(&self) -> String {
    let mut out = String::new();
    let mut put = |k: &str, v: String| {
      out.push_str(k);
      out.push('=');
      out.push_str(&v);
      out.push('\n');
    };
    put("theme", self.theme.key().to_string());
    put("material", self.material.key().to_string());
    put("style", self.style.key().to_string());
    put("blur", self.blur.to_string());
    put("transparency", self.transparency.to_string());
    put("refraction", self.refraction.to_string());
    put("accent", self.accent.to_string());
    put("icon_style", self.icon_style.key().to_string());
    put("icon_tint", self.icon_tint.to_string());
    put("icon_variant", self.icon_variant.to_string());
    put("icon_plates", self.icon_plates.to_string());
    put("icon_pack", self.icon_pack.to_string());
    put("clock_24h", self.clock_24h.to_string());
    put("clipboard_history", self.clipboard_history.to_string());
    put("search_hotkey_mod", self.search_hotkey_mod.to_string());
    put("search_hotkey_vk", self.search_hotkey_vk.to_string());
    put("search_transparency", self.search_transparency.to_string());
    put("search_scale", self.search_scale.to_string());
    put("search_anim_speed", self.search_anim_speed.to_string());
    out
  }
}

/// Concrete glass parameters for one surface. Colours are `[A, R, G, B]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
  pub dark: bool,
  pub blur_sigma: f32,
  pub saturation: f32,
  pub tint: [u8; 4],
  pub rim: [u8; 4],
  pub solid: [u8; 4],
  pub highlight: f32,
  pub fg: [u8; 3],
  pub liquify: bool,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
  a + (b - a) * t
}

/// Resolves `s` (and whether Windows apps are in dark mode) into the [`Look`] of the Spotlight panel.
pub fn look(s: &Settings, system_dark: bool) -> Look {
  let material = s.material;
  let dark = match (material, s.theme) {
    (Material::Black, _) => true,
    (_, Theme::Auto) => system_dark,
    (_, Theme::Dark) => true,
    (_, Theme::Light) => false,
  };
  let b = s.blur.min(100) as f32 / 100.0;
  let t = s.transparency.min(100) as f32 / 100.0;
  let (sigma_k, sat) = match s.style {
    BlurStyle::Frosted => (1.0, 1.25),
    BlurStyle::Clear => (0.45, 1.05),
    BlurStyle::Vivid => (0.85, 1.9),
  };
  let mut blur_sigma = lerp(1.0, 40.0, b) * sigma_k;
  let mut saturation: f32 = sat;
  let (tr, tg, tb) = if dark { (20u8, 20u8, 24u8) } else { (255, 255, 255) };
  let a: f32;
  let highlight: f32;
  let fg = if dark { [255u8, 255, 255] } else { [24, 24, 28] };
  let (mut tr, mut tg, mut tb) = (tr, tg, tb);
  let rim: [u8; 4];
  let solid: [u8; 4];
  match material {
    Material::Glass => {
      a = if dark {
        lerp(120.0, 22.0, t)
      } else {
        lerp(80.0, 18.0, t)
      };
      if !dark {
        (tr, tg, tb) = (226, 231, 240);
      }
      blur_sigma = lerp(1.5, 7.0, b) * sigma_k;
      saturation = saturation.max(1.4);
      rim = [140, 255, 255, 255];
      solid = if dark {
        [235u8, 28, 28, 32]
      } else {
        [235, 238, 240, 246]
      };
      highlight = 0.35;
    }
    Material::Blur => {
      a = if dark {
        lerp(100.0, 30.0, t)
      } else {
        lerp(120.0, 40.0, t)
      };
      (tr, tg, tb) = if dark { (26, 28, 30) } else { (240, 242, 246) };
      blur_sigma = lerp(8.0, 36.0, b);
      saturation = 1.1;
      rim = if dark { [34, 255, 255, 255] } else { [60, 255, 255, 255] };
      solid = if dark {
        [235u8, 28, 28, 32]
      } else {
        [235, 238, 240, 246]
      };
      highlight = 0.2;
    }
    Material::Black => {
      (tr, tg, tb) = (10, 10, 12);
      a = lerp(255.0, 225.0, t);
      saturation = 1.0;
      blur_sigma *= 0.8;
      rim = [0, 255, 255, 255];
      solid = [255, 10, 10, 12];
      highlight = 0.0;
    }
  }
  let liquify = material == Material::Glass && s.refraction;
  Look {
    dark,
    blur_sigma,
    saturation,
    tint: [a.round() as u8, tr, tg, tb],
    rim,
    solid,
    highlight,
    fg,
    liquify,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn defaults_round_trip() {
    let s = Settings::default();
    assert_eq!(Settings::parse(&s.serialize()), s);
  }

  #[test]
  fn missing_file_and_garbage_mean_defaults() {
    assert_eq!(Settings::parse(""), Settings::default());
    assert_eq!(Settings::parse("no equals sign\n=\nfoo=bar\n"), Settings::default());
  }

  #[test]
  fn numbers_are_clamped_and_bad_values_ignored() {
    let s = Settings::parse("blur=900\nsearch_scale=10\nsearch_anim_speed=9\nsearch_transparency=abc\ntheme=nope\n");
    assert_eq!(s.blur, 100);
    assert_eq!(s.search_scale, 50);
    assert_eq!(s.search_anim_speed, 4);
    assert_eq!(s.search_transparency, Settings::default().search_transparency);
    assert_eq!(s.theme, Theme::Auto);
  }

  #[test]
  fn accent_clamps_to_palette_and_keeps_follow_system() {
    assert_eq!(Settings::parse("accent=9\n").accent, 7);
    assert_eq!(Settings::parse("accent=255\n").accent, ACCENT_MULTI);
  }

  #[test]
  fn icon_pack_defaults_on_and_can_be_switched_off() {
    assert!(Settings::default().icon_pack);
    let s = Settings::parse("icon_pack=false\n");
    assert!(!s.icon_pack);
    assert!(!Settings::parse(&s.serialize()).icon_pack);
  }

  #[test]
  fn hotkey_keys_parse() {
    let s = Settings::parse("search_hotkey_mod=2\nsearch_hotkey_vk=71\n");
    assert_eq!((s.search_hotkey_mod, s.search_hotkey_vk), (2, 71));
  }

  #[test]
  fn look_follows_theme_and_black_is_always_dark() {
    let s = Settings { theme: Theme::Light, ..Default::default() };
    assert!(!look(&s, true).dark);
    let s = Settings { theme: Theme::Auto, ..Default::default() };
    assert!(look(&s, true).dark);
    let s = Settings { theme: Theme::Light, material: Material::Black, ..Default::default() };
    assert!(look(&s, false).dark);
  }

  #[test]
  fn refraction_only_applies_to_glass() {
    let mut s = Settings::default();
    assert!(look(&s, true).liquify);
    s.material = Material::Blur;
    assert!(!look(&s, true).liquify);
  }
}
