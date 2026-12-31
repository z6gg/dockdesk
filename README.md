<div align="center">

<img src="docs/icon.png" width="112" alt="">

# DockDesk

**A dock for everything on your Windows desktop.**

[![Release](https://img.shields.io/github/v/release/z6gg/dockdesk?style=flat-square&color=c93f8f&label=release)](../../releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/z6gg/dockdesk/build.yml?branch=main&style=flat-square&label=build)](../../actions/workflows/build.yml)
[![Downloads](https://img.shields.io/github/downloads/z6gg/dockdesk/total?style=flat-square&color=7d4fd0)](../../releases)
![Windows 10 and 11](https://img.shields.io/badge/Windows%2010%20%7C%2011-3a3a42?style=flat-square)
[![License](https://img.shields.io/badge/license-GPL%20v3-3a3a42?style=flat-square)](LICENSE)
[![Made with Rust](https://img.shields.io/badge/made%20with-Rust-3a3a42?style=flat-square&logo=rust)](src)

[Download](#download) · [How to use it](#how-to-use-it) · [Updates](#updates) · [Uninstall](#uninstall) · [Changelog](CHANGELOG.md)

<img src="docs/demo.webp" alt="Two glass docks drop onto the desktop. One is moved, resized, searched and shaken until its icons fall, then both change their style">

</div>

DockDesk takes the icons off your desktop and puts them into docks: panels you can drag anywhere, resize, fill with tabs and style the way you like. They stay on the desktop, behind your windows, so they are there when you need them and out of the way when you don't.

Your files stay where they are. Quit DockDesk and your desktop is back as it was.

## Highlights

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/move.webp" alt="A glass dock dragged over the wallpaper, which bends at its edges">
<h3>Real liquid glass</h3>
The wallpaper bends and blurs behind the dock while you drag it, and the light moves along its edges.
</td>
<td width="50%" valign="top">
<img src="docs/size.webp" alt="A dock resized by its corner, its icons flowing into new rows">
<h3>Any size</h3>
Pull a corner and the icons flow into place. It can snap to whole rows and to the edges of the screen.
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/search.webp" alt="Typing two letters leaves only the icons that match">
<h3>Just type</h3>
Point at a dock and type. Enter opens the first match.
</td>
<td valign="top">
<img src="docs/shake.webp" alt="A dock is shaken, its icons fall down and pile up, and a click puts them back">
<h3>Shake it</h3>
Shake a dock hard enough and its icons come loose. A click tidies them up, and a switch turns it off.
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/looks.webp" alt="The style goes from liquid glass to acrylic to solid and back">
<h3>Three styles</h3>
Solid, acrylic or liquid glass, each with its own color, blur and edges. Save the ones you like as profiles.
</td>
<td valign="top">
<img src="docs/settings.webp" alt="The settings, on the page for the appearance">
<h3>Settings that show at once</h3>
Everything changes while you move the slider, and there's a search for the setting you want.
</td>
</tr>
</table>

There is more:

- **Text that fits your wallpaper.** It's dark on a light one and light on a dark one.
- **Several docks**, with tabs, a name and groups of icons inside them.
- **Select several docks** with a rectangle on the desktop and change or remove them together. Ctrl + Alt + Z takes back your last change.
- **Minidock** turns a dock into one small button that opens when you click it: floating, extending from an edge of the screen, or as an island.
- **Desktop Mode** leaves your icons on the desktop and only puts the ones you choose into a dock.
- **A small task manager** that stays on the desktop, or the one from Windows if you prefer it.
- **Six ways to appear** when Windows starts, and the task manager closes the same way.
- **Easy to read** if you want it: less shows through the settings, menus and popups, the task manager, or all of them. Without it they look just like the dock.
- **A shortcut** of your choice for the settings, from anywhere.
- **Light on your PC.** One small program without a browser inside, see [the numbers](#light-on-your-pc).

## Light on your PC

| | |
|---|---|
| **Size** | 1.7 MB, a single file. The setup is 3.1 MB |
| **Processor** | 0% while nothing on it moves. It sleeps until you touch it |
| **Memory** | about 5 MB of its own and 13 MB in all, on a Windows 11 PC with the docks on the desktop |
| **Graphics card** | 0% while nothing on it moves |
| **Internet** | one small look for an update every half an hour, and you can turn that off |

The memory is after some time in the background. Right after the start, or with the settings open, it's more.

## Download

| | |
|---|---|
| **[DockDesk-Setup.exe](../../releases/latest/download/DockDesk-Setup.exe)** | Installs it for you, with a Start menu entry. Recommended |
| **[DockDesk.exe](../../releases/latest/download/DockDesk.exe)** | Portable: one file that runs from any folder |

Neither needs administrator rights. DockDesk is made for Windows 11 and also starts on 64-bit Windows 10 from version 2004.

> [!NOTE]
> Windows may say it doesn't know the app, because it isn't signed. Choose **More info**, then **Run anyway**.

## How to use it

| To | Do this |
|---|---|
| Move a dock | Drag it by an empty spot |
| Resize it | Pull an edge or a corner |
| Open something | Click it. Double click can be set instead |
| Search | Point at the dock and type |
| Make it one small button | Right-click an empty spot and choose **Turn Into Minidock** |
| Rename, add docks and tabs, change the style | Right-click an empty spot |
| Do something with a file | Right-click its icon |
| Move an icon to another dock | Drag it there |
| Add an app, a file or a folder | Drop it on the dock, or right-click an empty spot and choose **Add Items** |
| Open the settings | Click the icon beside the clock, or start DockDesk again |

It starts with Windows by itself. You can turn that off in **Settings > System**.

From a script or a shortcut: `DockDesk.exe --tasks` opens the task manager, `--hide` hides the docks or shows them again, `--replay` plays the start animation and `--quit` quits.

## Updates

DockDesk looks for a newer version every half an hour and tells you when there is one, in the corner of the screen or in the settings if they're open. **Update** gets it from this page, checks that it arrived undamaged and starts the new version. Nothing is installed without asking.

**Settings > About** has a button to look right away, and the switch to turn the daily check off. That check is the only thing DockDesk ever does online, and it sends nothing about you.

## Uninstall

- **Setup:** remove it in Windows under **Settings > Apps**. It asks whether to delete your settings too.
- **Portable:** turn off **Start With Windows**, quit DockDesk and delete the file. Your settings are in `%APPDATA%\DockDesk`.

Either way, your icons go back to the desktop first.

## Build it yourself

With [Rust](https://rustup.rs) and the Visual Studio C++ build tools:

```
cargo build --release
```

The setup is made with [Inno Setup](https://jrsoftware.org/isinfo.php) from `installer.iss`. [GitHub Actions](.github/workflows/build.yml) builds every version on this page, and [films](.github/film) the clips above.

<details>
<summary>Where things are in the code</summary>

- `gfx.rs`, `glass.hlsl`: Direct3D 11 and Direct2D, one swapchain for each window, the glass shader, text
- `dock.rs`: the dock. Its window covers the whole desktop and a region leaves only the dock for the mouse, so moving and resizing never moves a window
- `desk.rs`: Explorer's icons, the wallpaper, what the shell does
- `fall.rs`: the physics of loose icons
- `update.rs`, `news.rs`: updates and the popup about them
- `out.rs`: how the task manager leaves
- `win.rs`, `settings.rs`, `tasks.rs`, `menu.rs`, `pick.rs`, `ui.rs`: everything else you see

</details>

## Something is wrong

[Open an issue](../../issues) and add `log.txt` from `%APPDATA%\DockDesk` if there is one.

## License

[GPL v3](LICENSE). You can use, change and share it, as long as your version stays open under the same license.
