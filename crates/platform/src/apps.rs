use std::sync::Mutex;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::{
  BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Desktop, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
  SHGetKnownFolderItem, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};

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

static CACHE: Mutex<Option<Vec<App>>> = Mutex::new(None);
static LOADING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn load() -> Vec<App> {
  let mut out = Vec::new();
  unsafe {
    let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else {
      return out;
    };
    let Ok(en) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
      return out;
    };
    loop {
      let mut batch: [Option<IShellItem>; 16] = Default::default();
      let mut got = 0u32;
      if en.Next(&mut batch, Some(&mut got)).is_err() || got == 0 {
        break;
      }
      for item in batch.iter().take(got as usize).flatten() {
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(|p| {
          let s = p.to_string().ok();
          CoTaskMemFree(Some(p.0 as *const _));
          s
        });
        let rel = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().and_then(|p| {
          let s = p.to_string().ok();
          CoTaskMemFree(Some(p.0 as *const _));
          s
        });
        if let (Some(name), Some(rel)) = (name, rel)
          && !name.trim().is_empty()
        {
          out.push(App {
            name,
            path: format!("shell:AppsFolder\\{rel}"),
            origin: Origin::StartMenu,
          });
        }
      }
    }
  }
  // Load desktop shortcuts (D-8.2)
  unsafe {
    let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) else {
      return out;
    };
    let Ok(en) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
      return out;
    };
    loop {
      let mut batch: [Option<IShellItem>; 16] = Default::default();
      let mut got = 0u32;
      if en.Next(&mut batch, Some(&mut got)).is_err() || got == 0 {
        break;
      }
      for item in batch.iter().take(got as usize).flatten() {
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(|p| {
          let s = p.to_string().ok();
          CoTaskMemFree(Some(p.0 as *const _));
          s
        });
        let rel = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().and_then(|p| {
          let s = p.to_string().ok();
          CoTaskMemFree(Some(p.0 as *const _));
          s
        });
        if let (Some(name), Some(rel)) = (name, rel)
          && !name.trim().is_empty()
        {
          out.push(App {
            name,
            path: format!("shell:AppsFolder\\{rel}"),
            origin: Origin::Desktop,
          });
        }
      }
    }
  }
  out.sort_by_key(|a| a.name.to_lowercase());
  out.dedup_by(|a, b| a.path == b.path);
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
