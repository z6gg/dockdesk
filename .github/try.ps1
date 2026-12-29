# installs, starts, updates over and removes DockDesk on a clean PC
$ErrorActionPreference = 'Stop'
$at = "$env:LOCALAPPDATA\Programs\DockDesk"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$list = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C0E5B0A-3E0B-4B57-9C55-D0C4DE5C0001}_is1'
function setup { Start-Process out/DockDesk-Setup.exe '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG=setup.log' -Wait }
function alive { @(Get-Process DockDesk -ErrorAction Ignore).Count }
setup
Start-Sleep 8
if (!(Test-Path "$at\DockDesk.exe")) { Get-Content setup.log -Tail 40; throw 'not installed' }
if ((alive) -ne 1) { Get-Content "$env:APPDATA\DockDesk\log.txt" -ErrorAction Ignore; throw 'not running' }
if ((Get-ItemProperty $run).DockDesk -ne "`"$at\DockDesk.exe`"") { throw 'does not start with Windows' }
"installed $((Get-ItemProperty $list).DisplayVersion)"
$was = (Get-Process DockDesk).Id
# over one that runs
setup
Start-Sleep 5
if ((alive) -ne 1 -or (Get-Process DockDesk).Id -eq $was) { throw 'did not start again' }
Start-Process "$at\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait
Start-Sleep 5
if ((alive) -or (Test-Path "$at\DockDesk.exe") -or (Test-Path $list) -or (Get-ItemProperty $run).DockDesk) { throw 'something is left' }
'removed'
