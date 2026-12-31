# a test: selecting docks with the mouse, changing them together, and undo
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$conf.docks += @{ pos = @(200, 300); cols = 2; rows = 2; title = 'Third'; tabs = @(@{ name = 'Main'; items = @() }) }
$conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
function keys($k) { [System.Windows.Forms.SendKeys]::SendWait($k); [U]::rest(1.5) }
[U]::to(1500, 860, 0.1)
Start-Process app/DockDesk.exe
[U]::rest(6)
[U]::to(600, 180, 0.3); [U]::down(); [U]::to(1100, 760, 0.6); [U]::rest(0.3); shot band
[U]::up(); [U]::rest(0.6); shot picked
[U]::to(990, 760, 0.3); [U]::right(); [U]::rest(1); shot menu
[U]::to(1500, 900, 0.3); [U]::click(); [U]::rest(1); shot none
[U]::to(600, 180, 0.3); [U]::down(); [U]::to(1100, 760, 0.6); [U]::up(); [U]::rest(0.4)
keys '{DEL}'; shot gone
keys '^%z'; shot undone
keys '^%+z'; shot redone
keys '^%z'
[U]::to(600, 180, 0.3); [U]::down(); [U]::to(1100, 760, 0.6); [U]::up(); [U]::rest(0.4); keys '{ESC}'; shot esc
# the first click on the desktop, from another window
Start-Process notepad; [U]::rest(3); shot notepad
[U]::to(60, 60, 0.3); [U]::down(); [U]::to(300, 1000, 0.6); [U]::rest(0.3); shot first; [U]::up()
Get-Process notepad | Stop-Process
# with icons on the desktop
Start-Process app/DockDesk.exe -ArgumentList '--quit'; [U]::rest(3)
$conf.desk = $true
$conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
Start-Process app/DockDesk.exe; [U]::rest(6)
[U]::to(660, 180, 0.3); [U]::down(); [U]::to(1100, 760, 0.6); [U]::rest(0.3); shot desk; [U]::up(); [U]::rest(1); shot desk2
[U]::windows() | Out-File film/windows.txt
