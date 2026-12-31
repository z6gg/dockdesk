# a test: the name beside the tabs and below the icons, and bigger tabs
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
function fresh {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1
    [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", ($conf | ConvertTo-Json -Depth 9))
    Start-Process app/DockDesk.exe -ArgumentList '--again'; Start-Sleep 4
}
$conf.intro = $false; $d = $conf.docks[0]; $d.title_on = $true
[U]::to(1500, 860, 0.1)
fresh; shot above
$conf.name_row = $true; fresh; shot beside
$conf.tab_k = 1.5; $conf.name_size = 20; fresh; shot big
$conf.tab_k = 1; $conf.name_size = 14; $conf.name_back = 2; $d.tabs_hide = $true; fresh; shot hide1
[U]::to(900, 312, 0.3); [U]::rest(1); shot hide2; [U]::to(1500, 860, 0.1)
$d.tabs_hide = $false; $d.tabs += @{ name = 'A Longer Name'; items = @() }, @{ name = 'Another One'; items = @() }, @{ name = 'And More Of It'; items = @() }; fresh; shot many
$d.tabs = $d.tabs[0..1]; $d.title = 'Resized'; fresh
[U]::to(1214, 531, 0.3); [U]::down(); [U]::to(860, 531, 0.8); [U]::rest(0.5); shot narrow; [U]::up(); [U]::rest(0.5)
# hanging from the top edge
$conf.docks = @($d); $conf.name_low = $true; $d.mini = $true; $d.mini_size = 64
foreach ($m in 1, 2) { foreach ($y in 2, 1078) {
    $d.mini_mode = $m; $d.mini_at = @(960, $y); $d.cols = 6; $d.rows = 2
    [U]::to(1500, 560, 0.1); fresh
    [U]::to(960, [Math]::Min([Math]::Max($y, 34), 1040), 0.3); [U]::click(); [U]::rest(0.12); shot "m$m-$y-mid"; [U]::rest(1.5); shot "m$m-$y"
    if ($y -eq 2) { [U]::type('ca'); [U]::rest(1); shot "m$m-find"; [U]::key(0x1b); [U]::rest(0.6) }
} }
Start-Process app/DockDesk.exe; [U]::rest(2); [U]::place('DockDesk', 570, 216, 780, 700); [U]::rest(1)
[U]::to(700, 230, 0.2); [U]::click(); [U]::type('name'); [U]::rest(1); shot set
Get-ChildItem film/*.png | ForEach-Object { $n = $_.BaseName; ffmpeg -v error -y -i $_.FullName -vf "crop=900:640:510:$(if ($n -match '^m\d-(2|find)') { 0 } elseif ($n -match '1078') { 440 } else { 215 }),scale=600:-1" "film/$n.jpg" }
