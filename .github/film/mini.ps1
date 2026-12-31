# the minidock in all its styles, with a real mouse; keeps screenshots and the openings frame by frame
$cfg = "$env:APPDATA\DockDesk\config.json"
function with($change) {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force
    Start-Sleep 1
    $c = Get-Content $cfg -Raw | ConvertFrom-Json
    & $change $c
    [IO.File]::WriteAllText($cfg, ($c | ConvertTo-Json -Depth 9))
    Start-Process app/DockDesk.exe -ArgumentList '--again'
    Start-Sleep 6
}
function mid { $c = Get-Content $cfg -Raw | ConvertFrom-Json; $m = $c.docks[0].mini_at; "$($m[0]) $($m[1]) size $($c.docks[0].mini_size) mode $($c.docks[0].mini_mode) pos $($c.docks[0].pos)" | Add-Content film/state.txt; , $m }
$clips = @()
# opens and closes it, filmed
function play($n, $x, $y) {
    [U]::to($x, $y, 0.4); [U]::rest(0.3); shot "$n-over"
    $a = [U]::clock.Elapsed.TotalSeconds
    [U]::click(); [U]::rest(1.3); shot "$n-open"
    [U]::to(200, 960, 0.3); [U]::click(); [U]::rest(1.2); shot "$n-shut"
    $script:clips += , @($n, $a, ([U]::clock.Elapsed.TotalSeconds - $a))
}
[U]::to(1500, 860, 0.1)
Start-Process app/DockDesk.exe
[U]::rest(3.4)
$a = [U]::clock.Elapsed.TotalSeconds
[U]::to(1010, 318, 0.3); [U]::right(); [U]::rest(0.8); shot menu
[U]::to(1070, 637, 0.4); [U]::click(); [U]::to(1400, 900, 0.3); [U]::rest(1.2); shot turned
$clips += , @('turn', $a, ([U]::clock.Elapsed.TotalSeconds - $a))
Start-Sleep 2
$m = mid
play float $m[0] $m[1]
# moved, then made larger by a corner
[U]::to($m[0], $m[1], 0.3); [U]::down(); [U]::to(260, 300, 0.6); [U]::up(); [U]::rest(0.5); Start-Sleep 2; $m = mid; shot moved
[U]::to($m[0] + 27, $m[1] + 27, 0.3); [U]::down(); [U]::to($m[0] + 60, $m[1] + 60, 0.5); [U]::up(); [U]::rest(0.5); Start-Sleep 2; $m = mid; shot larger
play corner $m[0] $m[1]
# the open dock takes its button along
[U]::to($m[0], $m[1], 0.3); [U]::click(); [U]::rest(1.2)
$c = Get-Content $cfg -Raw | ConvertFrom-Json; $p = $c.docks[0].pos
[U]::to($p[0] + 306, $p[1] + 28, 0.4); [U]::down(); [U]::to($p[0] + 806, $p[1] + 228, 0.7); [U]::up(); [U]::rest(0.4); shot carried
[U]::to(200, 960, 0.3); [U]::click(); [U]::rest(1); shot carried-shut; Start-Sleep 2; $m = mid
# the style, out of its menu
[U]::to($m[0], $m[1], 0.3); [U]::right(); [U]::rest(0.8)
[U]::to($m[0] + 60, $m[1] + 351, 0.4); [U]::rest(0.5); shot styles
[U]::key(0x1b); [U]::rest(0.3); [U]::key(0x1b); [U]::rest(0.5)
foreach ($t in @(@('ext', 1), @('isle', 2))) {
    foreach ($e in @(@('top', 700, 3), @('left', 3, 500), @('bottom', 1100, 1030), @('right', 1916, 420))) {
        with { param($c) $c.docks[0].mini = $true; $c.docks[0].mini_mode = $t[1]; $c.docks[0].mini_size = 56; $c.docks[0].mini_at = @($e[1], $e[2]) }
        $x = [Math]::Min([Math]::Max($e[1], 34), 1886); $y = [Math]::Min([Math]::Max($e[2], 34), 996)
        play "$($t[0])-$($e[0])" $x $y
    }
    # around to another edge
    $a = [U]::clock.Elapsed.TotalSeconds
    [U]::to(1886, 420, 0.3); [U]::down(); [U]::to(1400, 60, 0.8); [U]::rest(0.5); [U]::up(); [U]::rest(0.4); shot "$($t[0])-round"
    $clips += , @("$($t[0])-round", $a, ([U]::clock.Elapsed.TotalSeconds - $a))
    Start-Sleep 2; $m = mid
}
# opens when pointed at, typing searches, and closes when the mouse goes; then turned back
with { param($c) $c.mini_hover = $true; $c.docks[0].mini_mode = 0; $c.docks[0].mini_at = @(960, 500); $c.docks[0].mini_size = 56 }
[U]::to(960, 500, 0.4); [U]::rest(1.4); shot hover-open
[U]::to(200, 960, 0.4); [U]::rest(1.6); shot hover-shut
with { param($c) $c.mini_hover = $false }
[U]::to(960, 500, 0.4); [U]::rest(0.3); [U]::type('ca'); [U]::rest(2); shot typed
[U]::key(0x1b); [U]::to(200, 960, 0.4); [U]::click(); [U]::rest(1.2)
shot typed-shut
[U]::to(960, 500, 0.4); [U]::right(); [U]::rest(0.6); [U]::to(1020, 819, 0.4); [U]::click(); [U]::rest(1.4); shot normal
# the styles in its menu, which stays open for them
with { param($c) $c.docks[0].mini = $true; $c.docks[0].mini_at = @(960, 200) }
[U]::to(960, 200, 0.4); [U]::right(); [U]::rest(0.6)
[U]::to(1020, 551, 0.4); [U]::rest(0.5); [U]::to(1240, 551, 0.3); [U]::to(1240, 583, 0.2); [U]::click(); [U]::rest(1); shot menu-ext
[U]::to(1240, 615, 0.2); [U]::click(); [U]::rest(1); shot menu-isle
[U]::to(200, 960, 0.4); [U]::click(); [U]::rest(0.5)
# a file held over the closed one opens it, and lands in it
with { param($c) $c.docks[0].mini_mode = 0; $c.docks[0].mini_at = @(960, 500) }
$src = Start-Process powershell '-ExecutionPolicy Bypass -WindowStyle Hidden -File .github/film/drag.ps1' -PassThru
Start-Sleep 6
[U]::to(250, 760, 0.3); [U]::down(); [U]::rest(0.1); [U]::to(270, 740, 0.2); [U]::to(960, 500, 0.5); [U]::rest(1.5); shot held
[U]::up(); Start-Sleep 5; shot dropped
Stop-Process $src -ErrorAction Ignore
[U]::to(200, 960, 0.4); [U]::click(); [U]::rest(1.2); shot dropped-shut
Start-Process app/DockDesk.exe; [U]::rest(1.4)
[U]::place('DockDesk', 570, 216, 780, 700); [U]::rest(1); [U]::to(825, 459, 0.3); [U]::click(); [U]::rest(0.6); shot settings
Get-Content "$env:APPDATA\DockDesk\log.txt" -ErrorAction Ignore | Set-Content film/log.txt
Start-Sleep 1
$rec.StandardInput.Write('q'); $rec.WaitForExit()
foreach ($c in $clips) { ffmpeg -v error -y -ss ([Math]::Max(0, $c[1] - 1)) -t ($c[2] + 2) -i film/raw.mkv -c:v libx264 -preset slow -crf 12 -pix_fmt yuv444p "film/$($c[0]).mp4" }
Remove-Item film/raw.mkv, film/corner*, film/ext-top*, film/isle-top*, film/ext-right*, film/isle-right*, film/isle-left*, film/turned*, film/carried* -ErrorAction Ignore
