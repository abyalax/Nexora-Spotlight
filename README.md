# nexora-spotlight

A fast and lightweight launcher for Windows 11, written in Rust. It runs as a single standalone executable,
`nexora-spotlight.exe`.

> nexora-spotlight is an independent project. It is not affiliated with, endorsed by or sponsored by Apple Inc.
> "Spotlight" is used here only as a descriptive name for a search launcher.

![Spotlight](assets/screenshots/quick-search.png)

## Features

- **Apps, Files, Actions and Clipboard** modes in one glass panel. Type to search, switch mode with `Ctrl` + `1` … `4`.
- Built-in calculator, recent files with thumbnails, file-type filters and "Show More".
- **Actions** with your own quick keys (stored in `actions.txt`).
- Optional **clipboard history**, kept in memory only (last 8 hours).
- **Icon pack** from `%APPDATA%\nexora\icons`: apps and files get a pack icon by loose name match (`Google Chrome`,
  `chrome.exe` and `Chrome` all find the Chrome icon). **F2** changes the icon of the selected app; right click on an app or file opens a menu
  (Run as administrator, Open file location, Change icon, Add new icon to pack).
- File search lists files **and folders**, never the same entry twice, and opens on the monitor the mouse is on.
- One instance per config directory. A second launch with flags talks to the running instance.

## Hot keys

| Shortcut                    | Action                                                            |
| --------------------------- | ----------------------------------------------------------------- |
| `Alt` + `Space`             | Spotlight (configurable: `search_hotkey_mod`, `search_hotkey_vk`) |
| `[Mod]` + `Shift` + `Space` | Apps mode (uses same modifier as search hotkey)                   |
| `Ctrl` + `1` … `4`          | Inside Spotlight: Apps · Files · Actions · Clipboard              |
| `Esc`                       | Close                                                             |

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

Settings live in `C:\Users\abya\AppData\Roaming\nexora\settings.cfg` (override the folder with `SPOTLIGHT_CONFIG_DIR`). The file is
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
| `icon_pack`           | `true`, `false` (use the icon pack)              | `true`    |
| `browser`             | `default`, or the path of a browser `.exe`       | `default` |
| `clock_24h`           | `true`, `false`                                  | `true`    |
| `clipboard_history`   | `true`, `false`                                  | `true`    |
| `search_hotkey_mod`   | 0 none, 1 Alt, 2 Ctrl, 4 Shift, 8 Win            | 1         |
| `search_hotkey_vk`    | virtual-key code (32 = Space)                    | 32        |
| `search_transparency` | 0-100                                            | 88        |
| `search_scale`        | 50-200 (percent)                                 | 100       |
| `search_anim_speed`   | 0 = 0.5x, 1 = 0.75x, 2 = 1x, 3 = 1.25x, 4 = 1.5x | 2         |

### Search Panel Configuration

- **`search_scale`** (50-200): Controls the size of the search panel as a percentage of the default size. Set to `85` for a slightly smaller panel (85% of normal size). Lower values make the panel more compact, higher values make it larger.

- **`search_hotkey_mod`** (0-8): Modifier key for the global hotkey. The value is a bitmask that can be combined:
  - `0` = no modifier
  - `1` = Alt
  - `2` = Ctrl
  - `4` = Shift
  - `8` = Win (Windows key)
  - Combine by adding values (e.g., `3` = Alt+Ctrl, `5` = Alt+Shift)
  - Default is `1` (Alt)

- **`search_hotkey_vk`** (virtual-key code): The key code for the global hotkey. Common values:
  - `32` = Space (default)
  - `112` = F1
  - `115` = F4
  - See [Virtual Key Codes](https://learn.microsoft.com/en-us/windows/win32/inputdev/virtual-key-codes) for a complete list

- **`search_transparency`** (0-100): Controls the opacity of the search panel background. Lower values are more transparent, higher values are more opaque. Set to `75` for semi-transparent (75% opacity). Default is `88`.

- **`search_anim_speed`** (0-4): Controls the animation speed of panel open/close transitions:
  - `0` = 0.5x (slower)
  - `1` = 0.75x
  - `2` = 1x (normal speed, default)
  - `3` = 1.25x (faster)
  - `4` = 1.5x (fastest)

### Example Configuration

To customize the search panel with a smaller size, custom hotkey, and semi-transparent appearance:

```ini
search_scale=85
search_hotkey_mod=1
search_hotkey_vk=32
search_transparency=75
search_anim_speed=2
```

After editing `settings.cfg`, run `nexora-spotlight.exe --reload` to apply changes without restarting.

### Icons

The icon pack (`assets/icons`, ~35 MB of PNG) is **not built into the exe**. The installer copies it to
`%APPDATA%\nexora\icons`; a portable or `cargo run` build copies it there on first start from an `icons` folder next
to the exe or the repository's `assets\icons` (set `SPOTLIGHT_ICONS_SRC` to use another folder). Only the icons that
are shown get decoded, and decoded icons are kept for the whole session.

Every app and file icon is looked up in the pack first. Names are matched loosely (noise such as `icon`, `wShadow`,
`Regular` is ignored, a shared vendor word like `Adobe` is not enough), and the Windows icon is used only when nothing
in the pack is close. Windows tools map to fixed icons (`explorer.exe` -> Finder, `cmd.exe` -> Terminal ...), documents
to their type icon, folders to a folder icon.

**Change an icon:** select an app, press `F2` (or right click it and choose *Change icon*), type part of an icon name or an image path, `Enter`.

**Right click menu:** on an app (quick search suggestions and the Applications list): *Run as administrator*, *Open file location*, *Change icon*, *Add new icon to pack (AppData)*
(pick an image: it is copied to `%APPDATA%\nexora\icons` and used for that app). On a file: *Open file location*. Store apps have no file, so they only get the two icon entries.
`Up`/`Down` + `Enter` work in the menu, `Esc` or a click elsewhere closes it.
`Automatic icon` (first row) goes back to the match. `Esc` clears the text, a second `Esc` leaves. Choices are saved in
`icon_overrides.txt`.

### Web search and the browser

Links open with the Windows default browser. If that is not the browser you use (for example Helium), set
`browser=C:\path\to\your\browser.exe` in `settings.cfg` and run `--reload`; the link is then passed to that program
as its argument. `launch` lines in `nexora-spotlight.log` show what was opened.

### File search

File search walks your user folder and lists files and folders. `search_exclude.txt` decides what it skips: folder
names (`node_modules`, `build`, `.*` ...) and, with `*.ext` lines, file types. By default `*.exe *.dll *.py *.ts *.js
*.html` are skipped. An `search_exclude.txt` from an older version gets those lines appended once.

Optional files in the same folder: `actions.txt` (quick keys, `id=key` per line), `icon_overrides.txt` (written by F2), `pins.txt` and `recents.txt` (app paths,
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
