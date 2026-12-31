# the popup in the corner and in the settings, how the task manager closes, and the plain colors
$cfg = "$env:APPDATA\DockDesk\config.json"
$clips = @()
function with($change) {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force
    Start-Sleep 1
    $c = Get-Content $cfg -Raw | ConvertFrom-Json
    & $change $c
    [IO.File]::WriteAllText($cfg, ($c | ConvertTo-Json -Depth 9))
    Start-Process app/DockDesk.exe -ArgumentList '--again'
    Start-Sleep 5
}
function set($c, $n, $v) { $c | Add-Member $n $v -Force }
function film($n, $do) { $a = [U]::clock.Elapsed.TotalSeconds; & $do; $script:clips += , @($n, $a, ([U]::clock.Elapsed.TotalSeconds - $a)) }
# presses the X of the window by that name
function shutdown-window($n) {
    $w = [regex]::Match([U]::windows(), "DockDeskWindow '$n' (-?\d+),(-?\d+),(-?\d+),(-?\d+)")
    [U]::to([int]$w.Groups[3].Value - 24, [int]$w.Groups[2].Value + 21, 0.2); [U]::rest(0.15); [U]::click()
}
function settings { Start-Process app/DockDesk.exe }
[U]::to(200, 960, 0.1)
with { param($c) $c.seen = '1.1.0'; $c.delay = 0 }
Start-Sleep 4; shot corner
film fly { settings; [U]::rest(1.8) }; shot inside
[U]::windows() | Set-Content film/w0.txt
film back { shutdown-window 'DockDesk'; [U]::to(200, 960, 0.1); [U]::rest(1.6) }; shot again
[U]::windows() | Set-Content film/w1.txt
settings; [U]::rest(1.8)
film esc { [U]::key(0x1b); [U]::rest(0.8) }; shot closed
shutdown-window 'DockDesk'; Start-Sleep 1; shot none
$env:DOCKDESK_VER = '1.0.0'
with { param($c) set $c updates $true; $c.seen = '99' }
settings; Start-Sleep 24; shot update
$env:DOCKDESK_VER = ''
foreach ($k in 0..5) {
    with { param($c) set $c kind $k; $c.seen = '99'; set $c updates $false }
    Start-Process app/DockDesk.exe '--tasks'; Start-Sleep 5; shot "tasks$k"
    film "out$k" { shutdown-window 'Task Manager - DockDesk'; [U]::to(200, 960, 0.1); [U]::rest(1.2) }
}
[U]::windows() | Set-Content film/w2.txt
foreach ($t in 1, 2) {
    with { param($c) set $c plain $true; set $c plain_as $t; $c.seen = '1.1.0'; set $c kind 0 }
    Start-Sleep 4; shot "plain$t-corner"
    settings; [U]::rest(1.8); shot "plain$t-inside"; [U]::key(0x1b); [U]::rest(0.6)
    [U]::to(700, 419, 0.3); [U]::click(); [U]::rest(0.5); shot "plain$t-look"
    shutdown-window 'DockDesk'; Start-Sleep 1
    Start-Process app/DockDesk.exe '--tasks'; Start-Sleep 5; shot "plain$t-tasks"
    shutdown-window 'Task Manager - DockDesk'; [U]::rest(1.2)
    [U]::to(1010, 318, 0.3); [U]::right(); [U]::rest(0.8); shot "plain$t-menu"; [U]::key(0x1b); [U]::rest(0.5)
}
Get-Content "$env:APPDATA\DockDesk\log.txt" -ErrorAction Ignore | Set-Content film/log.txt
Start-Sleep 1
$rec.StandardInput.Write('q'); $rec.WaitForExit()
foreach ($c in $clips) { ffmpeg -v error -y -ss ([Math]::Max(0, $c[1])) -t ($c[2] + 2) -i film/raw.mkv -c:v libx264 -preset slow -crf 12 -pix_fmt yuv444p "film/$($c[0]).mp4" }
Remove-Item film/raw.mkv -ErrorAction Ignore
