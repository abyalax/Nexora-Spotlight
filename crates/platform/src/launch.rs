use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

fn off_thread(job: impl FnOnce() + Send + 'static) {
  let spawned = std::thread::Builder::new().name("spotlight-launch".into()).spawn(move || {
    use windows::Win32::System::Com::{
      COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    job();
    if com {
      unsafe { CoUninitialize() };
    }
  });
  if let Err(e) = spawned {
    crate::log::line("launch", &format!("failed to spawn thread: {e}"));
  }
}

/// Browser executable chosen in `settings.cfg` (`browser=`); `None` means the Windows default browser.
static BROWSER: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn set_browser(exe: Option<String>) {
  *BROWSER.lock().unwrap_or_else(|e| e.into_inner()) = exe.filter(|e| !e.trim().is_empty());
}

pub fn browser() -> Option<String> {
  BROWSER.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// True for `http(s)://`, `mailto:` and `ftp://` targets. Their `?query` is part of the address.
pub fn is_url(target: &str) -> bool {
  let t = target.trim_start().to_ascii_lowercase();
  ["http://", "https://", "mailto:", "ftp://"].iter().any(|p| t.starts_with(p))
}

/// What `ShellExecute` is given: URLs are passed through untouched; for everything else (`shell:AppsFolder\..`
/// monikers, file paths) a trailing `?extra` suffix added by the app list is cut off.
pub fn target_of(path: &str) -> String {
  if is_url(path) {
    path.trim().to_string()
  } else {
    path.split('?').next().unwrap_or(path).to_string()
  }
}

fn shell_open(file: &str, params: Option<&str>) -> bool {
  let r = unsafe {
    match params {
      Some(p) => ShellExecuteW(
        None,
        w!("open"),
        &HSTRING::from(file),
        &HSTRING::from(p),
        None,
        SW_SHOWNORMAL,
      ),
      None => ShellExecuteW(None, w!("open"), &HSTRING::from(file), None, None, SW_SHOWNORMAL),
    }
  };
  let ok = (r.0 as isize) > 32;
  if !ok {
    crate::log::line("launch", &format!("ShellExecute failed ({}) for {file}", r.0 as isize));
  }
  ok
}

pub fn open(path: &str) {
  let target = target_of(path);
  crate::log::line("launch", &format!("open {target}"));
  off_thread(move || {
    if is_url(&target) {
      // A configured browser gets the URL as its argument; otherwise (or when that fails) the default handler does.
      if let Some(exe) = browser()
        && shell_open(&exe, Some(&format!("\"{target}\"")))
      {
        return;
      }
      if !shell_open(&target, None) {
        shell_open("rundll32.exe", Some(&format!("url.dll,FileProtocolHandler {target}")));
      }
    } else {
      shell_open(&target, None);
    }
  });
}

pub fn run(file: &str, params: &str) {
  let file = system_tool(file);
  let params = params.to_string();
  off_thread(move || unsafe {
    ShellExecuteW(
      None,
      w!("open"),
      &HSTRING::from(file.as_str()),
      &HSTRING::from(params.as_str()),
      None,
      windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
    );
  });
}

fn system_tool(file: &str) -> String {
  if file.contains(['\\', '/', ':']) {
    return file.to_string();
  }
  if let Some(root) = std::env::var_os("SystemRoot") {
    let p = std::path::Path::new(&root).join("System32").join(file);
    if p.is_file() {
      return p.to_string_lossy().to_string();
    }
  }
  file.to_string()
}

#[cfg(test)]
mod tests {
  use super::{is_url, system_tool, target_of};

  #[test]
  fn urls_keep_their_query_but_app_paths_lose_the_suffix() {
    let u = "https://www.google.com/search?q=rust+lang";
    assert!(is_url(u));
    assert_eq!(target_of(u), u);
    assert_eq!(target_of("shell:AppsFolder\\X!App?extra"), "shell:AppsFolder\\X!App");
    assert_eq!(target_of("C:\\a\\b.exe"), "C:\\a\\b.exe");
    assert!(!is_url("C:\\x\\https.txt"));
  }

  #[test]
  fn bare_tools_resolve_to_system32() {
    let p = system_tool("rundll32.exe");
    assert!(p.to_lowercase().ends_with("system32\\rundll32.exe"), "{p}");
    assert_eq!(system_tool("C:\\x\\y.exe"), "C:\\x\\y.exe");
    assert_eq!(system_tool("does-not-exist-xyz.exe"), "does-not-exist-xyz.exe");
  }
}
