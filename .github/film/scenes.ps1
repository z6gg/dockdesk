function shot($n) { [U]::shot("$pwd\film\$n.png") }
[U]::to(1500, 860, 0.1)
Start-Sleep 2
mark start
Start-Process app/DockDesk.exe
[U]::rest(4)
mark move
[U]::to(1010, 318, 0.8)
[U]::down(); [U]::rest(0.15)
[U]::to(1150, 420, 0.9)
[U]::to(860, 470, 1.0)
[U]::to(1010, 318, 0.9)
[U]::rest(0.25); [U]::up(); [U]::rest(0.4)
mark size
[U]::to(1214, 531, 0.6)
[U]::down(); [U]::rest(0.1)
[U]::to(1052, 625, 0.9); [U]::rest(0.3)
shot size
[U]::to(1214, 531, 0.9)
[U]::rest(0.15); [U]::up(); [U]::rest(0.4)
mark icon
[U]::to(836, 776, 0.7)
shot icon0
[U]::down(); [U]::rest(0.12)
[U]::to(920, 470, 0.9); [U]::rest(0.5)
shot icon
[U]::up(); [U]::rest(0.8)
shot icon2
mark search
[U]::to(1100, 440, 0.4)
[U]::type('ca'); [U]::rest(1.5)
shot search
[U]::key(0x1b); [U]::rest(0.8)
mark tabs
[U]::to(800, 320, 0.6); [U]::click(); [U]::rest(1.0)
shot tabs
[U]::to(745, 320, 0.4); [U]::click(); [U]::rest(0.9)
mark shake
[U]::to(1010, 318, 0.5)
[U]::down(); [U]::rest(0.1)
foreach ($i in 1..5) { [U]::to(1110, 330, 0.11); [U]::to(910, 330, 0.11) }
[U]::to(1010, 318, 0.2); [U]::up(); [U]::rest(1.6)
shot shake
[U]::rest(0.6); [U]::to(1100, 330, 0.3); [U]::click(); [U]::rest(1.4)
shot gather
mark settings
[U]::to(1500, 860, 0.5)
Start-Process app/DockDesk.exe
[U]::rest(1.2)
shot set0
mark end
[U]::windows() | Set-Content film/w1.txt
[U]::to(640, 410, 0.1); [U]::click(); [U]::rest(1); shot set2
foreach ($y in 290, 330, 370, 410, 450, 490) { [U]::to(640, $y, 0.1); [U]::click(); [U]::rest(0.6); shot "page$y" }
Start-Process app/DockDesk.exe --tasks; [U]::rest(1.5); shot tasks
