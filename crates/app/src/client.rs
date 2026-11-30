//! Link between a second launch of `nexora-spotlight.exe` and the instance that is already running.
//!
//! The wire format lives in `spotlight_core::launchpad::quick_ipc` (tested on any platform); everything here is Win32
//! plumbing.

use spotlight_core::launchpad::quick_ipc::Command;
use spotlight_platform::log;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, HWND_MESSAGE, PostMessageW, WM_APP};
use windows::core::{PCWSTR, w};

/// To the control window; `WPARAM` is `Command::to_code`.
pub const WM_SEARCH_COMMAND: u32 = WM_APP + 90;

/// The message-only control window (class registered in `spotlight::init`).
fn control_window() -> Option<HWND> {
  unsafe {
    FindWindowExW(Some(HWND_MESSAGE), None, w!("SpotlightCtl"), PCWSTR::null())
      .ok()
      .filter(|h| !h.is_invalid())
  }
}

fn post(h: HWND, msg: u32, code: usize) -> bool {
  unsafe { PostMessageW(Some(h), msg, WPARAM(code), LPARAM(0)).is_ok() }
}

/// Posts `cmd` to the running instance. False when none is running.
pub fn post_to_instance(cmd: Command) -> bool {
  control_window().is_some_and(|h| post(h, WM_SEARCH_COMMAND, cmd.to_code()))
}

/// Second launch: hand `cmd` to the instance that is still starting up or already running.
pub fn forward(cmd: Command) {
  for _ in 0..40 {
    if post_to_instance(cmd) {
      return;
    }
    std::thread::sleep(Duration::from_millis(50));
  }
  log::line("spotlight", "running instance not found; command skipped");
}
