use super::*;

fn alpha(b: &[u8], n: u32, x: u32, y: u32) -> u8 {
  b[((y * n + x) * 4 + 3) as usize]
}

#[test]
fn menu_symbols_draw_and_command_map() {
  assert_eq!(for_command(111), Some(Sym::Restart));
  assert_eq!(for_command(999), None);
  for s in [
    Sym::Info,
    Sym::Gear,
    Sym::Bag,
    Sym::Grid,
    Sym::Windows,
    Sym::XCircle,
    Sym::Moon,
    Sym::Restart,
    Sym::Power,
    Sym::Lock,
    Sym::EyeSlash,
    Sym::Speaker,
    Sym::SpeakerWave,
    Sym::SpeakerLow,
    Sym::SpeakerMid,
    Sym::SpeakerMute,
    Sym::Sun,
    Sym::SunSmall,
    Sym::Bluetooth,
    Sym::Play,
    Sym::Pause,
    Sym::Backward,
    Sym::Forward,
    Sym::Plus,
    Sym::Minus,
    Sym::Calendar,
    Sym::Note,
    Sym::Stopwatch,
    Sym::Clock,
    Sym::Tray,
    Sym::Folder,
    Sym::Wifi1,
    Sym::Wifi2,
    Sym::ChevronRight,
    Sym::ChevronDown,
    Sym::Headphones,
    Sym::Keyboard,
    Sym::Mouse,
    Sym::ArrowDown,
    Sym::Check,
    Sym::ArrowUp,
  ] {
    let b = render(s, 40, [255, 255, 255]);
    let filled = b.as_chunks::<4>().0.iter().filter(|p| p[3] > 128).count();
    assert!(filled > 40 && filled < 40 * 40 * 3 / 4, "{s:?} terisi {filled}");
  }
}

#[test]
fn media_symbols_have_expected_shape() {
  let n = 64;
  let play = render(Sym::Play, n, [255, 255, 255]);
  assert!(alpha(&play, n, 28, 32) > 200, "the triangle body is filled");
  assert_eq!(alpha(&play, n, 56, 6), 0, "top-right corner is empty");
  let pause = render(Sym::Pause, n, [255, 255, 255]);
  assert!(alpha(&pause, n, 22, 32) > 200 && alpha(&pause, n, 42, 32) > 200);
  assert_eq!(alpha(&pause, n, 32, 32), 0, "celah di antara dua batang");
  let fwd = render(Sym::Forward, n, [255, 255, 255]);
  let back = render(Sym::Backward, n, [255, 255, 255]);
  assert_eq!(alpha(&fwd, n, 10, 32), alpha(&back, n, 53, 32));
  let minus = render(Sym::Minus, n, [255, 255, 255]);
  assert!(alpha(&minus, n, 32, 32) > 200 && alpha(&minus, n, 32, 12) == 0);
}

#[test]
fn crop_ink_finds_the_ink_box() {
  let (w, h) = (10u32, 8u32);
  let mut b = vec![0u8; (w * h * 4) as usize];
  for y in 2..5 {
    for x in 3..8 {
      let i = ((y * w + x) * 4) as usize;
      b[i + 3] = 255;
    }
  }
  let (c, cw, ch) = crop_ink(&b, w, h).unwrap();
  assert_eq!((cw, ch), (5, 3));
  assert!(c.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
  assert!(crop_ink(&[0u8; 16], 2, 2).is_none());
}

#[test]
fn glyph_mapping() {
  assert_eq!(for_glyph("\u{E701}"), Some(Sym::Wifi));
  assert_eq!(for_glyph("x"), None);
}

#[test]
fn search_has_ring_with_empty_center_and_handle() {
  let n = 64;
  let b = render(Sym::Search, n, [255, 255, 255]);
  assert_eq!(alpha(&b, n, 26, 26), 0, "lens centre is empty");
  assert!(alpha(&b, n, 55, 55) > 200, "gagang terisi");
  assert!(alpha(&b, n, 26, 10) > 200, "cincin atas terisi");
}

#[test]
fn wifi_has_dot_and_arcs() {
  let n = 64;
  let b = render(Sym::Wifi, n, [255, 255, 255]);
  assert!(alpha(&b, n, 32, 50) > 200, "titik bawah");
  assert!(alpha(&b, n, 32, 50 - 17) > 200, "first arc is above the dot");
  assert_eq!(alpha(&b, n, 32, 5), 0, "nothing is filled above the outer arc (edge)");
}

#[test]
fn control_and_stage_draw_and_premultiply() {
  for s in [Sym::Control, Sym::Stage] {
    let b = render(s, 48, [200, 100, 50]);
    assert!(b.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
    for p in b.as_chunks::<4>().0 {
      assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
    }
  }
}
