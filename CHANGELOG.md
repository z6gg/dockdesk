# Changelog

## 1.9.0

### New
- **Space around a dock's name.** Name Gap To Icons and Name Gap To Edge, in Settings > Dock > Name. They work with every name background, beside the tabs and below the icons.

## 1.8.0

### New
- **Accent Color From.** Wallpaper, Windows or Custom, in Settings > Appearance > Colors, and for the context menu too.

### Better
- **Colors from your wallpaper.** The accent is now picked with Material You, as matugen and Android do it. It's lighter on a dark wallpaper and darker on a light one, stays white or black on one without colors, and fades over with a new wallpaper. This is the default, Windows' own accent is still there to choose.
- **Selection and drop marks use it too.** They always had Windows' accent before.

## 1.7.0

### New
- **Small task manager.** It can float or be an island at the screen's edge. It still shows what's in use and which apps need the most, in any size you pull it to, and opens into the whole window. Choose it in Settings > System, or in its right-click menu.
- **Your own context menus.** Settings > Context Menu sets what a right-click shows on a dock, an icon and a tab, and adds other settings to the menu of a dock.
- **Name Beside Tabs.** The name of a dock sits at the right of its tabs, while there's room for both in one row.
- **Name Below Icons.** For extensions and islands at the top edge of the screen.
- **Tab Size.** In Settings > Dock > Tabs.

### Better
- **Softer light on windows.** It comes from a corner and fades along the edges, instead of two white lines at the top and the bottom.

### Fixed
- **The update popup glides back smoothly** when the settings close. It jumped and left a second copy behind.

## 1.6.0

### New
- **Select icons.** Ctrl + click icons, or hold Ctrl and drag a rectangle, and drag them together to any dock. Right-click one for a menu that goes for all of them. Each icon has a circle to tick meanwhile, and Escape ends it.
- **Your desktop stays as it was.** Starting and quitting DockDesk no longer moves the icons on the desktop. Reset Desktop Mode, in Settings > Dock, takes every icon out of the docks and puts it back where it was.
- **Snap To Grid.** Lines show up while you move a dock, and it lines up with them and with the middle of the screen. It's off until you turn it on, in a dock's menu or in Settings > Size And Place, where you also set the number of blocks.
- **Extensions that stay attached.** An opened extension hangs from the edge of the screen too, with bigger curves. Extend When Open turns it off.
- **Match Dock Length.** A closed extension or island can be as long as the opened dock. It's off by default.
- **Launch From Preview.** The small icons on a closed minidock can open their apps directly. It's off by default.

### Better
- **The light on the edges moves more** as you move a dock. Light Movement, in Settings > Appearance > Glass, sets how much.
- **Shorter names** in the menus and the settings. In the task manager, End Task Tree ends an app with everything it started.
- **Shift adds docks to a selection** on the desktop now, since Ctrl is for icons.

### Fixed
- **Selected minidocks show it.** The rectangle did select them, but the outline around them was missing.

## 1.5.1

### Fixed
- **Updates show up by themselves.** DockDesk looked for a new version once a day, so the popup could come a day late unless you checked in the settings. It looks every half an hour now.

## 1.5.0

### New
- **Select docks on the desktop.** Drag a rectangle over the empty desktop to select every dock it touches. In Desktop Mode it's Windows' own rectangle that does it.
- **Change several at once.** Right-click a selected dock, and lock, minidock, name, tabs, outline and the rest go for all of them. Remove or the Delete key takes them away, and their icons go to a dock that's left.
- **Undo and redo.** Ctrl + Alt + Z takes back the last change to your docks or their look, also a removed dock, and Ctrl + Alt + Shift + Z brings it back. Both are in the settings and the menus too.

### Better
- **Fewer, bigger icons on a minidock.** Its button shows 2 x 2 icons, and 3 x 3 once it's big enough. Settings > Dock has a choice for it.

## 1.4.0

### New
- **Put the name anywhere.** Settings > Dock > Name has a slider for its position now, and the name and its background follow it live. All the way at a side, its background and the dock share one straight edge.
- **Islands of any size.** An island has a width and a height of its own, as sliders or by pulling its sides.
- **Extensions like a drop of water.** An extension runs into the edge of the screen in one smooth curve, and flows into the dock as that opens. Its size, corners and curves have sliders in Settings > Dock.
- **Minidocks at your speed.** Opening and closing have a speed each, and when they open by pointing at them, a waiting time each. It's in Settings > Dock.

### Better
- **Windows look like the dock.** The settings, the task manager, menus and popups have the dock's own glass and corners now. Easy To Read brings back the old look, where less shows through.
- **One color for all text.** It's black or white for the wallpaper as a whole, and stays the same wherever you move a dock.
- **Each dock has its own menu.** Name, tabs, icon names, outline and lock in a dock's right-click menu only change that dock. In the settings they change all of them.
- **Screen Edges Only remembers.** Turn it off within half an hour and everything you didn't move meanwhile goes back to where it was.

### Fixed
- **Even edges on windows.** The line around the settings and the task manager was too bright in two corners and gone in the other two.
- **The name leaves smoothly.** Hiding it left a small bump on the dock for a moment, which then vanished at once.

## 1.3.1

### Better
- **Text you can read on any wallpaper.** Every name, tab and title in a dock turns dark or light for what's right behind it, and glides from one to the other. Before, the whole dock had one color.
- **The task manager moves like a dock.** Drag it by any empty spot. It glides back when it's partly off the screen, and Screen Edges Only and Lock In Place work for it too.
- **Easy to read, one by one.** The settings and the task manager have a switch each, in Settings > Appearance > Colors.

## 1.3.0

### New
- **Windows that are easy to read.** Settings > Appearance > Colors gives the settings, the task manager, menus and popups plain dark or light colors instead of the dock's.
- **Popups move into the settings.** An update or the list of what's new waits in the corner, glides into the settings when you open them, and back out when you close them.
- **The task manager closes with an animation.** It's the start animation you picked, backwards.

### Better
- **Quicker typing.** The caret blinks a bit faster, and letters appear and go almost at once.

### Fixed
- **No more CPU use in the background.** A message from Windows or another program could keep one processor core busy until you touched DockDesk again.

## 1.2.0

### New
- **Minidock.** Right-click a dock and turn it into one small button with its icons in it. A click opens the dock, a click anywhere else closes it again.
- **Three minidock styles.** Floating anywhere, extending from a strip at any edge of the screen, or as an island along one. Drag it to another edge, or pull its side to change its size.
- **Open minidocks by pointing at them.** A switch in Settings > Dock, off until you want it. They close again when the mouse leaves.

## 1.1.0

### New
- **Add anything on your PC.** Add Items now has your apps, and files and folders from anywhere. They stay where they are and get a shortcut in the dock.
- **A list of what's new** after every update. It's also under Settings > About.
- **A switch for shaking.** Settings > Dock > Icons turns off that a shaken dock drops its icons.

### Better
- **Add Items looks like the settings.** It has pages on the left and a search through everything at once.
- **What you drop on a dock always lands in that dock.** Wherever it comes from: links and apps too, files dropped on another icon, and icons that are in another dock already.

## 1.0.0

The first public version.

### New
- **Docks for everything on the desktop.** Several of them, each with tabs, groups and a size and place of its own.
- **Three backgrounds.** Solid, acrylic and liquid glass that bends the wallpaper behind it.
- **Search by typing.** Point at a dock and type.
- **A small task manager** that stays on the desktop.
- **Updates from inside the app.** It says when there's a newer version and installs it with one click.
- **A setup and a portable version.** Neither needs administrator rights.
