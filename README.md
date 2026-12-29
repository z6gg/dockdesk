# DockDesk

A dock for everything on the Windows desktop: icons in a grid that can be moved and resized, with tabs, three background styles
(solid, acrylic, liquid glass), its own menus, settings and a small task manager. Rust, Direct3D 11 and Direct2D, no UI framework.

- `gfx.rs`, `glass.hlsl`: device, one swapchain per window, the glass shader, text
- `dock.rs`: the dock. Its window covers the whole desktop and a window region leaves only the dock for the mouse, so moving and resizing never moves a window
- `desk.rs`: Explorer's icons, wallpaper, shell actions
- `win.rs`, `settings.rs`, `tasks.rs`, `menu.rs`, `ui.rs`: everything else you see
- Settings are in `%APPDATA%/DockDesk/config.json`, problems in `log.txt` beside it
- `dockdesk.exe --tasks | --replay | --hide | --quit` talks to the one that's running

Built by GitHub Actions on every push.
