# a test: extensions at the edges, and windows with the dock's glass
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$conf.docks[0].mini = $true; $conf.docks[0].mini_mode = 1; $conf.docks[0].mini_size = 74; $conf.docks[0].mini_at = @(960, 4); $conf.docks[0].title_on = $true; $conf.docks[0].tabs_on = $false
$conf.docks[1].mini = $true; $conf.docks[1].mini_mode = 1; $conf.docks[1].mini_size = 74; $conf.docks[1].mini_at = @(4, 600)
$conf.name_x = 0.3; $conf.name_back = 2
$conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
[U]::to(1500, 860, 0.1)
Start-Process app/DockDesk.exe
[U]::rest(3); shot closed
[U]::to(960, 40, 0.2); [U]::rest(0.3); [U]::click()
0..9 | ForEach-Object { shot "open$_"; Start-Sleep -Milliseconds 40 }
[U]::rest(1); shot open
[U]::to(1500, 860, 0.1); [U]::click()
0..5 | ForEach-Object { shot "shut$_"; Start-Sleep -Milliseconds 40 }
[U]::rest(1)
[U]::to(960, 40, 0.2); [U]::down(); [U]::to(985, 85, 0.3); shot pull; [U]::to(1700, 1000, 0.4); [U]::up(); [U]::rest(1); shot bottom
Start-Process app/DockDesk.exe; [U]::rest(1); Start-Process app/DockDesk.exe -ArgumentList '--tasks'; [U]::rest(1.5); shot windows
