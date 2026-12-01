use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
  BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HGDIOBJ,
  ReleaseDC,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
  IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::core::HSTRING;

#[derive(Clone)]
pub struct Bitmap {
  pub w: u32,
  pub h: u32,
  pub bgra: Vec<u8>,
}

pub fn fit(b: Bitmap, px: u32) -> Bitmap {
  if b.w <= px && b.h <= px {
    return b;
  }
  let k = (px as f32 / b.w.max(b.h) as f32).min(1.0);
  let (ow, oh) = (
    ((b.w as f32 * k).round() as u32).max(1),
    ((b.h as f32 * k).round() as u32).max(1),
  );
  let (sx, sy) = (b.w as f32 / ow as f32, b.h as f32 / oh as f32);
  let mut out = vec![0u8; (ow * oh * 4) as usize];
  for y in 0..oh {
    let (y0, y1) = (y as f32 * sy, (y + 1) as f32 * sy);
    for x in 0..ow {
      let (x0, x1) = (x as f32 * sx, (x + 1) as f32 * sx);
      let mut acc = [0f32; 4];
      let mut wsum = 0f32;
      let mut yy = y0.floor() as u32;
      while (yy as f32) < y1 && yy < b.h {
        let wy = ((yy + 1) as f32).min(y1) - (yy as f32).max(y0);
        let mut xx = x0.floor() as u32;
        while (xx as f32) < x1 && xx < b.w {
          let wx = ((xx + 1) as f32).min(x1) - (xx as f32).max(x0);
          let w = wx * wy;
          let i = ((yy * b.w + xx) * 4) as usize;
          for (c, acc) in acc.iter_mut().enumerate() {
            *acc += b.bgra[i + c] as f32 * w;
          }
          wsum += w;
          xx += 1;
        }
        yy += 1;
      }
      let o = ((y * ow + x) * 4) as usize;
      for c in 0..4 {
        out[o + c] = (acc[c] / wsum.max(1e-6)).round().clamp(0.0, 255.0) as u8;
      }
    }
  }
  Bitmap {
    w: ow,
    h: oh,
    bgra: out,
  }
}

static OVERRIDES: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> = std::sync::Mutex::new(None);

fn key(path: &str) -> String {
  path.replace('/', "\\").to_lowercase()
}

pub fn set_override(path: &str, image: Option<String>) {
  let mut g = OVERRIDES.lock().unwrap_or_else(|e| e.into_inner());
  let m = g.get_or_insert_with(Default::default);
  match image {
    Some(i) => {
      m.insert(key(path), i);
    }
    None => {
      m.remove(&key(path));
    }
  }
}

pub fn override_for(path: &str) -> Option<String> {
  OVERRIDES
    .lock()
    .unwrap_or_else(|e| e.into_inner())
    .as_ref()
    .and_then(|m| m.get(&key(path)).cloned())
}

/// Decoded pack and override images, kept for the whole process. Pack PNGs are large (hundreds of KB) and the
/// panel is rebuilt every time it opens, so decoding each one again on every open would be the slowest part of it.
static DECODED: std::sync::Mutex<Option<std::collections::HashMap<(String, u32), Bitmap>>> =
  std::sync::Mutex::new(None);
const DECODED_MAX: usize = 256;

/// Decodes an image file to fit `px`, from the process-wide cache when possible.
pub fn load_image(path: &str, px: i32) -> Option<Bitmap> {
  let key = (path.to_string(), px.max(1) as u32);
  if let Some(b) = DECODED
    .lock()
    .unwrap_or_else(|e| e.into_inner())
    .as_ref()
    .and_then(|m| m.get(&key))
  {
    return Some(b.clone());
  }
  let b = crate::wic::decode_file_fit(path, key.1)?;
  let mut g = DECODED.lock().unwrap_or_else(|e| e.into_inner());
  let m = g.get_or_insert_with(Default::default);
  if m.len() >= DECODED_MAX {
    m.clear();
  }
  m.insert(key, b.clone());
  Some(b)
}

