# plays what can only be tried with a real mouse and a desktop of its own
[U]::slow = 1
$p = "$env:APPDATA\DockDesk\config.json"
$c = Get-Content $p -Raw | ConvertFrom-Json
$c.seen = ''; $c.mode = 0
[IO.File]::WriteAllText($p, ($c | ConvertTo-Json -Depth 9))
$env:DOCKDESK_SLOW = ''
$src = Start-Process powershell '-ExecutionPolicy Bypass -WindowStyle Hidden -File .github/film/drag.ps1' -PassThru
[U]::to(1500, 860, 0.1)
Start-Process app/DockDesk.exe
Start-Sleep 9
shot new
[U]::windows() | Set-Content film/w0.txt
function pull($x, $y, $s) { [U]::to($x, 760, 0.4); [U]::down(); Start-Sleep -Milliseconds 300; [U]::to($x + 20, 740, 0.3); [U]::to($s[0], $s[1], 1.2); Start-Sleep -Milliseconds 600; [U]::up(); Start-Sleep 4 }
# the free end of the small dock, an app's icon in the big one, a link in the small one
pull 150 760 @(1090, 776); shot drop1
pull 250 760 @(836, 377); shot drop2
pull 350 760 @(1090, 800); shot drop3
Start-Process app/DockDesk.exe; Start-Sleep 2
[U]::to(640, 490, 0.2); [U]::click(); Start-Sleep 1; shot about
[U]::to(640, 290, 0.2); [U]::click(); Start-Sleep 1
[U]::to(1326, 238, 0.2); [U]::click(); Start-Sleep 1
[U]::to(1010, 318, 0.3); [U]::right(); Start-Sleep 1; shot menu
[U]::to(1060, 384, 0.3); [U]::click(); Start-Sleep 3; shot pick0
[U]::windows() | Set-Content film/w1.txt
$w = [regex]::Match((Get-Content film/w1.txt -Raw), "Add Items - DockDesk' (\d+),(\d+)")
$x = [int]$w.Groups[1].Value; $y = [int]$w.Groups[2].Value
[U]::to($x + 90, $y + 150, 0.3); [U]::click(); Start-Sleep 3; shot pick1
[U]::to($x + 640, $y + 135, 0.3); [U]::click(); Start-Sleep 4; shot pick2
[U]::to($x + 90, $y + 190, 0.3); [U]::click(); Start-Sleep 1; shot pick3
[U]::to($x + 630, $y + 138, 0.3); [U]::click(); Start-Sleep 4; shot pick4
[Windows.Forms.SendKeys]::SendWait("$env:WINDIR\win.ini{ENTER}"); Start-Sleep 4; shot pick5
[U]::to($x + 90, $y + 65, 0.3); [U]::click(); [U]::type('pa'); Start-Sleep 1; shot pick6
[U]::to($x + 680, $y + 22, 0.3); [U]::click(); Start-Sleep 1; shot docks
Get-ChildItem $desk | Select-Object Name | Out-String | Set-Content film/desk.txt
Stop-Process $src -ErrorAction Ignore
