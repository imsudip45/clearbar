# clearbar

A floating glass bar for Windows 11, with fast search, quick settings and live window pictures. It runs beside the Windows taskbar, or in its place if you switch that on.

![The bar: clock on the left, apps in the middle, status icons on the right](pictures/bar.png)

| Menus | Quick settings |
|---|---|
| ![The bar's menu, open down to the motion setting](pictures/menu.png) | ![Quick settings with volume and brightness](pictures/quick-settings.png) |

![Search, with a settings page as the top hit](pictures/search.png)

- **Nothing to install.** One folder; delete it and it is gone.
- **No network requests, no administrator rights, no packages.** See [what it touches](#what-it-touches).
- **Careful with Windows.** Replacing the taskbar and showing tray icons are off until you switch them on, and Windows takes over again when clearbar ends, even after a crash.

> **Early version.** clearbar has been tested on a single computer with Windows 11 (build 26100). Windows 10, ARM and screens with different scaling are untested.

## Get it

You need Windows 11 and the [.NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0). Then:

```powershell
git clone https://github.com/imsudip45/clearbar.git
cd clearbar
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

- **Start:** double-click `app\clearbar.exe`
- **Quit:** right-click the bar and choose *Quit* (or run `app\clearbar.exe --quit`)
- **Start with Windows:** off unless you switch it on: right-click the bar, *Start with Windows*.
- **Remove:** switch *Start with Windows* off if you use it, quit, then delete the folder.

There is no ready-made download yet, on purpose: Windows warns about programs that are not signed. A version for the Microsoft Store is [being prepared](store/README.md).

## What it does

| | |
|---|---|
| Alt+Space, or the search button | search apps, files, settings and the web, or work out a sum |
| Click the clock | calendar |
| Click the status icons | quick settings, with the mixer and the power menu |
| Click an app | open it, bring it to the front, or minimise it; with several windows, choose one |
| Rest the mouse on an app | live pictures of its windows; click one to open it, or close it there |
| Middle-click an app | open a new window |
| Right-click an app | its windows, pin or unpin, run as admin, show in folder, close |
| Right-click the bar | appearance, taskbar, start with Windows, settings, Task Manager, power, quit |

In search, Enter opens the choice, Ctrl+Enter shows a file in its folder, and Enter on a sum copies the answer.
Wi-Fi, Bluetooth and Night light open the matching Windows settings page.

## Replacing the taskbar

Off unless you switch it on: right-click the bar, *Taskbar*, *Replace taskbar*. The same line switches it off.

- Only the taskbar's window on the main screen is hidden. No Windows setting is changed.
- *Show for 15 s* brings it back for a moment, for anything only the taskbar has.
- While this or *Tray icons* is on, a second, small clearbar process keeps watch and shows the taskbar again when clearbar quits, crashes or stops answering for about 5 seconds.
- If it is ever missing, run `app\clearbar.exe --restore`, or restart Windows.

## Tray icons

Off unless you switch it on: right-click the bar, *Taskbar*, *Tray icons*. The icons of programs in the background then sit beside the status icons; the arrow opens the rest. Clicks, double clicks, middle clicks and right-click menus go to the program. After one click the panel stays a moment, in case a second follows.

![Icons of programs in the background](pictures/tray-icons.png)

- *Choose icons* opens Windows' own list (*Other system tray icons*). What you switch on there shows on the bar, up to six; clearbar only reads that list.
- Programs send their icons to the taskbar's window. While this is on, a hidden window of clearbar stands before it, passes every message on to Windows and then shows the icon. Windows' own tray stays complete.
- Microsoft has not documented these messages, so an update of Windows could break this. Switch it off then; nothing else depends on it.
- If clearbar crashes, Windows carries on at once. If it freezes, programs that change their icon wait until the second process ends clearbar, about 7 seconds. Start clearbar again after that.
- A few programs, such as NVIDIA's and Windows Update, do not send their icon again when asked. clearbar then takes the picture and name that Windows keeps (`HKCU\Control Panel\NotifyIconSettings`, read only) and asks Windows whether the icon is there now. This takes about 3 seconds after switching on. The picture is the one Windows kept, so it may be older than the program's current one.
- When Explorer restarts, clearbar keeps running and takes its place at the edge back within about 4 seconds; with the taskbar replaced, it is hidden again in under a tenth of a second. Programs that do not send their icon again are lost from Windows' own tray then, usually until you sign in again. clearbar keeps them if *Tray icons* was on at that moment.
- Clicks on such an icon reach the program once clearbar has seen it send its icon a single time; that is remembered in `app\tray.json`. Until then a click offers the maker's apps, or Windows Update in Settings.

## Motion

Each panel is drawn once; Windows then moves and fades the finished picture in step with the screen.
*Appearance*, *Motion* sets the speed: Quick, Smooth or Soft. If animations are off in Windows, clearbar shows none.
The first search after a start opens about 0.2 seconds later than the rest, while Windows loads its text input.

Where graphics are weak or missing, or Windows' transparency effects are off, clearbar uses a still glass by itself that needs no graphics card. `app\clearbar.exe --light` forces it.

## What it touches

- It makes no network requests. Searching the web opens your browser, and only when you choose that line.
- It needs no administrator rights. It asks Windows for one shortcut, Alt+Space (or Ctrl+Space, then Ctrl+Shift+Space, if that is taken), and looks at no other key but Escape, while a menu is open. While it runs, Alt+Space no longer opens a window's system menu.
- While it runs it reserves a strip at the bottom of the screen, so maximised windows stop above it. The strip is given back when it quits.
- *Start with Windows* adds one line, `clearbar`, to your own list of start-up programs (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) and takes it out again when switched off.
- Beside the program it keeps `settings.json` (your choices and the last apps opened from search), `pins.json`, `tray.json` (how programs want clicks on their icons), `files.cache` (names and places of the files Windows has indexed, never their contents), and `clearbar.log` if something goes wrong. So don't pass on an `app` folder you have used.
- The glass is a live blur made by Windows. If Windows cannot do it, clearbar blurs the wallpaper instead.

## Not there yet

- It shows on the main screen only.
- Store apps pinned to the Windows taskbar are not copied over. Open one, right-click it on the bar and choose *Pin*.
- No list of notifications. Pop-ups come from Windows as always, also while the taskbar is replaced; they appear just above the bar.

## Privacy

clearbar collects and sends nothing: [PRIVACY.md](PRIVACY.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). What changed is in [CHANGELOG.md](CHANGELOG.md).

## Licence

[MIT](LICENSE). clearbar is not connected to Microsoft. Names and icons of other programs in the pictures belong to their owners.
