# a test: extensions that stay at the edge when they're open, and closed ones as long as the dock
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$env:DOCKDESK_SLOW = '3'; [U]::slow = 1
function fresh($f) {
    Start-Process app/DockDesk.exe -ArgumentList '--quit'; Start-Sleep 5
    & $f
    $conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
    Start-Process app/DockDesk.exe; Start-Sleep 9
}
$conf.docks[1].pos = @(1500, 500); $conf.docks[0].mini = $true; $conf.docks[0].tabs_on = $false; $conf.intro = $false; $conf.mode = 1
foreach ($m in $false, $true) { foreach ($s in 1, 2) { foreach ($e in @(@('top', 700, 3), @('left', 3, 500), @('bottom', 1000, 1076), @('right', 1916, 420))) {
    if (!$m -and $s -eq 2) { continue }
    fresh { $conf.mini_match = $m; $conf.docks[0].mini_mode = $s; $conf.docks[0].mini_size = 56; $conf.docks[0].mini_at = @($e[1], $e[2]); $conf.docks[0].Remove('pos') }
    $n = "$s-$m-$($e[0])"
    [U]::to(1300, 700, 0.1); shot "$n-shut"
    [U]::to([Math]::Min([Math]::Max($e[1], 24), 1896), [Math]::Min([Math]::Max($e[2], 24), 1056), 0.3); Start-Sleep 1; [U]::click()
    0..3 | ForEach-Object { shot "$n-$_"; Start-Sleep -Milliseconds 90 }
    Start-Sleep 3; shot "$n-open"
    [U]::to(1300, 700, 0.1); [U]::click(); Start-Sleep -Milliseconds 250
    0..1 | ForEach-Object { shot "$n-z$_"; Start-Sleep -Milliseconds 90 }
    Start-Sleep 2
} } }
Get-ChildItem film -Filter *.png | Group-Object { $_.Name -replace '-[^-]*\.png$' } | ForEach-Object {
    $a = $_.Group | Sort-Object { $_.Name -replace '-shut', '-!' }
    $list = @(); $a | ForEach-Object { $list += '-i'; $list += $_.FullName }
    $k = 0; $f = ($a | ForEach-Object { "[$k]scale=640:-1[v$k];"; $k++ }) -join ''
    $l = (0..($a.Count - 1) | ForEach-Object { "$($_ % 4 * 640)_$([Math]::Floor($_ / 4) * 360)" }) -join '|'
    $v = (0..($a.Count - 1) | ForEach-Object { "[v$_]" }) -join ''
    ffmpeg -v error -y @list -filter_complex "$f$($v)xstack=inputs=$($a.Count):layout=$l" -q:v 3 "film/sheet-$($_.Name).jpg"
}
