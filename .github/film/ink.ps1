# the text of a dock over a wallpaper that's light on one side and dark on the other, then the other way around
function wall($n, $l, $r) {
    $b = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($b)
    $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb($l, $l, $l))), 0, 0, 960, 1080)
    $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb($r, $r, $r))), 960, 0, 960, 1080)
    $b.Save("$pwd\film\$n.bmp", [Drawing.Imaging.ImageFormat]::Bmp); $g.Dispose(); $b.Dispose()
}
wall a 240 20; wall b 20 240; wall c 240 240; wall e 125 145
$cfg = "$env:APPDATA\DockDesk\config.json"
$c = Get-Content $cfg -Raw | ConvertFrom-Json
$c.docks[1] | Add-Member show_title $true -Force
[IO.File]::WriteAllText($cfg, ($c | ConvertTo-Json -Depth 9))
[U]::to(200, 960, 0.1)
[U]::wall("$pwd\film\a.bmp")
Start-Process app/DockDesk.exe; Start-Sleep 14; shot ink-a
$t = [U]::clock.Elapsed.TotalSeconds
[U]::wall("$pwd\film\b.bmp"); Start-Sleep 9; shot ink-b
[U]::to(960, 306, 0.3); [U]::down(); [U]::to(560, 330, 1); [U]::up(); Start-Sleep 3; shot ink-moved
$e = [U]::clock.Elapsed.TotalSeconds
[U]::wall("$pwd\film\c.bmp"); Start-Sleep 6; shot ink-c
[U]::wall("$pwd\film\e.bmp"); Start-Sleep 6; shot ink-e
[U]::wall((Resolve-Path .github/film/wall.jpg).Path); Start-Sleep 6; shot ink-wall
Get-Content "$env:APPDATA\DockDesk\log.txt" -ErrorAction Ignore | Set-Content film/log.txt
$rec.StandardInput.Write('q'); $rec.WaitForExit()
ffmpeg -v error -y -ss $t -t ($e - $t) -i film/raw.mkv -vf "crop=1100:640:240:240,mpdecimate=hi=512:lo=192:frac=0.002,scale=480:-1,tile=6x12" -fps_mode vfr -frames:v 1 -q:v 3 film/ink.jpg
Remove-Item film/raw.mkv, film/*.bmp -ErrorAction Ignore
