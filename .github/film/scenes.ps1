[U]::to(960, 900, 0.1)
Start-Sleep 2
mark start
Start-Process app/DockDesk.exe
[U]::rest(4)
[U]::shot("$pwd\film\a.png")
[U]::windows()
mark end
