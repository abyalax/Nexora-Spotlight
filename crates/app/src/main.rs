#![windows_subsystem = "windows"]
#![allow(dead_code)]
//! `nexora-spotlight.exe`: Spotlight as a standalone app.
//!
//! Owns the search hot keys (Alt+Space by default, [Mod]+Shift+Space for Apps), the search window and the clipboard
//! history. Settings come from `settings.cfg` and are re-read each time the panel opens. Run by hand,
//! `nexora-spotlight.exe --mode apps` opens (or closes) that mode in the running instance.

mod iconedit;
mod iconseed;
mod motion;
mod paths;
mod popup;
mod prefs;
mod client;
mod settings_help;
mod spotlight;
mod tray;

use spotlight_core::launchpad::quick_ipc::{self, Command};
use spotlight_platform::log;
use spotlight_ui::host::Host;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{
  CreateMutexW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};
use windows_core::HSTRING;

/// One Spotlight per config dir. `None` means another instance owns the mutex.
fn acquire() -> Option<HANDLE> {
  let name = HSTRING::from(format!("Local\\NexoraSpotlight{}", paths::instance_suffix()));
  unsafe {
    let mutex = CreateMutexW(None, true, &name);
    let already = GetLastError() == ERROR_ALREADY_EXISTS;
    match mutex {
      Ok(h) if !already => Some(h),
      Ok(h) => {
        let _ = CloseHandle(h);
        None
      }
      Err(_) => None,
    }
  }
}

/// Quits when process `pid` ends, so a Spotlight started with `--parent <pid>` never outlives that process.
fn exit_with_parent(pid: u32) {
  let Ok(parent) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }) else {
    return;
  };
  let raw = parent.0 as isize;
  std::thread::spawn(move || {
    unsafe {
      WaitForSingleObject(HANDLE(raw as *mut _), INFINITE);
    }
    client::post_to_instance(Command::Quit);
  });
}

fn pump_messages() {
  unsafe {
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
      let _ = TranslateMessage(&msg);
      DispatchMessageW(&msg);
    }
  }
}

fn main() {
  let args = quick_ipc::parse_args(std::env::args().skip(1));
  unsafe {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
  }
  log::init(paths::log());

  let Some(_instance) = acquire() else {
    if let Some(cmd) = args.command {
      client::forward(cmd);
    }
    return;
  };
  if args.command == Some(Command::Quit) {
    return;
  }
  log::line("start", &format!("spotlight, parent={:?}", args.parent));

  unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
  }

  prefs::init();
  iconseed::start();
  let host = match Host::new() {
    Ok(h) => h,
    Err(e) => {
      log::line("host", &format!("failed: {e}"));
      return;
    }
  };
  if let Err(e) = spotlight_platform::clipboard::init() {
    log::line("clipboard", &format!("failed: {e}"));
  }
  if let Err(e) = spotlight::init(&host.compositor) {
    log::line("spotlight", &format!("failed: {e}"));
    return;
  }
  spotlight::init_tray();
  if let Some(pid) = args.parent {
    exit_with_parent(pid);
  }
  if let Some(cmd) = args.command {
    client::post_to_instance(cmd);
  }

  pump_messages();

  spotlight_platform::clipboard::shutdown();
  spotlight::shutdown();
  drop(host);
}
