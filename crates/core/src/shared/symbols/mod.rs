#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sym {
  Wifi,
  Search,
  Control,
  Stage,
  Info,
  Gear,
  Bag,
  Grid,
  Windows,
  XCircle,
  Moon,
  Restart,
  Power,
  Lock,
  EyeSlash,
  Speaker,
  SpeakerWave,
  Sun,
  SunSmall,
  SpeakerLow,
  SpeakerMid,
  SpeakerMute,
  Bluetooth,
  Play,
  Pause,
  Backward,
  Forward,
  Plus,
  Minus,
  Calendar,
  Note,
  Stopwatch,
  Clock,
  Tray,
  Folder,
  Wifi1,
  Wifi2,
  ChevronRight,
  ChevronDown,
  Headphones,
  Keyboard,
  Mouse,
  ArrowDown,
  Check,
  ArrowUp,
}

pub fn for_command(id: usize) -> Option<Sym> {
  match id {
    100 | 200 => Some(Sym::Info),
    101 | 103 | 810 | 811 => Some(Sym::Gear),
    102 => Some(Sym::Bag),
    105 | 809 => Some(Sym::Grid),
    106 | 808 => Some(Sym::Windows),
    104 => Some(Sym::XCircle),
    110 => Some(Sym::Moon),
    111 => Some(Sym::Restart),
    112 => Some(Sym::Power),
    113 => Some(Sym::Lock),
    201 | 202 => Some(Sym::EyeSlash),
    _ => None,
  }
}

pub fn crop_ink(bgra: &[u8], w: u32, h: u32) -> Option<(Vec<u8>, u32, u32)> {
  let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
  for y in 0..h {
    for x in 0..w {
      if bgra[((y * w + x) * 4 + 3) as usize] > 10 {
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
      }
    }
  }
  if x0 > x1 || y0 > y1 {
    return None;
  }
  let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
  let mut out = vec![0u8; (cw * ch * 4) as usize];
  for y in 0..ch {
    let s = (((y0 + y) * w + x0) * 4) as usize;
    let d = (y * cw * 4) as usize;
    out[d..d + (cw * 4) as usize].copy_from_slice(&bgra[s..s + (cw * 4) as usize]);
  }
  Some((out, cw, ch))
}

pub fn for_glyph(g: &str) -> Option<Sym> {
  match g {
    "\u{E701}" => Some(Sym::Wifi),
    "\u{E721}" => Some(Sym::Search),
    "\u{E9E9}" => Some(Sym::Control),
    "\u{E8A0}" => Some(Sym::Stage),
    _ => None,
  }
}

mod sdf;
mod shapes;

use shapes::shape;

pub fn render(sym: Sym, px: u32, rgb: [u8; 3]) -> Vec<u8> {
  let n = px.max(1);
  let mut out = vec![0u8; (n * n * 4) as usize];
  const SS: u32 = 4;
  let inner = n as f32 - 2.0;
  for y in 0..n {
    for x in 0..n {
      let mut hit = 0u32;
      for sy in 0..SS {
        for sx in 0..SS {
          let fx = (x as f32 + (sx as f32 + 0.5) / SS as f32 - 1.0) / inner;
          let fy = (y as f32 + (sy as f32 + 0.5) / SS as f32 - 1.0) / inner;
          if shape(sym, (fx, fy)) {
            hit += 1;
          }
        }
      }
      if hit == 0 {
        continue;
      }
      let a = hit * 255 / (SS * SS);
      let i = ((y * n + x) * 4) as usize;
      out[i] = (rgb[2] as u32 * a / 255) as u8;
      out[i + 1] = (rgb[1] as u32 * a / 255) as u8;
      out[i + 2] = (rgb[0] as u32 * a / 255) as u8;
      out[i + 3] = a as u8;
    }
  }
  out
}

#[cfg(test)]
mod tests;
