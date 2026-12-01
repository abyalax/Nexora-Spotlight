use super::*;
use super::{ctl_proc, quick_file, spot_proc};

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
  unsafe {
    let hi: HINSTANCE = GetModuleHandleW(None)?.into();
    let class = w!("SpotlightCtl");
    RegisterClassW(&WNDCLASSW {
      lpfnWndProc: Some(ctl_proc),
      hInstance: hi,
      lpszClassName: class,
      ..Default::default()
    });
    let hwnd = CreateWindowExW(
      WINDOW_EX_STYLE(0),
      class,
      w!("spotlight-ctl"),
      WS_POPUP,
      0,
      0,
      0,
      0,
      Some(HWND_MESSAGE),
      None,
      Some(hi),
      None,
    )?;
    register_hotkeys(hwnd);
    let h = hwnd.0 as isize;
    CTL.with(|c| {
      *c.borrow_mut() = Some(Ctl {
        hwnd,
        comp: comp.clone(),
      })
    });
    prefs::listen(hwnd);
    clipboard::set_enabled(prefs::get().clipboard_history);
    apps::refresh(move || {
      let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APPS, WPARAM(0), LPARAM(0));
    });
  }
  Ok(())
}

fn register_hotkeys(hwnd: HWND) {
  unsafe {
    let s = prefs::get();
    let mod_flags = match s.search_hotkey_mod {
      0 => None,
      1 => Some(windows::Win32::UI::Input::KeyboardAndMouse::MOD_ALT),
      2 => Some(MOD_CONTROL),
      4 => Some(MOD_SHIFT),
      8 => Some(windows::Win32::UI::Input::KeyboardAndMouse::MOD_WIN),
      _ => Some(MOD_CONTROL),
    };

    let vk = s.search_hotkey_vk as u32;

    if let Some(mods) = mod_flags {
      if RegisterHotKey(Some(hwnd), HOTKEY_ID, mods | MOD_NOREPEAT, vk).is_err() {
        log::line(
          "spotlight",
          &format!("Failed to register hot key; mod={:?} vk={}", mods, vk),
        );
      }
    } else {
      log::line("spotlight", "Hot key disabled (mod=0)");
    }

    // Apps hotkey: use the same modifier as search hotkey plus Shift
    let apps_mod_flags = mod_flags.map(|mods| mods | MOD_SHIFT);
    if let Some(mods) = apps_mod_flags {
      if RegisterHotKey(Some(hwnd), HOTKEY_APPS, mods | MOD_NOREPEAT, vk).is_err() {
        let mod_name = match s.search_hotkey_mod {
          0 => "none",
          1 => "Alt",
          2 => "Ctrl",
          4 => "Shift",
          8 => "Win",
          _ => "Ctrl",
        };
        log::line(
          "spotlight",
          &format!(
            "{}+Shift+Space is used by another program; the Apps hot key is disabled",
            mod_name
          ),
        );
      }
    } else {
      log::line("spotlight", "Apps hot key disabled (search hotkey mod=0)");
    }
  }
}

pub fn reload_hotkeys() {
  CTL.with(|c| {
    if let Some(ctl) = c.borrow().as_ref() {
      unsafe {
        let _ = UnregisterHotKey(Some(ctl.hwnd), HOTKEY_ID);
        let _ = UnregisterHotKey(Some(ctl.hwnd), HOTKEY_APPS);
        register_hotkeys(ctl.hwnd);
      }
    }
  });
}

pub fn init_tray() {
  CTL.with(|c| {
    if let Some(ctl) = c.borrow().as_ref() {
      crate::tray::init(ctl.hwnd);
    }
  });
}

pub fn shutdown() {
  CTL.with(|c| {
    if let Some(ctl) = c.borrow().as_ref() {
      unsafe {
        let _ = UnregisterHotKey(Some(ctl.hwnd), HOTKEY_ID);
        let _ = UnregisterHotKey(Some(ctl.hwnd), HOTKEY_APPS);
      }
    }
  });
  crate::tray::remove();
}

pub fn toggle() {
  toggle_mode(Mode::Search)
}

/// Runs a [`Command`] sent by a second launch of `nexora-spotlight.exe` (`WM_SEARCH_COMMAND`).
pub fn run_command(code: usize) {
  match Command::from_code(code) {
    Some(Command::Toggle(mode)) => toggle_mode(mode),
    Some(Command::Quit) => unsafe { PostQuitMessage(0) },
    Some(Command::ReloadSettings) => {
      prefs::reload();
      with_spot(|s| {
        s.update_geometry();
        s.render();
      });
    }
    None => log::line("spotlight", &format!("unknown command: {code}")),
  }
}

