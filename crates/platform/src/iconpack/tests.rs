use super::scan::entry_for;
use super::*;

fn state_with(names: &[&str]) -> State {
  State {
    enabled: true,
    entries: names
      .iter()
      .filter_map(|n| entry_for(Path::new("pack").join(format!("{n}.png"))))
      .collect(),
    ..Default::default()
  }
}

fn hit(s: &State, app: &str) -> String {
  resolve(s, app)
    .unwrap_or_default()
    .rsplit(['\\', '/'])
    .next()
    .unwrap_or("")
    .to_string()
}

#[test]
fn noise_words_and_years_are_dropped() {
  assert_eq!(tokens("Big Sur Netflix Altern Regular"), ["netflix"]);
  assert_eq!(tokens("BigSur Spotify White wShadow"), ["spotify"]);
  assert_eq!(tokens("Microsoft Word icon Regular"), ["microsoft", "word"]);
  assert_eq!(tokens("Adobe Photoshop 2024"), ["adobe", "photoshop"]);
  assert_eq!(tokens("trashempty@2x"), ["trashempty"]);
}

#[test]
fn exe_and_uwp_aliases_map_windows_tools_to_pack_icons() {
  let s = state_with(&["Finder", "Calculator", "Terminal", "Mail", "Launchpad", "Settings"]);
  assert_eq!(hit(&s, "C:\\Windows\\explorer.exe"), "Finder.png");
  assert_eq!(hit(&s, "C:\\Windows\\System32\\calc.exe"), "Calculator.png");
  assert_eq!(
    hit(&s, "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
    "Calculator.png"
  );
  assert_eq!(
    hit(
      &s,
      "shell:AppsFolder\\microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.mail"
    ),
    "Mail.png"
  );
  assert_eq!(hit(&s, "spotlight:launchpad"), "Launchpad.png");
  assert_eq!(
    hit(&s, "C:\\Windows\\ImmersiveControlPanel\\SystemSettings.exe"),
    "Settings.png"
  );
}

#[test]
fn similar_names_redirect_to_the_pack_icon() {
  let mut s = state_with(&[
    "Chrome",
    "Visual Studio Code Regular",
    "Adobe Photoshop Regular",
    "Big Sur Telegram wShadow",
    "googledrive",
    "7-zip",
    "Brave Browser Alterntavie icon Regular",
  ]);
  let apps = [
    (
      "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
      "Google Chrome",
    ),
    (
      "C:\\Users\\a\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe",
      "Visual Studio Code",
    ),
    ("shell:AppsFolder\\Adobe.Photoshop", "Adobe Photoshop 2025"),
    ("C:\\Apps\\Telegram.exe", "Telegram Desktop"),
    ("shell:AppsFolder\\Google.Drive", "Google Drive"),
    ("C:\\Program Files\\7-Zip\\7zFM.exe", "7-Zip File Manager"),
    ("C:\\Program Files\\BraveSoftware\\brave.exe", "Brave"),
  ];
  s.names = apps.iter().map(|(p, n)| (path_key(p), n.to_string())).collect();
  assert_eq!(hit(&s, apps[0].0), "Chrome.png");
  assert_eq!(hit(&s, apps[1].0), "Visual Studio Code Regular.png");
  assert_eq!(hit(&s, apps[2].0), "Adobe Photoshop Regular.png");
  assert_eq!(hit(&s, apps[3].0), "Big Sur Telegram wShadow.png");
  assert_eq!(hit(&s, apps[4].0), "googledrive.png");
  assert_eq!(hit(&s, apps[5].0), "7-zip.png");
  assert_eq!(hit(&s, apps[6].0), "Brave Browser Alterntavie icon Regular.png");
}

#[test]
fn sharing_only_a_vendor_word_is_not_a_match() {
  let mut s = state_with(&["Adobe Photoshop Regular", "Microsoft Word icon Regular", "Windows"]);
  s.names.insert(path_key("C:\\a\\acro.exe"), "Adobe Acrobat".to_string());
  s.names
    .insert(path_key("C:\\a\\edge.exe"), "Microsoft Edge".to_string());
  s.names
    .insert(path_key("C:\\a\\sec.exe"), "Windows Security".to_string());
  assert!(resolve(&s, "C:\\a\\acro.exe").is_none());
  assert!(resolve(&s, "C:\\a\\edge.exe").is_none());
  assert!(resolve(&s, "C:\\a\\sec.exe").is_none());
  // The exe name `windowssecurity` contains the vendor word `windows`; that is no match either.
  assert!(resolve(&s, "C:\\a\\windowssecurity.exe").is_none());
}

#[test]
fn plain_variant_wins_over_shadow_and_night_mode() {
  let mut s = state_with(&[
    "Big Sur Telegram wShadow",
    "Big Sur Telegram Night-Mode Regular",
    "Big Sur Telegram Regular",
  ]);
  s.names.insert(path_key("C:\\a\\tg.exe"), "Telegram".to_string());
  assert_eq!(hit(&s, "C:\\a\\tg.exe"), "Big Sur Telegram Regular.png");
}

#[test]
fn exact_match_beats_a_looser_one() {
  let mut s = state_with(&["Chrome", "google chrome", "Google_Chrome 2"]);
  s.names.insert(path_key("C:\\a\\c.exe"), "Google Chrome".to_string());
  assert_eq!(hit(&s, "C:\\a\\c.exe"), "google chrome.png");
}

#[test]
fn files_use_their_type_icon_and_unknown_files_get_none() {
  let s = state_with(&["pdf", "word", "excel", "Preview", "Textedit"]);
  assert_eq!(hit(&s, "C:\\docs\\thesis.PDF"), "pdf.png");
  assert_eq!(hit(&s, "C:\\docs\\thesis.docx"), "word.png");
  assert_eq!(hit(&s, "C:\\docs\\budget.xlsx"), "excel.png");
  assert_eq!(hit(&s, "C:\\pics\\a.jpg"), "Preview.png");
  assert_eq!(hit(&s, "C:\\docs\\notes.md"), "Textedit.png");
  assert!(resolve(&s, "C:\\docs\\data.weird").is_none());
  assert!(resolve(&s, "C:\\Windows\\System32\\unknownthing.exe").is_none());
}

#[test]
fn folders_and_documents_are_never_matched_by_name() {
  let s = state_with(&["Chrome", "folder docs"]);
  let dir = std::env::temp_dir().join(format!("iconpack-chrome-{}", std::process::id()));
  let folder = dir.join("Chrome");
  std::fs::create_dir_all(&folder).unwrap();
  assert_eq!(hit(&s, &folder.to_string_lossy()), "folder docs.png");
  assert!(resolve(&s, "C:\\docs\\Chrome notes.weird").is_none());
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn editor_search_matches_all_words_and_prefers_prefix() {
  let mut g = STATE.lock().unwrap();
  *g = Some(state_with(&[
    "Big Sur Netflix Regular",
    "Netflix",
    "Adobe Netflix Tool",
    "Hulu",
  ]));
  drop(g);
  let r = search("netflix", 10);
  let names: Vec<&str> = r.iter().map(|(n, _)| n.as_str()).collect();
  assert_eq!(names[0], "Netflix");
  assert_eq!(names.len(), 3);
  assert_eq!(search("", 2).len(), 2);
  assert!(search("zzz", 5).is_empty());
}
