# Contributing

Bug reports and pull requests are welcome.

## Reporting a bug

Please say:

- your version of Windows (press Win+R, run `winver`)
- which of *Replace taskbar* and *Tray icons* were on
- what you did, what you expected and what happened
- what `app\clearbar.log` says, if that file exists

Read the log before you post it, as it may name folders on your computer.
**Never post `app\files.cache`:** it lists the names and places of your files.

## Changing the code

1. Install the [.NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0).
2. Quit clearbar if it runs from this folder (`app\clearbar.exe --quit`), then run `.\build.ps1`.
3. Try your change with *Replace taskbar* and *Tray icons* both off and both on.

There are no automated tests yet; GitHub only checks that the code builds.

A few things to keep:

- No packages, and no network requests.
- Anything that stands in for a part of Windows is off by default, and Windows takes over again when clearbar ends, even after a crash.
- Nothing slow on the thread that draws.
- Short, plain wording in menus.

## Where things are

| | |
|---|---|
| `BarWindow` | the bar itself, and the space it reserves |
| `Panels`, `SearchPanel`, `QuickPanel`, `CalendarPanel`, `PreviewPanel`, `TrayPanel` | the panels |
| `Menus`, `MenuWindow` | the menus |
| `Search`, `FileIndex` | search |
| `Stage`, `Direct`, `Motion` | opening, closing and moving smoothly |
| `Glass`, `GlassPanel`, `LiveGlass` | the glass |
| `Taskbar` | hiding the Windows taskbar, and the process that brings it back |
| `Tray`, `TrayFinder` | tray icons |
| `Theme` | settings |
| `Packaged` | what differs in the Microsoft Store version |
| `Native` | calls into Windows |
