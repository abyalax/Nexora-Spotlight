//! System tray icon for `nexora-spotlight.exe`.
//! Simplified implementation - shows tray icon, click opens settings info.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
  NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

pub const WM_TRAY: u32 = WM_APP + 1;

static mut TRAY_HWND: Option<HWND> = None;

pub fn init(control_hwnd: HWND) {
  unsafe {
    TRAY_HWND = Some(control_hwnd);
    let hi = GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).ok();
    let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
    let icon = match LoadImageW(hi, PCWSTR(std::ptr::dangling::<u16>()), IMAGE_ICON, cx, cy, LR_SHARED) {
      Ok(h) if !h.is_invalid() => HICON(h.0),
      _ => LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
    };

    let nid = NOTIFYICONDATAW {
      cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
      hWnd: control_hwnd,
      uID: 1,
      uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
      uCallbackMessage: WM_TRAY,
      hIcon: icon,
      ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
  }
}

pub fn remove() {
  unsafe {
    if let Some(hwnd) = TRAY_HWND {
      let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
      };
      let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
      TRAY_HWND = None;
    }
  }
}

pub fn handle_tray_message(_hwnd: HWND, l_param: LPARAM) -> LRESULT {
  match l_param.0 as u32 {
    WM_LBUTTONUP | WM_RBUTTONUP => {
      super::settings_help::show();
      LRESULT(0)
    }
    _ => LRESULT(0),
  }
}
