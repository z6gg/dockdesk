<div align="center">

<img src="docs/icon.png" width="96" alt="">

# DockDesk

**Movable, resizable docks for the icons on your Windows desktop.**

[![Release](https://img.shields.io/github/v/release/z6gg/dockdesk?style=flat-square&color=c93f8f&label=release)](../../releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/z6gg/dockdesk/build.yml?branch=main&style=flat-square&label=build)](../../actions/workflows/build.yml)
[![Downloads](https://img.shields.io/github/downloads/z6gg/dockdesk/total?style=flat-square&color=7d4fd0)](../../releases)
[![License](https://img.shields.io/badge/license-GPL%20v3-3a3a42?style=flat-square)](LICENSE)

<img src="docs/demo.webp" alt="Two glass docks drop onto the desktop. One is moved, resized, searched and shaken until its icons fall, then both change their style">

</div>

DockDesk collects your desktop icons in docks: panels that sit on the desktop, behind your windows. You can move and resize them, split them into tabs and groups, search them by typing, or shrink one to a small button. Your files are never moved, and when you quit, every icon goes back to where it was.

## Install

Windows 11, or 64-bit Windows 10 version 2004 and later. No administrator rights needed.

| Download | |
|---|---|
| **[DockDesk-Setup.exe](../../releases/latest/download/DockDesk-Setup.exe)** | Installer with a Start menu entry. Recommended |
| **[DockDesk.exe](../../releases/latest/download/DockDesk.exe)** | Portable, a single file |

Start it, and your icons move into the first dock. Right-click an empty spot on the dock for everything else.

> [!NOTE]
> DockDesk isn't code-signed, so SmartScreen may warn about it. Choose **More info**, then **Run anyway**.

## Features

<table>
<tr>
<td width="50%" valign="top"><img src="docs/move.webp" alt="A glass dock dragged over the wallpaper, which bends at its edges"><br><b>Solid, acrylic or liquid glass.</b> The glass bends the wallpaper behind it, and its light changes with the dock's position.</td>
<td width="50%" valign="top"><img src="docs/size.webp" alt="A dock resized by its corner, its icons flowing into new rows"><br><b>Any size.</b> Pull an edge or a corner. Docks can snap to whole rows, to the screen's edges or to a grid.</td>
</tr>
<tr>
<td valign="top"><img src="docs/search.webp" alt="Typing two letters leaves only the icons that match"><br><b>Search by typing.</b> Point at a dock and type. Enter opens the first match.</td>
<td valign="top"><img src="docs/looks.webp" alt="The style goes from liquid glass to acrylic to solid and back"><br><b>Your own look.</b> Color, blur, corners and outline for each style, saved as profiles.</td>
</tr>
</table>

- **Minidocks.** A dock can be one small button that opens on a click or on hover: floating, attached to a screen edge, or as an island.
- **Tabs and groups.** Drop an icon on another one to make a group.
- **Select several icons** and move, open or delete them together. The same goes for whole docks.
- **Desktop Mode.** Icons stay on the desktop, and only the ones you choose go into docks.
- **Undo.** Ctrl + Alt + Z takes back the last change to your docks.
- **Task manager.** A small one that sits on the desktop. You can use the one from Windows instead.

## Usage

| To | Do this |
|---|---|
| Move a dock | Drag it by an empty spot |
| Move an icon | Drag it within the dock, to another dock or, in Desktop Mode, to the desktop |
| Select icons | Ctrl + click them, or hold Ctrl and drag a rectangle. Escape ends it |
| Select docks | Drag a rectangle on the empty desktop |
| Add an app, file or folder | Drop it on the dock, or right-click an empty spot and choose **Add Items** |
| Make it a small button | Right-click an empty spot and choose **Minidock** |
| Line docks up | Right-click an empty spot and turn on **Snap To Grid** |
| Open the settings | Click the icon beside the clock, or start DockDesk again |

DockDesk starts with Windows. **Settings > System** has the switch.

<details>
<summary>Command line</summary>

| | |
|---|---|
| `DockDesk.exe --tasks` | Opens the task manager |
| `DockDesk.exe --hide` | Hides the docks, or shows them again |
| `DockDesk.exe --replay` | Plays the start animation |
| `DockDesk.exe --quit` | Quits |

</details>

## Good to know

- **Updates.** It asks GitHub for a new version every half an hour and never installs one without asking. This is its only connection, it sends nothing about you, and **Settings > About** turns it off.
- **Resources.** A single 2 MB program that uses no processor time while nothing on it moves.
- **Icon positions.** With Explorer's **Auto arrange icons** on, Windows decides where icons go and DockDesk can't put them back in their old places.
- **Uninstall.** Remove it under **Settings > Apps** in Windows. For the portable version, turn off **Start With Windows**, quit, and delete the file. Settings are in `%APPDATA%\DockDesk`.

## Build

You need Windows, [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cargo build --release
```

The program ends up in `target\release`. The installer is made from `installer.iss` with [Inno Setup](https://jrsoftware.org/isinfo.php), and [GitHub Actions](.github/workflows/build.yml) builds every release.

## Help and contributing

Found a bug or missing something? [Open an issue](../../issues), and attach `%APPDATA%\DockDesk\log.txt` if the file exists. Pull requests are welcome. For anything bigger, open an issue first.

Changes in each version are in the [changelog](CHANGELOG.md).

## License

[GPL v3](LICENSE)
