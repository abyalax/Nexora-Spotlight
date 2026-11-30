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

pub fn open(path: &str) {
  let path = path.split('?').next().unwrap_or(path).to_string();
  off_thread(move || unsafe {
    ShellExecuteW(
      None,
      w!("open"),
      &HSTRING::from(path.as_str()),
      None,
      None,
      SW_SHOWNORMAL,
    );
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
  use super::system_tool;

  #[test]
  fn bare_tools_resolve_to_system32() {
    let p = system_tool("rundll32.exe");
    assert!(p.to_lowercase().ends_with("system32\\rundll32.exe"), "{p}");
    assert_eq!(system_tool("C:\\x\\y.exe"), "C:\\x\\y.exe");
    assert_eq!(system_tool("does-not-exist-xyz.exe"), "does-not-exist-xyz.exe");
  }
}