pub fn is_themed(path: &str) -> bool {
  override_for(path).is_some() || crate::iconpack::lookup(path).is_some()
}

/// Forgets every override, for a reload of `icon_overrides.txt`.
pub fn clear_overrides() {
  if let Some(m) = OVERRIDES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
    m.clear();
  }
}

pub fn load(path: &str, px: i32) -> Option<Bitmap> {
  if let Some(img) = override_for(path)
    && let Some(b) = load_image(&img, px)
  {
    return Some(b);
  }
  if let Some(img) = crate::iconpack::lookup(path)
    && let Some(b) = load_image(&img, px)
  {
    return Some(b);
  }
  load_shell(path, px)
}

pub fn thumbnail(path: &str, px: i32) -> Option<Bitmap> {
  unsafe {
    let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
    let hbmp = factory
      .GetImage(SIZE { cx: px, cy: px }, SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK)
      .ok()?;
    let mut bm = BITMAP::default();
    let got = GetObjectW(
      HGDIOBJ(hbmp.0),
      std::mem::size_of::<BITMAP>() as i32,
      Some(&mut bm as *mut _ as *mut _),
    );
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
      let _ = DeleteObject(HGDIOBJ(hbmp.0));
      return None;
    }
    let (w, h) = (bm.bmWidth as u32, bm.bmHeight as u32);
    let mut info = BITMAPINFO {
      bmiHeader: BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
      },
      ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None);
    let lines = GetDIBits(
      dc,
      hbmp,
      0,
      h,
      Some(buf.as_mut_ptr() as *mut _),
      &mut info,
      DIB_RGB_COLORS,
    );
    ReleaseDC(None, dc);
    let _ = DeleteObject(HGDIOBJ(hbmp.0));
    if lines == 0 {
      return None;
    }
    if buf.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
      for p in buf.as_chunks_mut::<4>().0 {
        p[3] = 255;
      }
    }
    Some(Bitmap { w, h, bgra: buf })
  }
}

fn load_shell(path: &str, px: i32) -> Option<Bitmap> {
  let path = path.split('?').next().unwrap_or(path);
  unsafe {
    let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
    let req = (px * 2).clamp(128, 256);
    let hbmp = factory
      .GetImage(SIZE { cx: req, cy: req }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
      .ok()?;

    let mut bm = BITMAP::default();
    let got = GetObjectW(
      HGDIOBJ(hbmp.0),
      std::mem::size_of::<BITMAP>() as i32,
      Some(&mut bm as *mut _ as *mut _),
    );
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
      let _ = DeleteObject(HGDIOBJ(hbmp.0));
      return None;
    }
    let (w, h) = (bm.bmWidth as u32, bm.bmHeight as u32);
    let mut info = BITMAPINFO {
      bmiHeader: BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
      },
      ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None);
    let lines = GetDIBits(
      dc,
      hbmp,
      0,
      h,
      Some(buf.as_mut_ptr() as *mut _),
      &mut info,
      DIB_RGB_COLORS,
    );
    ReleaseDC(None, dc);
    let _ = DeleteObject(HGDIOBJ(hbmp.0));
    if lines == 0 {
      return None;
    }
    Some(fit(Bitmap { w, h, bgra: buf }, px.max(1) as u32))
  }
}

pub struct Worker {
  pub requests: Sender<String>,
  pub results: Receiver<(String, Option<Bitmap>)>,
}

pub fn spawn_worker(px: i32, notify: impl Fn() + Send + 'static) -> Worker {
  let (req_tx, req_rx) = channel::<String>();
  let (res_tx, res_rx) = channel();
  std::thread::spawn(move || {
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    while let Ok(path) = req_rx.recv() {
      let bmp = load(&path, px);
      if res_tx.send((path, bmp)).is_err() {
        break;
      }
      notify();
    }
    if com {
      unsafe { CoUninitialize() };
    }
  });
  Worker {
    requests: req_tx,
    results: res_rx,
  }
}
