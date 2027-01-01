# a test: the space around the name of a dock
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
function fresh($n, $near, $edge) {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1
    $conf.name_near = $near; $conf.name_edge = $edge
    [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", ($conf | ConvertTo-Json -Depth 9))
    Start-Process app/DockDesk.exe -ArgumentList '--again'; Start-Sleep 4; shot $n
}
$conf.intro = $false; $conf.docks | ForEach-Object { $_.title_on = $true }
[U]::to(1500, 860, 0.1)
fresh same 9 9; fresh tight 0 0; fresh icons 40 9; fresh edge 9 40
$conf.name_row = $true; fresh row0 0 0; fresh row 30 20; $conf.name_row = $false
$conf.name_back = 1; fresh none 30 9; $conf.name_back = 2; fresh only 2 2; fresh only2 24 9; $conf.name_back = 0
# the slider itself, while it's pulled
fresh pull0 9 9; Start-Process app/DockDesk.exe; [U]::rest(2); [U]::place('DockDesk', 1040, 240, 780, 700); [U]::rest(1)
[U]::to(1140, 306, 0.2); [U]::click(); [U]::type('name to'); [U]::rest(1); shot set
# below the icons
Get-Process DockDesk | Stop-Process -Force
$d = $conf.docks[0]; $conf.docks = @($d); $conf.name_low = $true; $d.mini = $true; $d.mini_size = 64; $d.mini_mode = 1; $d.mini_at = @(960, 2); $d.cols = 6; $d.rows = 2
foreach ($q in @(0, 0), @(40, 9), @(9, 40)) { [U]::to(1500, 860, 0.1); fresh x $q[0] $q[1]; [U]::to(960, 34, 0.3); [U]::click(); [U]::rest(1.5); shot "low-$($q -join '-')" }
Get-ChildItem film/*.png | ForEach-Object { ffmpeg -v error -y -i $_.FullName -vf "crop=$(if ($_.BaseName -eq 'set') { '1300:740:600:230' } else { "640:$(if ($_.BaseName -match '^low') { '560:640:0' } else { '620:640:240' })" })" "film/$($_.BaseName).jpg" }
