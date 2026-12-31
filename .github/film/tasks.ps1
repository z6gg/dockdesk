# the task manager moves like a dock: held anywhere empty, back on the screen when it's let go, at the edges or locked if the docks are
$cfg = "$env:APPDATA\DockDesk\config.json"
$clips = @()
function with($change) {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1
    $c = Get-Content $cfg -Raw | ConvertFrom-Json; & $change $c
    [IO.File]::WriteAllText($cfg, ($c | ConvertTo-Json -Depth 9))
    Start-Process app/DockDesk.exe -ArgumentList '--again'; Start-Sleep 5
    Start-Process app/DockDesk.exe '--tasks'; Start-Sleep 5
}
function put($c, $n, $v) { $c | Add-Member $n $v -Force }
function at { $m = [regex]::Match([U]::windows(), "DockDeskWindow 'Task Manager - DockDesk' (-?\d+),(-?\d+),(-?\d+),(-?\d+)"); 1..4 | ForEach-Object { [int]$m.Groups[$_].Value } }
function say($n) { "$n $((at) -join ',')" | Add-Content film/at.txt }
# from a spot in the window, by that much
function drag($n, $ox, $oy, $dx, $dy, $end = $false) {
    $a = at; $x = $a[0] + $ox; $y = $a[1] + $oy; if ($end) { $y = $a[3] - $oy }
    $t = [U]::clock.Elapsed.TotalSeconds
    [U]::to($x, $y, 0.3); [U]::down(); [U]::to($x + $dx, $y + $dy, 0.8); [U]::rest(0.2); say "$n held"; shot "$n-held"
    [U]::up(); [U]::rest(1); say "$n after"; shot $n
    $script:clips += , @($n, $t, ([U]::clock.Elapsed.TotalSeconds - $t))
}
with { param($c) put $c plain_tasks $true; put $c plain $false }
say start
drag left-edge 2 300 -150 0
drag top-edge 400 2 0 -400
drag right 200 20 900 100
drag down 300 18 -200 900 $true
drag up 200 20 -900 -700
drag search 60 70 300 200
[U]::to(200, 960, 0.3)
Start-Process app/DockDesk.exe; [U]::rest(1.5); shot both
[U]::to(700, 419, 0.3); [U]::click(); [U]::rest(0.5); [U]::to(1045, 323, 0.3); [U]::click(); [U]::rest(0.5); shot look
with { param($c) put $c edge_snap $true; put $c margin 20; $c.tasks_at = @(600, 300, 740, 580) }
say edge-start; drag edge 200 20 500 40
with { param($c) put $c edge_snap $false; put $c locked $true; $c.tasks_at = @(1700, 300, 740, 580) }
say locked-start; drag locked 200 20 -300 40
Get-Content "$env:APPDATA\DockDesk\log.txt" -ErrorAction Ignore | Set-Content film/log.txt
$rec.StandardInput.Write('q'); $rec.WaitForExit()
foreach ($c in $clips) { ffmpeg -v error -y -ss $c[1] -t $c[2] -i film/raw.mkv -vf "mpdecimate=hi=512:lo=192:frac=0.002,scale=320:-1,tile=8x12" -fps_mode vfr -frames:v 1 -q:v 4 "film/$($c[0]).jpg" }
Remove-Item film/raw.mkv -ErrorAction Ignore
