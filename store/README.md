# The Microsoft Store version

The Store signs the package, so people get clearbar without a warning from Windows.

## Try it here

`.\store.ps1 -Test` registers the package on your own computer. It needs *Developer Mode* and the Windows SDK. Quit the ordinary clearbar first, then start this one from the Start menu; right-click it there to uninstall it.

## Publish it

1. Register at [storedeveloper.microsoft.com](https://storedeveloper.microsoft.com) as an individual developer. It is free and asks for an ID and a selfie.
2. In Partner Center, make a new app and reserve a name.
3. Open *Product identity* there. It shows the three values for this command:

   ```powershell
   .\store.ps1 -Name "<Package/Identity/Name>" -Publisher "<Package/Identity/Publisher>" -PublisherName "<Package/Properties/PublisherDisplayName>" -Version 1.0.0.0
   ```

   Without installing anything, GitHub can do the same: *Actions*, *store package*, *Run workflow*. The package is then at the bottom of that run's page, for 7 days.

4. Upload the `.msix`. Raise the version for every upload; the Store wants the last number to be 0 and the first not to be 0.
5. For the privacy policy, give the address of [PRIVACY.md](../PRIVACY.md).
6. Partner Center asks why the app needs `runFullTrust`. For example: *clearbar is a desktop program. It can reserve space at the edge of the screen, lists and switches between open windows, reads the volume and battery state, and switches Wi-Fi and sound devices, which needs full trust.* It also asks about `userNotificationListener`: *clearbar shows the notifications of Windows in its own panel. They are not stored or sent.*
7. Say openly in the notes for the testers that clearbar hides the Windows taskbar while it runs and offers to bring it back on its first start, that *Show tray icons* relays the messages of tray icons, that a keyboard hook is used for the Win key alone, and that Windows takes over again when clearbar ends.

## What differs from the ordinary version

- Settings are in the app's private folder instead of beside the program.
- Updates come from the Store.
- *Start with Windows* uses the Store's own switch, also found in Settings, *Apps*, *Startup*.
- Programs are started by Explorer, so that they do not count as a part of clearbar.

`logo.ps1` draws the logo.
