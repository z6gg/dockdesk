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
[U]::to(1262, 477, 0.3); [U]::click(); [U]::rest(5); shot reset; state reset
quit; shot b3
