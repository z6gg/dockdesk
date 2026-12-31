# a test: selecting icons, clickable previews, the grid
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class K { [DllImport("user32")] static extern void keybd_event(byte v, byte s, uint f, IntPtr e); public static void ctrl(bool on) { keybd_event(0x11, 0, on ? 0u : 2u, IntPtr.Zero); } }
'@
function fresh($f) {
    Start-Process app/DockDesk.exe -ArgumentList '--quit'; [U]::rest(5)
    & $f
    $conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
    Start-Process app/DockDesk.exe; [U]::rest(6)
}
$x = 0..5 | ForEach-Object { 756 + 82 * $_ }
[U]::to(1500, 860, 0.1)
fresh { }
shot start
[K]::ctrl($true)
[U]::to($x[0], 385, 0.3); [U]::click(); [U]::to($x[2], 385, 0.3); [U]::click(); [U]::rest(0.5); [K]::ctrl($false); [U]::rest(0.3); shot two
# without the key now
[U]::to($x[4], 480, 0.3); [U]::click(); [U]::rest(0.5); shot three
[U]::right(); [U]::rest(0.8); shot menu; [U]::key(0x1b); [U]::rest(0.5); shot menu-esc
[U]::to($x[2], 385, 0.3); [U]::down(); [U]::to(960, 560, 0.4); [U]::to(1040, 776, 0.6); [U]::rest(0.6); shot carry; [U]::up(); [U]::rest(1.5); shot landed
# a rectangle that starts in a dock, and one from the desktop with the key
[K]::ctrl($true); [U]::to(712, 520, 0.3); [U]::down(); [U]::to(960, 400, 0.6); [U]::rest(0.3); shot band; [U]::up(); [U]::rest(0.4); shot banded
[U]::to(660, 660, 0.3); [U]::down(); [U]::to(900, 830, 0.6); [U]::rest(0.3); shot band2; [U]::up(); [K]::ctrl($false); [U]::rest(0.4); shot both
[U]::key(0x1b); [U]::rest(0.5); shot esc
# within the dock, two at once
[K]::ctrl($true); [U]::to($x[0], 385, 0.3); [U]::click(); [U]::to($x[1], 385, 0.3); [U]::click(); [K]::ctrl($false)
[U]::down(); [U]::to($x[3] + 30, 385, 0.6); [U]::rest(0.2); shot inside; [U]::up(); [U]::rest(1); shot inside2
[U]::to(300, 900, 0.3); [U]::click(); [U]::rest(0.5); shot none
# without a name on a background, few icons: the text in the corner
fresh { $conf.docks[0].tabs_on = $false; $conf.docks[0].rows = 3; $conf.docks[0].cols = 7; $conf.labels = $false; $conf.grid_on = $true; $conf.docks[1].mini = $true; $conf.docks[1].mini_mode = 2; $conf.docks[1].mini_at = @(960, 1000) }
[K]::ctrl($true); [U]::to(750, 336, 0.3); [U]::click(); [K]::ctrl($false); [U]::rest(0.6); shot corner; [U]::key(0x1b)
[U]::to(960, 306, 0.3); [U]::down(); [U]::to(500, 200, 0.6); [U]::rest(0.6); shot grid; [U]::to(962, 420, 0.7); [U]::rest(0.6); shot grid-mid; [U]::up(); [U]::rest(1.2); shot grid-off
# docks with the rectangle, a closed minidock too
[U]::to(500, 700, 0.3); [U]::down(); [U]::to(1200, 1070, 0.7); [U]::rest(0.3); shot minis; [U]::up(); [U]::rest(0.5); shot minis2; [U]::key(0x1b)
# picking in an open minidock keeps it open
[U]::to(960, 1000, 0.3); [U]::click(); [U]::rest(1.2); shot mini-open
$m = (Get-Content "$env:APPDATA\DockDesk\log.txt" -ErrorAction Ignore)
[K]::ctrl($true); [U]::to(922, 970, 0.2); [U]::down(); [U]::up(); [K]::ctrl($false); [U]::rest(0.5); [U]::to(300, 300, 0.3); [U]::rest(1); shot mini-kept; [U]::windows() | Set-Content film/w.txt
[U]::click(); [U]::rest(1); shot mini-none; [U]::click(); [U]::rest(1); shot mini-shut
fresh { $conf.mini_click = $true }
[U]::to(935, 1010, 0.3); [U]::rest(0.6); shot small; [U]::click(); [U]::rest(3); shot launched
Get-Process notepad -ErrorAction Ignore | Stop-Process
