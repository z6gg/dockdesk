# a test: a selection that starts from another window
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$conf.docks += @{ pos = @(200, 300); cols = 2; rows = 2; title = 'Third'; tabs = @(@{ name = 'Main'; items = @() }) }
$conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
function keys($k) { [System.Windows.Forms.SendKeys]::SendWait($k); [U]::rest(1.5) }
[U]::to(1500, 860, 0.1)
Start-Process app/DockDesk.exe
[U]::rest(6)
[U]::to(60, 60, 0.3); [U]::click(); [U]::rest(1)
Start-Process notepad; [U]::rest(3); shot notepad
[U]::to(60, 60, 0.3); [U]::down(); [U]::to(300, 1000, 0.6); [U]::rest(0.3); shot first; [U]::up()
[U]::rest(1)
