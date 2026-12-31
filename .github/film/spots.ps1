# a test: icons are where they were on the desktop after a start, a stop and a reset
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
function save { $conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) } }
function quit { Start-Process app/DockDesk.exe -ArgumentList '--quit'; [U]::rest(8) }
function state($n) { $c = Get-Content "$env:APPDATA\DockDesk\config.json" -Raw | ConvertFrom-Json; "$n tucked $($c.tucked.Count) spots $(($c.spots | ConvertTo-Json -Compress))" | Add-Content film/state.txt }
# some of them by hand
foreach ($m in @(@(38, 40, 500, 940), @(38, 140, 1700, 140), @(38, 240, 1700, 900), @(112, 40, 400, 200))) { [U]::to($m[0], $m[1], 0.2); [U]::down(); [U]::to($m[0] + 30, $m[1] + 20, 0.2); [U]::to($m[2], $m[3], 0.5); [U]::rest(0.2); [U]::up(); [U]::rest(0.6) }
[U]::to(1300, 900, 0.1); [U]::click(); [U]::rest(1); shot a0
# all icons in docks
save; Start-Process app/DockDesk.exe; [U]::rest(7); shot a1; quit; shot a2
# desktop mode
$conf.desk = $true; $conf.docks[0].tabs[1].items = @(); $conf.docks[1].tabs[0].items = @()
save; Start-Process app/DockDesk.exe; [U]::rest(7); shot b1; state on; quit; shot b2; state off
Start-Process app/DockDesk.exe; [U]::rest(7)
# out of its settings
Start-Process app/DockDesk.exe; [U]::rest(2); [U]::place('DockDesk', 570, 216, 780, 700); [U]::rest(1); shot settings
$w = [U]::windows(); $w | Set-Content film/windows.txt
[U]::to(1294, 573, 0.3); [U]::click(); [U]::rest(5); shot reset; state reset
quit; shot b3
# several at once, out to the desktop and into the other dock
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class K { [DllImport("user32")] static extern void keybd_event(byte v, byte s, uint f, IntPtr e); public static void ctrl(bool on) { keybd_event(0x11, 0, on ? 0u : 2u, IntPtr.Zero); } }
'@
save; Start-Process app/DockDesk.exe; [U]::rest(7)
function three($a, $b, $c) { [K]::ctrl($true); foreach ($p in $a, $b, $c) { [U]::to($p[0], $p[1], 0.3); [U]::click(); [U]::rest(0.2) }; [K]::ctrl($false) }
three @(756, 385) @(838, 385) @(920, 385)
[U]::down(); [U]::to(900, 600, 0.4); [U]::to(300, 500, 0.6); [U]::rest(0.5); shot c0; [U]::up(); [U]::rest(4); shot c1; state back
three @(756, 385) @(838, 385) @(920, 385)
[U]::down(); [U]::to(900, 600, 0.4); [U]::to(960, 760, 0.6); [U]::rest(0.5); [U]::up(); [U]::rest(3); shot c2; state moved
[IO.File]::ReadAllText("$env:APPDATA\DockDesk\config.json") | Set-Content film/config2.txt
Start-Process app/DockDesk.exe; [U]::rest(2); [U]::place('DockDesk', 570, 116, 780, 900); [U]::rest(1)
[U]::to(700, 230, 0.2); [U]::click(); [U]::type('a'); [U]::rest(1); shot all1; 1..3 | ForEach-Object { [U]::to(1100, 700, 0.1); [U]::wheel(-10); [U]::rest(1); shot "all$($_ + 1)" }
