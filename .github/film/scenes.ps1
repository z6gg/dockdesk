[U]::to(1500, 860, 0.1)
Start-Sleep 1
mark start
Start-Process app/DockDesk.exe
[U]::rest(3.4)
mark move
[U]::to(1010, 318, 0.8)
[U]::down(); [U]::rest(0.12)
[U]::to(1170, 400, 0.8)
[U]::to(880, 460, 0.9)
[U]::to(1010, 318, 0.8)
[U]::rest(0.2); [U]::up(); [U]::rest(0.2)
mark size
[U]::to(1214, 531, 0.6)
[U]::down(); [U]::rest(0.1)
[U]::to(1052, 625, 0.8); [U]::rest(0.35)
[U]::to(1214, 531, 0.8)
[U]::rest(0.15); [U]::up(); [U]::rest(0.2)
mark icon
[U]::to(754, 466, 0.7)
[U]::down(); [U]::rest(0.12)
[U]::to(1006, 385, 0.8); [U]::rest(0.3)
[U]::up(); [U]::rest(0.6)
mark search
[U]::to(1080, 420, 0.3)
[U]::type('ca'); [U]::rest(1.1)
[U]::key(0x1b); [U]::rest(0.7)
mark tabs
[U]::to(800, 320, 0.6); [U]::click(); [U]::rest(0.8)
[U]::to(745, 320, 0.4); [U]::click(); [U]::rest(0.6)
mark shake
[U]::to(1010, 318, 0.5)
[U]::down(); [U]::rest(0.1)
foreach ($i in 1..5) { [U]::to(1110, 330, 0.11); [U]::to(910, 330, 0.11) }
[U]::to(1010, 318, 0.2); [U]::up(); [U]::rest(1.7)
[U]::to(1100, 330, 0.4); [U]::click(); [U]::rest(1.1)
mark looks
[U]::to(1010, 318, 0.4)
[U]::down(); [U]::rest(0.1); [U]::to(1290, 400, 0.8); [U]::rest(0.15); [U]::up(); [U]::rest(0.3)
Start-Process app/DockDesk.exe
Start-Sleep -Milliseconds 400
[U]::place('DockDesk', 412, 232, 560, 420)
[U]::rest(0.7)
[U]::to(438, 370, 0.3); [U]::click(); [U]::rest(0.8)
shot n1
mark end
Start-Sleep 1
$rec.StandardInput.Write('q'); $rec.WaitForExit()
shot narrow
[U]::place('DockDesk', 570, 216, 780, 600); [U]::rest(1)
[U]::to(640, 370, 0.1); [U]::click(); [U]::to(1400, 900, 0.1); [U]::rest(1.2); shot looks
[U]::to(640, 490, 0.1); [U]::click(); [U]::to(1400, 900, 0.1); [U]::rest(1.2); shot about
[U]::to(1326, 238, 0.1); [U]::click(); [U]::rest(1)
Start-Process notepad; Start-Process mspaint -ErrorAction Ignore; Start-Process msedge 'about:blank' -ErrorAction Ignore; Start-Sleep 8
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
Start-Process app/DockDesk.exe --tasks; [U]::rest(6); shot tasks
