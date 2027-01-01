# a test: the accent out of several wallpapers, and the other places it can come from
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
function paint($n, $a, $b, $dot) {
    $m = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($m)
    $c = { param($q) [Drawing.ColorTranslator]::FromHtml($q) }
    $g.FillRectangle((New-Object Drawing.Drawing2D.LinearGradientBrush ((New-Object Drawing.Point 0, 0), (New-Object Drawing.Point 1920, 1080), (& $c $a), (& $c $b))), 0, 0, 1920, 1080)
    $g.FillEllipse((New-Object Drawing.SolidBrush (& $c $dot)), 1250, 100, 420, 420)
    $m.Save("$pwd\film\$n.bmp", [Drawing.Imaging.ImageFormat]::Bmp); $g.Dispose(); $m.Dispose()
}
paint forest '#0e1f14' '#3d6b45' '#c8d8a0'; paint night '#050608' '#101318' '#d0452c'; paint sand '#f3e6cf' '#e0b98a' '#7a4a2a'; paint grey '#202020' '#707070' '#c0c0c0'; paint snow '#ffffff' '#dfe9f2' '#8fb7d6'
$conf.intro = $false; $conf.acc_on = $true; $conf.docks[1].mini = $false
Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force
function fresh { Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1; [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", ($conf | ConvertTo-Json -Depth 9)); Start-Process app/DockDesk.exe -ArgumentList '--again'; Start-Sleep 5; Start-Process app/DockDesk.exe; Start-Sleep 2; [U]::place('DockDesk', 1040, 240, 780, 700); [U]::rest(1); [U]::to(1140, 306, 0.2); [U]::click(); [U]::type('accent'); [U]::rest(1) }
fresh; shot wall
foreach ($n in 'forest', 'night', 'sand', 'grey', 'snow') { [U]::wall("$pwd\film\$n.bmp"); Start-Sleep 5; shot $n }
[U]::wall((Resolve-Path .github/film/wall.jpg).Path); Start-Sleep 4
$conf.acc_from = 1; fresh; shot windows
$conf.acc_from = 2; $conf.acc = 0xff5a36; fresh; shot custom
# what was chosen before there was a choice of three
$conf.Remove('acc_from'); $conf.acc_win = $false; fresh; shot old
Remove-Item film/*.bmp
Get-ChildItem film/*.png | ForEach-Object { ffmpeg -v error -y -i $_.FullName -vf scale=960:-1 "film/$($_.BaseName).jpg" }
