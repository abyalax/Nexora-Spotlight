# Standalone checks

Run on Windows 11 with a release build (`cargo build --release`, plus the `fonts` folder next to the exe).

1. Start `nexora-spotlight.exe`: it appears in Task Manager and the tray; starting it again leaves one process.
2. `Alt+Space` opens the panel; again closes it. `Alt+Shift+Space` opens Apps mode (follows search hotkey modifier). `Ctrl+1…4` switch modes.
3. Type a query: apps, files, a calculator expression and a web-search row all appear. The UI text is English.
4. Run `Toggle Dark Mode`: the theme flips and `settings.cfg` has `theme=dark` or `theme=light`.
5. Edit `settings.cfg` (for example `search_scale=150`), run `nexora-spotlight.exe --reload`, open the panel: applied.
6. `nexora-spotlight.exe --mode files` opens Files mode; running it again closes it. `--quit` ends the process.
7. `nexora-spotlight.exe --parent <pid>`: the process ends when that process ends.
8. Set `SPOTLIGHT_CONFIG_DIR` to an empty folder: settings, `actions.txt` and the log are created there only. Default is `%APPDATA%\nexora`.
9. Clipboard history: copy text, open Clipboard mode, the entry is listed; `clipboard_history=false` stops recording.
10. `nexora-spotlight.log` has no errors.

_Not run. Written without a Windows build._
