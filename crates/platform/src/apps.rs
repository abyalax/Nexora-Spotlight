use std::collections::HashSet;
use std::sync::Mutex;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::SystemServices::SFGAO_FOLDER;
use windows::Win32::UI::Shell::{
  BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Desktop, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
  SHGetKnownFolderItem, SIGDN, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::GUID;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
  pub name: String,
  pub path: String,
  pub origin: Origin,
}

/// Origin of an app entry for Launchpad (D-8.2)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
  Added,
  StartMenu,
  Desktop,
}

/// Desktop entries with these extensions count as launchable apps; documents and folders are not apps.
const DESKTOP_APP_EXTS: [&str; 4] = ["lnk", "exe", "url", "appref-ms"];

static CACHE: Mutex<Option<Vec<App>>> = Mutex::new(None);
static LOADING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Reads one display-name flavour of a shell item and frees the COM string.
fn display(item: &IShellItem, kind: SIGDN) -> Option<String> {
  unsafe {
    item.GetDisplayName(kind).ok().and_then(|p| {
      let s = p.to_string().ok();
      CoTaskMemFree(Some(p.0 as *const _));
      s
    })
  }
}

fn is_folder(item: &IShellItem) -> bool {
  unsafe {
    item
      .GetAttributes(SFGAO_FOLDER)
      .is_ok_and(|a| a.0 & SFGAO_FOLDER.0 != 0)
  }
}

fn has_app_ext(path: &str) -> bool {
  let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
  DESKTOP_APP_EXTS.contains(&ext.as_str())
}

/// Shell shows `Name.lnk` when "file name extensions" is on; the launcher wants the bare name.
fn strip_shortcut_ext(name: &str) -> String {
  let lower = name.to_ascii_lowercase();
  for ext in [".lnk", ".url", ".appref-ms"] {
    if lower.ends_with(ext) {
      return name[..name.len() - ext.len()].to_string();
    }
  }
  name.to_string()
}

/// Enumerates the files of a known shell folder into `out`. Folders are skipped, and Desktop entries must be real
/// app shortcuts and carry their file-system path (the Apps-folder moniker only exists for Start Menu apps).
fn enumerate(folder_id: &GUID, origin: Origin, out: &mut Vec<App>) {
  unsafe {
    let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(folder_id, KF_FLAG_DEFAULT, None) else {
      return;
    };
    let Ok(en) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
      return;
    };
    loop {
      let mut batch: [Option<IShellItem>; 16] = Default::default();
      let mut got = 0u32;
      if en.Next(&mut batch, Some(&mut got)).is_err() || got == 0 {
        break;
      }
      for item in batch.iter().take(got as usize).flatten() {
        if is_folder(item) {
          continue;
        }
        let Some(name) = display(item, SIGDN_NORMALDISPLAY) else {
          continue;
        };
        let name = strip_shortcut_ext(&name);
        if name.trim().is_empty() {
          continue;
        }
        let path = match origin {
          Origin::Desktop => match display(item, SIGDN_FILESYSPATH) {
            Some(p) if has_app_ext(&p) => p,
            _ => continue,
          },
          _ => match display(item, SIGDN_PARENTRELATIVEPARSING) {
            Some(rel) => format!("shell:AppsFolder\\{rel}"),
            None => continue,
          },
        };
        out.push(App { name, path, origin });
      }
    }
  }
}

fn load() -> Vec<App> {
  let mut out = Vec::new();
  enumerate(&FOLDERID_AppsFolder, Origin::StartMenu, &mut out);
  let start_names: HashSet<String> = out.iter().map(|a| a.name.to_lowercase()).collect();
  let mut desktop = Vec::new();
  enumerate(&FOLDERID_Desktop, Origin::Desktop, &mut desktop);
  // A desktop shortcut to an app that already has a Start Menu entry would only show up twice.
  out.extend(
    desktop
      .into_iter()
      .filter(|a| !start_names.contains(&a.name.to_lowercase())),
  );
  out.sort_by_key(|a| a.name.to_lowercase());
  // Sorted by name, so equal names are neighbours: the same app listed twice (Start Menu and Desktop, or two
  // shortcuts to one program) shows up once.
  out.dedup_by(|a, b| a.path == b.path || a.name.eq_ignore_ascii_case(&b.name));
  out
}

pub fn refresh(notify: impl Fn() + Send + 'static) {
  if LOADING.swap(true, std::sync::atomic::Ordering::AcqRel) {
    return;
  }
  std::thread::spawn(move || {
    unsafe {
      let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let list = load();
    crate::log::line("apps", &format!("index: {} apps", list.len()));
    // The icon pack matches on display names ("Google Chrome"), not only on file names ("chrome.exe").
    crate::iconpack::set_app_names(list.iter().map(|a| (a.path.as_str(), a.name.as_str())));
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some(list);
    LOADING.store(false, std::sync::atomic::Ordering::Release);
    notify();
  });
}

pub fn snapshot() -> Vec<App> {
  CACHE
    .lock()
    .unwrap_or_else(|e| e.into_inner())
    .clone()
    .unwrap_or_default()
}

pub fn is_loaded() -> bool {
  CACHE.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}