pub fn toggle_mode(mode: Mode) {
  let open_mode = SPOT.with(|c| c.borrow().as_ref().map(|s| s.mode));
  match open_mode {
    Some(m) if m == mode => {
      close();
      return;
    }
    Some(_) => {
      with_spot(|s| s.set_mode(mode));
      return;
    }
    None => {}
  }
  // `settings.cfg` may have been edited since the last open: pick up what changed.
  prefs::reload();
  clipboard::set_enabled(prefs::get().clipboard_history);
  let comp = CTL.with(|c| c.borrow().as_ref().map(|c| c.comp.clone()));
  let Some(comp) = comp else { return };
  match create(&comp, mode) {
    Ok(s) => {
      SPOT.with(|c| *c.borrow_mut() = Some(s));
      with_spot(|s| {
        s.reset_state(mode);
        s.render();
        let root = s.popup.root().clone();
        let _ = root.SetOpacity(0.0);
        s.popup.show_active();
        let duration = (80.0 / prefs::search_anim_multiplier()) as u32;
        let _ = crate::motion::scalar(&s.comp, &root, "Opacity", 0.0, 1.0, duration);
        let _ = root.SetOpacity(1.0);
      });
      let h = CTL
        .with(|c| c.borrow().as_ref().map(|c| c.hwnd.0 as isize))
        .unwrap_or(0);
      apps::refresh(move || unsafe {
        let _ = PostMessageW(Some(HWND(h as *mut _)), WM_APPS, WPARAM(0), LPARAM(0));
      });
    }
    Err(e) => log::line("spotlight", &format!("failed: {e}")),
  }
}

pub fn close() {
  let s = SPOT.with(|c| c.borrow_mut().take());
  if let Some(s) = s {
    finish_closing();
    let root = s.popup.root().clone();
    let duration = (90.0 / prefs::search_anim_multiplier()) as u32;
    let _ = crate::motion::scalar(&s.comp, &root, "Opacity", 1.0, 0.0, duration);
    let _ = root.SetOpacity(0.0);
    CLOSING.with(|c| *c.borrow_mut() = Some(s));
    let ctl = CTL.with(|c| c.borrow().as_ref().map(|c| c.hwnd));
    if let Some(h) = ctl {
      unsafe {
        let timer_duration = (110.0 / prefs::search_anim_multiplier()) as u32;
        SetTimer(Some(h), T_FINISH, timer_duration, None);
      }
    }
  }
}

pub fn finish_closing() {
  let s = CLOSING.with(|c| c.borrow_mut().take());
  if let Some(s) = s {
    let h = s.popup.hwnd;
    drop(s);
    unsafe {
      let _ = DestroyWindow(h);
    }
    spotlight_platform::sys::trim_later(5000);
  }
}

pub(super) fn create(comp: &Compositor, mode: Mode) -> windows_core::Result<Box<Spot>> {
  // The monitor under the mouse cursor, not always the primary one.
  let disp = sys::active_display();
  let (screen, origin) = ((disp.w, disp.h), (disp.x, disp.y));
  let glass = prefs::search_glass((10.0, 10.0), 27.0);
  let mut popup = Popup::new_with(
    comp,
    w!("SpotlightPanel"),
    Some(spot_proc),
    WINDOW_EX_STYLE(0),
    glass,
    true,
  )?;
  let dpi = if disp.dpi >= 1.0 {
    disp.dpi
  } else {
    unsafe { GetDpiForWindow(popup.hwnd) }.max(96) as f32 / 96.0
  };
  let tier = {
    let c = sys::conditions();
    if !c.transparency || c.battery_saver || c.remote_session {
      spotlight_ui::glass::Tier::Solid
    } else {
      spotlight_ui::glass::Tier::Full
    }
  };
  let _ = popup.panel.set_tier(tier);
  let g = geo(dpi, screen, origin);
  popup.set_rect(g.win.0, g.win.1, g.win.2, g.win.3)?;
  let idle: Rect = ((g.gw - g.ws) / 2.0, 0.0, g.ws, g.h);
  popup.panel.set_rect(idle.0, idle.1, idle.2, idle.3)?;
  popup.panel.set_radius(g.h / 2.0)?;
  popup.content.SetSize(Vector2 {
    X: g.win.2 as f32,
    Y: g.win.3 as f32,
  })?;
  let clip = comp.CreateInsetClip()?;
  popup.content.SetClip(&clip)?;
  let side = comp.CreateContainerVisual()?;
  popup.root().Children()?.InsertAtTop(&side)?;
  let gfx = Gfx::shared(comp)?;
  let apps = apps::snapshot();
  let names = apps.iter().map(|a| a.name.clone()).collect();
  let quick = model::parse_quick_keys(ACTIONS, &std::fs::read_to_string(quick_file()).unwrap_or_default());
  let _ = mode;
  let s = Box::new(Spot {
    popup,
    gfx,
    comp: comp.clone(),
    dpi,
    screen,
    origin,
    mode: Mode::Search,
    query: String::new(),
    edit: LineEdit::default(),
    rows: vec![],
    sel: 0,
    scroll: 0,
    apps,
    names,
    cat: None,
    filter: None,
    files: vec![],
    files_gen: 0,
    shared_files: Arc::new(Mutex::new((0, vec![]))),
    quick,
    editing: None,
    edit_buf: String::new(),
    hits: vec![],
    circles: vec![],
    text_cache: HashMap::new(),
    icon_cache: HashMap::new(),
    icon_misses: HashMap::new(),
    geo: g,
    cur: idle,
    buttons: false,
    buttons_intro: false,
    side_fading: false,
    hover_mode: None,
    popped: None,
    icon_popped: None,
    tracking: false,
    clip,
    side,
    sections: vec![],
    expanded: vec![],
    pscroll: 0.0,
    content_h: 0.0,
    view: (0.0, 0.0),
    cell_y: vec![],
    more_open: false,
    headers: vec![],
    morphing: false,
    ftype: None,
    icon_edit: None,
    menu: None,
  });
  s.set_region(idle);
  Ok(s)
}
