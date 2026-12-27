# Contributing

Bug reports and pull requests are welcome.

## Reporting a bug

Please say:

- your version of Windows (press Win+R, run `winver`)
- which of *Replace the Windows taskbar* and *Show tray icons* were on
- what you did, what you expected and what happened
- what `app\clearbar.log` says, if that file exists

Read the log before you post it, as it may name folders on your computer.
**Never post `app\files.list`:** it lists the names and places of your files.

## Changing the code

1. Install [Rust](https://rust-lang.org/tools/install) and the C++ build tools of Visual Studio.
2. Quit clearbar if it runs from this folder (`app\clearbar.exe --quit`), then run `.\build.ps1`. Run `cargo test --release` in the `rust` folder as well.
3. Try your change with *Replace the Windows taskbar* and *Show tray icons* both off and both on.

GitHub checks that the code builds; before a release it also installs and removes the program (`.github/try-setup.ps1`).

A few things to keep:

- No new packages (there are two: Microsoft's `windows`, and `serde_json`), and no network requests beyond the two in [PRIVACY.md](PRIVACY.md).
- Whatever stands in for a part of Windows has a switch, and Windows takes over again when clearbar ends, even after a crash.
- `cargo test --release pictures -- --ignored` draws the panels into the folder `clearbar-pictures` in your temporary folder. Look at them after a change. Those of the README are in its folder `readme`. If something in them has changed, copy them to `pictures`.
- Nothing slow on the thread that draws.
- Short, plain wording in menus.

## Wording

Texts in the app are short, plain and complete: *Show on all displays*, not *Off: only on the main one*. Use the names Windows uses, and no semicolons or dashes between clauses.

## Making a theme

A theme is an entry in [packs/catalogue.json](packs/catalogue.json):

| | |
|---|---|
| `id`, `name`, `about` | small letters and hyphens; the name; a few words |
| `from`, `until` | month and day, for *Seasonal* (may be left out) |
| `light`, `deep`, `ink` | the highlight from light to deep, and the tint of the glass |
| `start` | the shape on the Start button |
| `lights` | colours of a string of lights along the upper edge |
| `fall` | what moves in the glass: `shape`, `colours`, `count` for every 300 points of width, `size` from and to, `seconds` from edge to edge (0: stay and twinkle), `sway`, `rise`, `spin` |

The shapes are in `rust/src/ornament.rs`: dot, ring, paper, heart, petal, leaf, spark, drop, flame, moon, tree, flower, flake. Please name themes after seasons, festivals or moods, not after brands.

## Making a release

1. Raise `version` in `rust/Cargo.toml` and describe the change in `CHANGELOG.md`.
2. Push a tag with that version, such as `v0.7.0`. GitHub builds `clearbar-setup.exe`, tries it and makes a draft.
3. Look at the draft and publish it. Installed copies find it within a day.

## Where things are

[rust/README.md](rust/README.md) lists the files and what each of them does. `src` holds the version before it, written in C#, for comparison only.
