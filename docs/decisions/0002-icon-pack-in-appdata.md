# 0002 - Icon pack lives in AppData, matched loosely

Status: accepted

## Context

`assets/icons` is ~35 MB of PNG. `iconpack` already read a folder at run time, but nothing pointed it anywhere, the
installer did not ship it, and it matched app names exactly (`chrome.exe` was never replaced).

## Decision

1. The pack is never embedded in the exe. The installer copies it to `%APPDATA%\nexora\icons`; `iconseed` fills the folder on
   first start for portable and `cargo run` builds (same-size files are skipped).
2. Matching is by tokens (`iconpack::score`): noise words dropped, best overlap wins, vendor words alone never match,
   plain `Regular` variants beat shadow/night/alternative ones. Windows tools have fixed aliases, documents map by extension,
   folders get one folder icon; documents and folders are never matched by name.
3. The app index tells the pack each app's display name, so `Google Chrome` is matched, not only `chrome.exe`.
4. Decoded icons are cached for the process (`icons::load_image`), because the panel is rebuilt on every open.
5. Per-app choices (F2) are stored in `icon_overrides.txt`; images inside the pack are stored as `pack:<relative path>`.

## Consequences

- The exe stays small; the pack can be replaced or extended by dropping PNGs into the folder.
- A loose match can pick a sibling brand's icon; use F2, or `icon_pack=false` to turn the pack off.
- Not built or run on Windows when written: see `docs/qa/standalone.md`, items 11-17.
