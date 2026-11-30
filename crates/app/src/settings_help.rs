//! Settings help for `nexora-spotlight.exe`.
//! For now, settings are managed by editing `settings.cfg` directly.
//! TODO: Implement a proper settings UI with Win32 controls.

pub fn show() {
  let lines = [
    "Settings dialog not yet implemented - edit settings.cfg directly",
    "Available settings:",
    "  search_hotkey_mod (0=none, 1=alt, 2=ctrl, 4=shift, 8=win) - default: 1 (alt)",
    "  search_hotkey_vk (virtual key code, e.g., 32=VK_SPACE) - default: 32",
    "  Note: Apps hotkey uses the same modifier as search hotkey plus Shift",
    "  search_transparency (0-100) - default: 88",
    "  search_anim_speed (0=0.5x, 1=0.75x, 2=1.0x, 3=1.25x, 4=1.5x) - default: 2",
    "  search_scale (50-200, UI scale percentage) - default: 100",
    "After editing settings.cfg, run `nexora-spotlight.exe --reload` (or quit and restart) to apply changes",
  ];
  for line in lines {
    spotlight_platform::log::line("settings", line);
  }
}
