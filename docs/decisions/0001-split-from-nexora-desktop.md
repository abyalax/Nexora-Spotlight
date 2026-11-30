# 0001 - Split Spotlight out of Nexora-Desktop

Status: accepted

## Context

In Nexora-Desktop the launcher was the second binary `nexora-search` of the `nexora-app` crate (see that repository's
ADR-0011). It shared four modules (`paths`, `prefs`, `motion`, `popup`) with the main app and talked to it through a
window message for the actions that needed Mission, Stage or saved settings.

## Decision

1. `nexora-search` becomes `nexora-spotlight`, a standalone repository and a standalone executable.
2. The code it needs from `nexora-core`, `nexora-platform` and `nexora-ui` is copied into trimmed crates
   `spotlight-core`, `spotlight-platform` and `spotlight-ui`; nothing is shared with Nexora-Desktop any more.
3. `settings` is a small module of its own (theme, glass look, accent, icon style, hot keys, panel options). The
   Nexora-wide `Settings` type is not carried over. Keys keep their Nexora names, so a `settings.cfg` copied from Nexora
   still loads the Spotlight keys and ignores the rest.
4. The actions that needed the main app are gone: `Mission` and `Stage` (Nexora-only). `Dark mode` now flips the theme
   in Spotlight's own `settings.cfg`.
5. The main-app channel (`MainAction`, `ask_main`, `ensure_running`) is removed. `--reload` is a new command line flag
   that replaces "the Settings window told me to reload".
6. The UI is English only. The Indonesian source strings and the translation table are gone; the strings in the code
   are the English ones.
7. Config folder is `%APPDATA%\nexora-spotlight` (`SPOTLIGHT_CONFIG_DIR` overrides it); the old `NACRE_*` variables and the
   legacy `Nacre` migration are dropped.

## Consequences

- Spotlight can be built, released and versioned without Nexora-Desktop.
- Bug fixes in the shared Win32 code now have to be made in both repositories.
- Not built or run on Windows when this split was made: run the checks in `docs/qa/standalone.md` first.
