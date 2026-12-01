//! Right-click menu of an app (a suggestion row or a grid cell): change icon, run as administrator, open file
//! location and add a new icon to the pack.

use super::*;
use spotlight_platform::pick;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::POINT;

static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
  ChangeIcon = 1,
  RunAsAdmin = 2,
  OpenLocation = 3,
  AddToPack = 4,
}

impl Item {
  const ALL: [Item; 4] = [Item::ChangeIcon, Item::RunAsAdmin, Item::OpenLocation, Item::AddToPack];

  fn label(self) -> &'static str {
    match self {
      Item::ChangeIcon => "Change icon",
      Item::RunAsAdmin => "Run as administrator",
      Item::OpenLocation => "Open file location",
      Item::AddToPack => "Add new icon to pack",
    }
  }

  fn from_id(id: usize) -> Option<Item> {
    Item::ALL.into_iter().find(|i| *i as usize == id)
  }

  /// Store apps have no program file to show in Explorer. Run as administrator still applies: it goes through the
  /// app's execution alias (see `launch::open_as_admin`).
  fn needs_file(self) -> bool {
    matches!(self, Item::OpenLocation)
  }
}

/// True while the menu, or a file dialog opened from it, is up. The panel ignores losing focus meanwhile.
pub(super) fn busy() -> bool {
  BUSY.load(Ordering::Relaxed)
}

fn choose(hwnd: HWND, path: &str) -> Option<Item> {
  unsafe {
    let menu = CreatePopupMenu().ok()?;
    let is_file = !launch::is_moniker(&launch::target_of(path));
    for item in Item::ALL {
      let flags = if item.needs_file() && !is_file {
        MF_STRING | MF_GRAYED
      } else {
        MF_STRING
      };
      let _ = AppendMenuW(menu, flags, item as usize, &HSTRING::from(item.label()));
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    // The owner must be in the foreground, or the menu does not close when the user clicks elsewhere.
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, Some(0i32), hwnd, None);
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    Item::from_id(cmd.0 as usize)
  }
}

/// Shows the menu for the app at `path` (display name `name`) and runs the chosen item.
pub(super) fn show(hwnd: HWND, path: &str, name: &str) {
  if busy() {
    return;
  }
  BUSY.store(true, Ordering::Relaxed);
  match choose(hwnd, path) {
    Some(Item::ChangeIcon) => {
      with_spot(|s| s.start_icon_edit());
    }
    Some(Item::RunAsAdmin) => {
      launch::open_as_admin(path);
      close();
    }
    Some(Item::OpenLocation) => {
      launch::reveal(path);
      close();
    }
    Some(Item::AddToPack) => add_to_pack(hwnd, path, name),
    None => {}
  }
  BUSY.store(false, Ordering::Relaxed);
}

/// Asks for a PNG, copies it into the icon pack under the app's name and uses it as that app's icon.
fn add_to_pack(hwnd: HWND, path: &str, _name: &str) {
  let picked = pick::open_file("Add new icon to pack", &[("PNG image", "*.png")]);
  if let Some(src) = picked
    && let Ok(dest) = crate::iconedit::import_into_pack(std::path::Path::new(&src))
  {
    crate::iconedit::set(path, Some(&dest.to_string_lossy()));
    with_spot(|s| s.icons_changed());
  }
  unsafe {
    let _ = SetForegroundWindow(hwnd);
  }
}
