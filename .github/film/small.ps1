# a test: the small task manager in its two styles, opened and closed, and the menu with other things in it
function put($c, $n, $v) { $c[$n] = $v }
function fresh {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1
    [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", ($conf | ConvertTo-Json -Depth 9))
    Start-Process app/DockDesk.exe -ArgumentList '--again'; Start-Sleep 9
}
$clips = @()
function film($n, $do) { $a = [U]::clock.Elapsed.TotalSeconds; & $do; $script:clips += , @($n, $a, ([U]::clock.Elapsed.TotalSeconds - $a)) }
function at { $m = [regex]::Match([U]::windows(), "DockDeskWindow 'Task Manager - DockDesk' (-?\d+),(-?\d+),(-?\d+),(-?\d+)"); 1..4 | ForEach-Object { [int]$m.Groups[$_].Value } }
function say($n) { "$n $((at) -join ',')" | Add-Content film/at.txt }
$conf.intro = $false; $conf.tasks_on = $true; $conf.docks = @($conf.docks[1])
$conf.tasks_mode = 1; $conf.tasks_mini = @(@(300, 200, 300, 252), @(700, 8, 460, 60)); $conf.tasks_at = @(500, 200, 740, 580)
[U]::to(200, 960, 0.1); fresh; shot s-float; say float
film s-open { [U]::to(560, 300, 0.1); [U]::to(578, 222, 0.3); [U]::click(); [U]::rest(1.2) }; shot s-big; say big
film s-shut { [U]::to(200, 960, 0.2); [U]::click(); [U]::rest(1.2) }; shot s-again; say again
# by its corner, then down to a strip, and thin
[U]::to(598, 450, 0.3); [U]::down(); [U]::to(720, 560, 0.5); [U]::up(); [U]::rest(0.5); shot s-more; say more
$a = at; [U]::to(($a[2] - 2), ($a[3] - 2), 0.3); [U]::down(); [U]::to(560, 280, 0.5); [U]::up(); [U]::rest(0.5); shot s-less; say less
$a = at; [U]::to(($a[2] - 2), ($a[3] - 2), 0.3); [U]::down(); [U]::to(420, 480, 0.5); [U]::up(); [U]::rest(0.5); shot s-thin; say thin
$a = at; [U]::to(($a[0] + 40), ($a[1] + 20), 0.3); [U]::right(); [U]::rest(0.6); shot s-menu; [U]::key(0x1b); [U]::rest(0.3)
$conf.tasks_mode = 2; fresh; shot s-isle; say isle
film s-isle-open { [U]::to(760, 38, 0.3); [U]::click(); [U]::rest(1.2) }; shot s-isle-big; say isle-big
film s-isle-shut { [U]::to(200, 960, 0.2); [U]::click(); [U]::rest(1.2) }; say isle-again
# to the left edge
[U]::to(760, 38, 0.3); [U]::down(); [U]::to(300, 500, 0.6); [U]::up(); [U]::rest(0.8); shot s-isle-side; say isle-side
# another style, out of its menu
film s-style { [U]::to(200, 500, 0.3); [U]::right(); [U]::rest(0.4); [U]::to(240, 551, 0.2); [U]::rest(0.5); shot s-styles; [U]::to(390, 551, 0.3); [U]::to(390, 583, 0.1); [U]::click(); [U]::rest(1.2) }; shot s-styled; say styled
# the whole window's style
$conf.tasks_mode = 0; fresh; shot s-window; say window
# menus
$conf.tasks_on = $false
[U]::to(200, 960, 0.1); fresh; [U]::to(960, 700, 0.2); [U]::right(); [U]::rest(0.6); shot c-std; [U]::key(0x1b)
$conf.menu_hide = @('dock/Refresh', 'dock/New Dock', 'dock/View', 'dock/Background', 'dock/Lock', 'dock/Snap To Grid'); $conf.menu_more = @('Names On Hover', 'Task Manager Style', 'Start With Windows')
[U]::to(200, 960, 0.1); fresh; [U]::to(960, 700, 0.2); [U]::right(); [U]::rest(0.6); shot c-few; [U]::key(0x1b)
$conf.menu_more = @('Names On Hover', 'Name Background', 'Shake To Drop Icons', 'Single-Click Open', 'Screen Edges Only', 'Accent Color', 'Start With Windows', 'Task Manager Style')
[U]::to(200, 960, 0.1); fresh; [U]::to(960, 700, 0.2); [U]::right(); [U]::rest(0.6); shot c-many; [U]::key(0x1b)
Start-Process app/DockDesk.exe; [U]::rest(1.5); [U]::place('DockDesk', 570, 216, 780, 700); [U]::rest(0.6)
[U]::to(660, 447, 0.3); [U]::click(); [U]::rest(0.5); shot c-set; [U]::windows() | Set-Content film/w.txt
[U]::to(1095, 323, 0.3); [U]::click(); [U]::rest(0.5); shot c-add
Get-Content "$env:APPDATA\DockDesk\log.txt" -ErrorAction Ignore | Set-Content film/log.txt
Start-Sleep 1
$rec.StandardInput.Write('q'); $rec.WaitForExit()
foreach ($c in $clips) { ffmpeg -v error -y -ss ([Math]::Max(0, $c[1])) -t ($c[2] + 1) -i film/raw.mkv -vf "mpdecimate=hi=512:lo=192:frac=0.002,crop=1200:800:200:0,scale=400:-1,tile=6x8" -fps_mode vfr -frames:v 1 -q:v 4 "film/$($c[0]).jpg" }
Get-ChildItem film/*.png | ForEach-Object { ffmpeg -v error -y -i $_.FullName -vf "crop=1300:950:100:0" -q:v 3 "film/$($_.BaseName).jpg" }
Remove-Item film/raw.mkv -ErrorAction Ignore
