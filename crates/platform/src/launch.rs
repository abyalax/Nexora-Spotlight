use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

fn off_thread(job: impl FnOnce() + Send + 'static) {
  let spawned = std::thread::Builder::new()
    .name("spotlight-launch".into())
    .spawn(move || {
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
  ["http://", "https://", "mailto:", "ftp://"]
    .iter()
    .any(|p| t.starts_with(p))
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

fn shell_verb(verb: &str, file: &str, params: Option<&str>) -> bool {
  let verb = HSTRING::from(verb);
  let file_h = HSTRING::from(file);
  let r = unsafe {
    match params {
      Some(p) => ShellExecuteW(None, &verb, &file_h, &HSTRING::from(p), None, SW_SHOWNORMAL),
      None => ShellExecuteW(None, &verb, &file_h, None, None, SW_SHOWNORMAL),
    }
  };
  let ok = (r.0 as isize) > 32;
  if !ok {
    crate::log::line("launch", &format!("ShellExecute {verb} failed ({}) for {file}", r.0 as isize));
  }
  ok
}

/// True for `shell:` monikers (Store apps): they have no program file to elevate or to show in Explorer.
pub fn is_moniker(path: &str) -> bool {
  path.trim_start().to_ascii_lowercase().starts_with("shell:")
}

/// Package family name of a Store app moniker (`shell:AppsFolder\<family>!<app id>`).
pub fn package_family(moniker: &str) -> Option<&str> {
  let rest = moniker.trim_start().get("shell:".len()..)?;
  let rest = rest.strip_prefix("AppsFolder\\").or_else(|| rest.strip_prefix("appsfolder\\"))?;
  let family = rest.split('!').next()?;
  (!family.is_empty() && rest.contains('!')).then_some(family)
}

/// Execution alias of a Store app, e.g. `wt.exe` of Windows Terminal. Windows lists them per package under
/// `%LOCALAPPDATA%\Microsoft\WindowsApps\<family>`, and a program started from there can be elevated.
fn store_alias(moniker: &str) -> Option<std::path::PathBuf> {
  let family = package_family(moniker)?;
  let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    .join("Microsoft")
    .join("WindowsApps")
    .join(family);
  let mut exes: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
    .ok()?
    .flatten()
    .map(|e| e.path())
    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
    .collect();
  exes.sort();
  exes.into_iter().next()
}

/// Starts `path` elevated (the UAC prompt appears) through the `runas` verb. A Store app is elevated through its
/// execution alias (Windows Terminal, PowerShell, Notepad ...); one without an alias is tried as-is.
pub fn open_as_admin(path: &str) {
  let mut target = target_of(path);
  if is_moniker(&target) {
    match store_alias(&target) {
      Some(alias) => target = alias.to_string_lossy().to_string(),
      None => crate::log::line("launch", &format!("no execution alias for {target}, trying runas directly")),
    }
  }
  crate::log::line("launch", &format!("run as admin {target}"));
  off_thread(move || {
    shell_verb("runas", &target, None);
  });
}

pub fn open(path: &str) {
  let target = target_of(path);
  crate::log::line("launch", &format!("open {target}"));
  // `run:<file>|<params>` starts a program with arguments (system tools, special folders).
  if let Some(spec) = target.strip_prefix("run:") {
    let (file, params) = spec.split_once('|').unwrap_or((spec, ""));
    let (file, params) = (file.to_string(), params.to_string());
    off_thread(move || {
      shell_open(&file, (!params.is_empty()).then_some(params.as_str()));
    });
    return;
  }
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

/// Runs `path` elevated (UAC prompt). Shortcuts are passed as they are so their arguments and working folder are kept;
/// when Windows refuses the shortcut, the program it points to is tried instead.
pub fn run_as_admin(path: &str) {
  let target = target_of(path);
  crate::log::line("launch", &format!("run as administrator {target}"));
  off_thread(move || {
    if is_url(&target) || is_store_app(&target) {
      return;
    }
    if shell_verb("runas", &target, None) {
      return;
    }
    let program = crate::pick::resolve_shortcut(&target);
    if let Some(exe) = program.filter(|t| t != &target && std::path::Path::new(t).is_file()) {
      shell_verb("runas", &exe, None);
    }
  });
}

/// Opens Explorer with `path` selected. A shortcut shows the program it points to, like the Start menu does.
pub fn reveal(path: &str) {
  let target = target_of(path);
  crate::log::line("launch", &format!("open file location {target}"));
  off_thread(move || {
    if is_url(&target) || is_store_app(&target) {
      return;
    }
    let shown = crate::pick::resolve_shortcut(&target)
      .filter(|t| std::path::Path::new(t).exists())
      .unwrap_or(target);
    let arg = format!("/select,\"{}\"", shown.replace('/', "\\"));
    shell_open("explorer.exe", Some(&arg));
  });
}

/// `shell:AppsFolder\..` monikers (Store apps) have no file on disk, so they can not be elevated or revealed.
pub fn is_store_app(target: &str) -> bool {
  target.trim_start().to_ascii_lowercase().starts_with("shell:")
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
  use super::{is_moniker, is_url, package_family, system_tool, target_of};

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
  fn store_apps_are_monikers_and_files_are_not() {
    assert!(is_moniker("shell:AppsFolder\\X!App"));
    assert!(is_moniker("  SHELL:AppsFolder\\X!App"));
    assert!(!is_moniker("C:\\a\\b.exe"));
  }

  #[test]
  fn package_family_is_read_from_the_moniker() {
    assert_eq!(
      package_family("shell:AppsFolder\\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
      Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
    );
    assert_eq!(package_family("C:\\a\\b.exe"), None);
    assert_eq!(package_family("shell:AppsFolder\\NoAppId"), None);
  }

  #[test]
  fn bare_tools_resolve_to_system32() {
    let p = system_tool("rundll32.exe");
    assert!(p.to_lowercase().ends_with("system32\\rundll32.exe"), "{p}");
    assert_eq!(system_tool("C:\\x\\y.exe"), "C:\\x\\y.exe");
    assert_eq!(system_tool("does-not-exist-xyz.exe"), "does-not-exist-xyz.exe");
  }
}
