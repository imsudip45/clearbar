# clearbar in Rust

This folder holds clearbar itself, written in Rust. It draws with the processor only, so it needs no graphics card, and it is made to use as little memory as possible. What it does and how it is used is described in the [README of the project](../README.md). The version before it, in C#, is in `src` and is no longer built.

## How it is made

- One thread owns all windows and draws them. Slow things run on short-lived threads and hand their result over.
- What needs much memory runs in a second, short-lived clearbar: the list of file names, looking for updates and loading them.
- Nothing is drawn while nothing changes. Moving themes are drawn 30 times a second in the line and the dock, and 60 times in an open panel, in step with the screen.
- Libraries: Microsoft's `windows`, for calling Windows, and `serde_json`, for the settings.

## Taking the place of the taskbar

Only the windows of the taskbars are hidden, and no setting of Windows is changed. A second, very small clearbar process waits until the first one ends, however that happens, and shows the taskbar again. It also shows it while the first one does not answer, and starts clearbar again after a crash. `clearbar.exe --restore` shows the taskbar at any time.

The Windows key needs a keyboard hook while clearbar has the place of the taskbar. It looks at whether that key was pressed alone. Which other key was pressed is neither looked at nor kept.

## How tray icons work

Programs send their tray icons to the Windows taskbar. While tray icons are on, clearbar receives these messages first and passes each of them on unchanged, so the tray of Windows stays complete. Microsoft has not documented these messages, so a second, very small clearbar process watches the first one. If the first one stops answering, the second one ends it within about seven seconds and starts it again. Windows carries on alone in between.

## Privacy

Notifications and Wi-Fi passwords are never stored or sent by clearbar. Passwords go straight to Windows. `tray.json` only keeps how programs want to be told about clicks on their icons.

## Starting with Windows

The switch in the settings writes one line named `clearbar` to `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`, and takes it out again. Nothing is written until you switch it on.

## Build

Install Rust from rust-lang.org and the C++ build tools of Visual Studio, then:

```powershell
cargo test
cargo build --release
```

`cargo test --release pictures -- --ignored` draws the panels with made-up content into the folder `clearbar-pictures` in the temporary folder. The pictures of the README are in its folder `readme`.

The program is `target\release\clearbar.exe`. It reads `settings.json` and `pins.json` from its own folder, or from another one with `--data <folder>`. `clearbar.exe --quit` closes it. A copy named `clearbar-setup.exe` is the installer.

The names of your files come from the search index of Windows and are kept in `files.list` in the same folder. That list never leaves your computer. A second, short-lived clearbar brings it up to date, so that the first one stays small.

## Files

| File | What it does |
| --- | --- |
| `main.rs` | Brings everything together: screens, pointer, time, and the words it can be started with |
| `top.rs`, `dock.rs`, `menu.rs` | The line, the dock and the menus |
| `panel.rs`, `panels.rs`, `search.rs`, `start.rs` | What the panels have in common, opening and typing, Search, Start |
| `quick.rs`, `switches.rs`, `sound.rs`, `radio.rs` | Quick settings, simple switches, sound, Wi-Fi and Bluetooth |
| `notices.rs`, `popups.rs`, `corner.rs` | Notifications, pop-ups, calendar and the panel with tray icons |
| `tray.rs`, `guard.rs` | Receiving tray icons, and the second process that watches over clearbar |
| `taskbar.rs`, `hide.rs`, `winkey.rs` | Taking the place of the taskbar, a dock that hides, the Windows key |
| `buttons.rs` | Window buttons |
| `monitor.rs`, `vitals.rs`, `parts.rs` | System monitor, measuring, and the small extras in the line |
| `access.rs` | What screen readers read and use |
| `installer.rs`, `updates.rs`, `net.rs`, `place.rs`, `welcome.rs` | Installing and removing, updates and new themes, where clearbar runs from, the first start |
| `previews.rs` | Live pictures of the open windows above the dock |
| `options.rs`, `startup.rs` | Settings and themes, starting with Windows |
| `find.rs`, `files.rs`, `edit.rs` | Finding things and working out sums, the list of files, the text field |
| `win.rs`, `screens.rs` | Windows, screens and the space kept free on them |
| `pix.rs`, `studio.rs`, `shapes.rs` | Drawing: pictures, words and icons, shapes |
| `click.rs` | Leads from a notification to what it is about |
| `scene.rs` | Only for tests: the made-up desktop for the pictures of the README |
| `icons.rs`, `glass.rs`, `ornament.rs`, `theme.rs` | Icons for lists, glass, decorations, settings and themes |
| `apps.rs`, `status.rs`, `worker.rs` | Programs, status, and what is done in the background |
