# nexora-spotlight

A fast and lightweight launcher for Windows 11, written in Rust. It was split out of
[Nexora-Desktop](https://github.com/abyalax/Nexora-Desktop) (`nexora-search`) and now lives in its own repository and
runs as a single standalone executable, `nexora-spotlight.exe`.

> nexora-spotlight is an independent project. It is not affiliated with, endorsed by or sponsored by Apple Inc.
> "Spotlight" is used here only as a descriptive name for a search launcher.

![Spotlight](assets/screenshots/quick-search.png)

## Features

- **Apps, Files, Actions and Clipboard** modes in one glass panel. Type to search, switch mode with `Ctrl` + `1` … `4`.
- Built-in calculator, recent files with thumbnails, file-type filters and "Show More".
- **Actions** with your own quick keys (stored in `actions.txt`).
- Optional **clipboard history**, kept in memory only (last 8 hours).
- One instance per config directory. A second launch with flags talks to the running instance.

## Hot keys

| Shortcut                   | Action                                                            |
| -------------------------- | ----------------------------------------------------------------- |
| `Alt` + `Space`            | Spotlight (configurable: `search_hotkey_mod`, `search_hotkey_vk`) |
| `Ctrl` + `Shift` + `Space` | Apps mode                                                         |
| `Ctrl` + `1` … `4`         | Inside Spotlight: Apps · Files · Actions · Clipboard              |
| `Esc`                      | Close                                                             |

## Command line

```text
nexora-spotlight.exe                 start (or do nothing if it is already running)
nexora-spotlight.exe --toggle        open or close the search panel in the running instance
nexora-spotlight.exe --mode <name>   toggle a mode: search | apps | files | actions | clipboard
nexora-spotlight.exe --reload        re-read settings.cfg in the running instance
nexora-spotlight.exe --quit          close the running instance
nexora-spotlight.exe --parent <pid>  exit when that process ends
```

## Settings

Settings live in `%APPDATA%\nexora-spotlight\settings.cfg` (override the folder with `SPOTLIGHT_CONFIG_DIR`). The file is
plain `key=value` lines; unknown keys and bad values are ignored, numbers are clamped. A settings window is not built
yet, so edit the file and run `nexora-spotlight.exe --reload` (or restart the app).

| Key                   | Values                                           | Default   |
| --------------------- | ------------------------------------------------ | --------- |
| `theme`               | `auto`, `light`, `dark`                          | `auto`    |
| `material`            | `glass`, `blur`, `black`                         | `glass`   |
| `style`               | `frosted`, `clear`, `vivid`                      | `clear`   |
| `blur`                | 0-100                                            | 60        |
| `transparency`        | 0-100                                            | 50        |
| `refraction`          | `true`, `false`                                  | `true`    |
| `accent`              | 0-7 (palette) or 255 (Windows accent)            | 0         |
| `icon_style`          | `default`, `dark`, `clear`, `tinted`             | `default` |
| `icon_tint`           | 0-255                                            | 0         |
| `icon_variant`        | 0 follow theme, 1 light, 2 dark                  | 0         |
| `icon_plates`         | `true`, `false`                                  | `true`    |
| `clock_24h`           | `true`, `false`                                  | `true`    |
| `clipboard_history`   | `true`, `false`                                  | `true`    |
| `search_hotkey_mod`   | 0 none, 1 Alt, 2 Ctrl, 4 Shift, 8 Win            | 1         |
| `search_hotkey_vk`    | virtual-key code (32 = Space)                    | 32        |
| `search_transparency` | 0-100                                            | 88        |
| `search_scale`        | 50-200 (percent)                                 | 100       |
| `search_anim_speed`   | 0 = 0.5x, 1 = 0.75x, 2 = 1x, 3 = 1.25x, 4 = 1.5x | 2         |

Optional files in the same folder: `actions.txt` (quick keys, `id=key` per line), `pins.txt` and `recents.txt` (app paths,
one per line, used for the suggestions row).

## Build

Requires Windows 11 and the Rust toolchain pinned in `rust-toolchain.toml`.

```powershell
cargo build --release          # target\release\nexora-spotlight.exe
cargo test -p spotlight-core   # pure-Rust tests, also run on Linux/macOS
.\installer\build-installer.ps1   # installer + portable zip into dist\ (needs Inno Setup 6)
```

The `fonts` folder (`assets\fonts`) must sit next to the executable; the installer and the zip include it.

## Layout

| Crate             | Role                                                                                           |
| ----------------- | ---------------------------------------------------------------------------------------------- |
| `crates/core`     | `spotlight-core`: modes, actions, ranking, categories, IPC format, settings (no OS code)       |
| `crates/platform` | `spotlight-platform`: Win32 services (apps index, file search, icons, text, clipboard, launch) |
| `crates/ui`       | `spotlight-ui`: Windows.UI.Composition host, glass panel, drawing surface                      |
| `crates/app`      | `nexora-spotlight`: the executable (panel, hot keys, tray, instance handling)                  |

See [docs/architecture.md](docs/architecture.md) and [docs/decisions/0001-split-from-nexora-desktop.md](docs/decisions/0001-split-from-nexora-desktop.md).

## License

PolyForm Noncommercial 1.0.0, see [LICENSE.md](LICENSE.md). The bundled Inter font is under its own license
(`assets/fonts/Inter-LICENSE.txt`).
