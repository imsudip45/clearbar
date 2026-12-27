# clearbar

A menu bar and a dock in glass for Windows 11, in place of the taskbar.

![A desktop with clearbar. The menu bar runs along the top, the dock stands at the bottom, and the icon under the pointer has grown and shows its name.](pictures/bar.png)

- **Everything in one place.** Start, search, quick settings, notifications, calendar and a system monitor, all in the same look.
- **Light.** One program file of about 2 MB that uses about 30 MB of memory. It needs no graphics card, and it draws only while something changes.
- **On every screen.** Each screen has its own menu bar and dock, at its own scale.
- **Private.** No account, no advertising, no statistics. See [what it touches](#what-it-touches).
- **Easy to undo.** No administrator rights are needed. The Windows taskbar comes back when clearbar ends, even after a crash.

> **Early version.** clearbar has been tested on one computer with Windows 11 (build 26100) and two screens. Windows 10 and ARM have not been tested.

All pictures on this page are drawn by clearbar itself, with made-up contents.

**On this page:** [Install](#install) · [First steps](#first-steps) · [Tour](#tour) · [Settings](#settings) · [Replacing the taskbar](#replacing-the-taskbar) · [What it touches](#what-it-touches) · [Known limits](#known-limits) · [If something goes wrong](#if-something-goes-wrong)

## Install

**There is no download yet.** The first release will appear as `clearbar-setup.exe` under [Releases](https://github.com/imsudip45/clearbar/releases). It will not be signed, so Windows will show a warning before it runs. A version for the Microsoft Store, without that warning, is [being prepared](store/README.md).

**Until then, build it yourself.** You need Windows 11, [Rust](https://rust-lang.org/tools/install) and the C++ build tools of Visual Studio, which the Rust installer offers to add.

```powershell
git clone https://github.com/imsudip45/clearbar.git
cd clearbar
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

Then start `app\clearbar.exe`. The first build also downloads the libraries clearbar uses from crates.io.

| | Built yourself | Installed with setup or from the Store |
|---|---|---|
| Replaces the taskbar | When you turn it on | From the start |
| Starts with Windows | When you turn it on | From the start |
| Updates | Tells you about a new version | Installs it, or the Store does |
| Your settings | In the `app` folder | In your user profile |
| To remove it | Quit, then delete the folder | Windows Settings, *Apps*, *Installed apps* |

## First steps

1. Open the **clearbar menu** at the left end of the menu bar.
2. Choose **Replace Windows taskbar** if the taskbar is still there.
3. Choose **Settings** to change the look, the clock, the dock and more.

To stop clearbar, choose **Quit** in the same menu.

| To do this | Do that |
|---|---|
| Open Start | Click the Start button in the dock, or press the Windows key |
| Search | Press Alt+Space, or click the magnifier in the menu bar |
| Open quick settings | Click the battery, Wi-Fi and volume icons |
| Change the volume | Turn the mouse wheel over those icons |
| See notifications | Click the bell |
| See the calendar | Click the clock |
| See the windows of an app | Rest the pointer on its icon in the dock |
| Open another window of an app | Middle-click its icon |
| Move a pinned app | Drag its icon |
| Pin an app, or close all its windows | Right-click its icon |
| Open Terminal, Device Manager and other tools | Right-click the Start button |

The Windows key opens clearbar's Start only while clearbar replaces the taskbar. If another program already uses Alt+Space, clearbar takes Ctrl+Space, or else Ctrl+Shift+Space.

## Tour

### Menu bar

One line at the top of every screen. Windows end below it, so it never covers a title bar or a close button.

The left end has the clearbar menu and the name of the app in front on that screen. The right end has the tray icons, components, battery, Wi-Fi, volume, search, notifications and the clock. The menu bar steps aside while a program fills the screen.

<img src="pictures/menu.png" alt="The clearbar menu: Search, Themes, Settings, Automatically hide the dock, Show Windows taskbar, About this PC, Show desktop, System monitor, Windows settings, Power and Quit" width="280">

### Dock

Your apps, between the Start button on one side and downloads and the recycle bin on the other. A dot marks an open app. If there are many apps, the whole dock gets smaller so that all of them fit.

Rest the pointer on an app to see live pictures of its windows. Click one to open it, or close it right there.

![Live pictures of three open windows, one of them under the pointer](pictures/previews.png)

### Start and search

| Start | Search |
|---|---|
| ![Start with pinned apps, recent files, and buttons for documents, downloads, settings and power](pictures/start.png) | ![Search for the word note, with an app, two files and a web search as results](pictures/search.png) |
| Pinned apps, all apps and recent files. Just type to search. | Finds apps, files and settings, searches the web, and works out sums. |

In search, Enter opens the chosen result and Ctrl+Enter shows a file in its folder. Enter on a sum copies the answer.

### Quick settings

| Quick settings | Arrange them | Wi-Fi |
|---|---|---|
| ![Tiles for Wi-Fi, Bluetooth, sound and night light, with volume and brightness below](pictures/quick-settings.png) | ![The same tiles with handles to resize and remove them, and more tiles to add](pictures/arrange.png) | ![A list of wireless networks, one of them connected](pictures/wifi.png) |

Click the round icon of Wi-Fi or Bluetooth to switch it on or off. Click the rest of the tile to see networks or devices.

Select the pencil to add, move, resize or remove tiles. There are twenty kinds, among them dark mode, night light, flight mode, keeping the computer awake, screenshots and the clipboard. Any app can have a tile too.

### Notifications and calendar

| Notifications | Calendar |
|---|---|
| ![Notifications sorted by app](pictures/notifications.png) | ![The time, and the days of a month](pictures/calendar.png) |

New notifications appear at the upper right, below the menu bar. The volume and brightness keys show their level above the dock. If you prefer those of Windows, turn off *Use clearbar notifications* under *Settings*, *Dock*.

![A new notification](pictures/toast.png)
![The volume level](pictures/level.png)

Click a notification to go to what it is about, such as the message or the page. Some apps offer no way to do that later from the list behind the bell. Then the app itself opens.

*Do not disturb* and the notification settings of each app still count. Buttons such as *Reply* exist only in the Windows version of a notification. Select ⋯ to bring that version up.

### Themes

![The desktop with the Christmas theme: fairy lights and snow in the menu bar and the dock, and a tree as the Start button](pictures/christmas.png)

Twelve themes change the colours, the Start button and what moves in the glass: Christmas, New Year, Winter, Valentine, Festival of colours, Blossom, Ocean, Autumn, Halloween, Festival of lights, Midnight and Aurora. *Seasonal* follows the calendar.

Themes stand still while a program fills the screen, while Windows saves battery, and after a few minutes without input. A theme is only data and never a program. You can [make your own](CONTRIBUTING.md#making-a-theme).

### Components

Two small extras for the menu bar, off until you turn them on:

- **System monitor** shows processor and memory usage. Click the numbers for a small summary, and *Open system monitor* there for graphs and the busiest programs.
- **Focus timer** counts down and tells you when the time is over. Right-click it to set the duration.

<img src="pictures/usage.png" alt="Processor and memory usage with a small bar for each, and a line that opens the system monitor" width="290"> <img src="pictures/monitor.png" alt="Graphs for processor, memory, disk, network and graphics, with the busiest programs below" width="420">

### Window buttons

clearbar can also replace the minimise, maximise and close buttons of other apps. This is off until you turn it on under *Settings*, *Window buttons*. Each app has its own switch there.

![A light and a dark window, each with glass buttons that hang from its upper edge](pictures/window-buttons.png)

The buttons lie above the window and nothing inside the app is changed. Right-click maximise for the snap layouts of Windows. See [known limits](#known-limits) for the apps that keep their own buttons.

## Settings

Open them from the clearbar menu, or with the gear in quick settings.

| Page | What you can change |
|---|---|
| Appearance | Transparency, accent colour, size, animation speed |
| Dock | Replacing the taskbar, hiding the dock, magnification, screens, starting with Windows, the Windows key, notifications |
| Window buttons | Glass buttons for each app |
| Clock | 12 or 24 hours, seconds, day, date, order, font, weight, size, colour |
| Themes | The twelve themes, *Seasonal*, or none |
| Components | Quick settings, system monitor, focus timer |
| System tray | Which icons are always shown |
| About | Version, updates, privacy policy, reporting a problem |

| Dock | Clock | Themes |
|---|---|---|
| ![The settings page for the dock](pictures/settings.png) | ![The settings page for the clock, with a preview](pictures/clock.png) | ![The settings page for themes, each with a preview](pictures/packs.png) |

If animations are turned off in Windows, clearbar shows none.

## Replacing the taskbar

Choose *Replace Windows taskbar* in the clearbar menu, or turn it on under *Settings*, *Dock*. clearbar hides the taskbar and changes no Windows setting to do so.

- **To see the taskbar for a moment**, choose *Show Windows taskbar* in the clearbar menu. It stays for 15 seconds.
- **To give windows more room**, turn on *Automatically hide the dock*. Move the pointer to the bottom edge to bring the dock back.
- **To let maximised windows reach behind the dock**, turn on *Show over maximised windows*.

While the taskbar is replaced, a second, very small clearbar process keeps watch. If clearbar crashes or stops answering, it shows the taskbar again and restarts clearbar.

### Tray icons

![Tray icons in the menu bar, to the left of the battery](pictures/tray-icons.png)

The icons of programs in the background sit beside the battery. The arrow shows the rest. Under *Settings*, *System tray* you choose up to six that are always shown.

Programs send these icons to the taskbar, and Microsoft has not documented how. clearbar receives them first, passes every one on to Windows, and then shows it. A Windows update could break this. If that happens, turn off *Show tray icons*. Nothing else depends on it. [How it works in detail](rust/README.md).

## What it touches

**The internet.** Once a day clearbar asks GitHub whether there is a new version. It asks for new themes when you open the Themes page. GitHub sees your internet address, as with any website, and nothing else. An update is used only if it is exactly the file that was published. You can turn off *Automatic updates* under *Settings*, *About*. The version from the Store is updated by the Store.

**The keyboard.** clearbar registers its search shortcut and, while *Use clearbar notifications* is on, the volume keys. To notice the Windows key it uses a keyboard hook, which checks only whether that key was pressed alone. Other keys are not recorded. *Open Start with the Windows key* turns this off.

**The screen.** clearbar reserves a strip for the menu bar and one for the dock, and gives both back when it quits. The glass is a blurred copy of your wallpaper.

**Windows settings.** *Start with Windows* adds one entry named `clearbar` to your own startup list, and removes it when you turn it off.

**Your files.** clearbar keeps these files on your computer only:

| File | Contents |
|---|---|
| `settings.json` | Your choices, and the apps you opened last |
| `pins.json` | The apps in your dock |
| `files.list` | Names and places of files for the search, never their contents |
| `tray.json` | How programs expect clicks on their tray icons |
| `packs.json` | New themes |
| `clearbar.log` | Errors, if there were any |

Notifications are shown and never stored. When you click one, clearbar looks up where it leads in the list that Windows keeps, and passes that on to the app. Wi-Fi passwords go straight to Windows. If you built clearbar yourself, these files are in the `app` folder, so do not pass on a folder you have used.

More in the [privacy policy](PRIVACY.md).

## Known limits

- **Menus** cannot be used with the arrow keys yet. Panels can.
- ***Do not disturb*** has no switch in clearbar yet. Use the one in Windows.
- **Store apps** pinned to the taskbar are not copied to the dock. Open the app, right-click its icon and choose *Pin*.
- **Window buttons** stay as they are in apps that run as administrator, in full-screen programs, in apps that do not tell where their buttons are, and in older programs that Windows enlarges.
- **Wi-Fi** needs Windows Settings in two cases: for networks that ask for a user name or a certificate, and to give the location permission that Windows requires for the list of networks.
- **A few tray icons**, such as those of NVIDIA and Windows Update, appear about 3 seconds after the others and may show an older picture.
- **Alt+Space** no longer opens the system menu of a window while clearbar uses it.

## If something goes wrong

| Problem | What to do |
|---|---|
| The taskbar is missing after clearbar has ended | Run `clearbar.exe --restore`, or restart Windows |
| clearbar cannot be reached with the mouse | Run `clearbar.exe --quit` |
| An app shows two sets of window buttons | Turn that app off under *Settings*, *Window buttons*, and report it |
| Something else | [Open an issue](https://github.com/imsudip45/clearbar/issues) and add `clearbar.log` if there is one |

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to report a bug, change the code and make a theme. [rust/README.md](rust/README.md) describes how clearbar is made. [CHANGELOG.md](CHANGELOG.md) lists what changed.

## Licence

[MIT](LICENSE). clearbar is not connected to Microsoft. Names and icons of other programs in the pictures belong to their owners.
