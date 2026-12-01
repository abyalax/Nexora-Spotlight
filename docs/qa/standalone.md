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
11. Icon pack: after install `%APPDATA%\nexora\icons` exists and the exe is small (no icons inside). Apps such as Chrome, Word,
    Visual Studio Code show pack icons; `explorer.exe`/`cmd.exe` show Finder/Terminal; an app with no close match keeps its Windows icon.
12. Second start: no copy happens (log has no `copied N icons` line). Delete the folder, start the exe from `target\release`: it is refilled.
13. Select an app, press `F2` (or right click -> *Change icon*): icon list opens, first image selected. Type `chrome`, `Enter`: that app has the new icon in
    Apps and in search, `icon_overrides.txt` has a `pack:` line. `F2` -> `Automatic icon` removes it. `Esc` clears text, `Esc` again goes back.
14. Typing: the caret is a thin bar that blinks about once a second and is solid while keys are pressed, in the main input, in the icon
    picker and in the quick-key chip (`Tab` on an action). A very long query (type 100+ characters) scrolls so the
    last characters and the caret stay visible; `Backspace` brings the start back.
15. Type `google` and press Enter on "Search the web": the browser opens `google.com/search?q=...` with the words. With
    `browser=<helium.exe>` in `settings.cfg` (+ `--reload`) it opens in that browser.
16. File search: folders appear next to files; no entry is repeated; no `.exe/.dll/.py/.ts/.js/.html` and nothing from `node_modules` or `build`.
    An old `search_exclude.txt` has the `# defaults: 2` block appended.
17. Two monitors with different scaling: put the mouse on the second one, press the hot key: the panel opens there, correctly sized.
18. Right click an app in the quick search suggestions: menu with *Run as administrator* (UAC prompt, app starts elevated), *Open file location*
    (Explorer opens with the program selected; for a Start-menu shortcut it selects the real `.exe`), *Change icon* (icon picker opens) and
    *Add new icon to pack (AppData)* (file dialog; the image is copied to `%APPDATA%\nexora\icons` and used for that app). Same menu in Applications mode.
    A Store app only lists the two icon entries. A file only lists *Open file location*. `Esc`, a click outside or typing closes the menu.
19. Labels are English everywhere: `Applications`, `Files`, `Clipboard`, and in Files mode `Images`, `Video`, `Documents`, `Music`.

_Not run. Written without a Windows build._
