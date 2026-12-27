# Privacy

clearbar collects nothing about you. It has no accounts, no ads and no statistics.

It connects to the internet for two things only, both at GitHub, where clearbar is published:

- once a day, to see whether there is a new version (not in the version from the Microsoft Store, which the Store updates);
- when you open the Themes page, to see whether there are new ones.

Nothing about you or your computer is sent along. As with any page, GitHub sees your internet address; [GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement) applies.

What it keeps, it keeps on your computer only:

| File | What is in it |
|---|---|
| `settings.json` | your choices, and the last apps opened from search or Start |
| `pins.json` | the apps you pinned |
| `files.list` | names and places of the files Windows has indexed, for a fast search; never their contents |
| `tray.json` | how programs want clicks on their tray icons |
| `packs.json` | themes that are newer than your version of clearbar |
| `clearbar.log` | errors, only if there were any |

They are in the `app` folder; for the installed version in `%LOCALAPPDATA%\clearbar`, where the removal deletes them if you ask for it; or, for the version from the Microsoft Store, in the app's private folder, which Windows removes when you uninstall it.

These are shown and not kept: your notifications, recent files, where the icons on your desktop lie, the colour of a title bar beside its buttons (with window buttons on), networks and devices, and the programs that are running. When you click a notification, clearbar reads where it leads from the list that Windows keeps on your computer, for this one notification only, and hands it to its app. A Wi-Fi password goes straight to Windows. For the Win key clearbar watches whether that key was pressed alone; which other keys you press is neither looked at nor kept.

Searching the web opens your own browser with what you typed, only when you choose that line. From there on, the privacy policies of your browser and search engine apply.

Questions: [open an issue](https://github.com/imsudip45/clearbar/issues).
