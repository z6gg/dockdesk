# films for the README: the three minidocks, several icons at once, the task manager
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class K { [DllImport("user32")] static extern void keybd_event(byte v, byte s, uint f, IntPtr e); public static void ctrl(bool on) { keybd_event(0x11, 0, on ? 0u : 2u, IntPtr.Zero); } }
'@
function fresh {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1
    [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", ($conf | ConvertTo-Json -Depth 9))
    Start-Process app/DockDesk.exe -ArgumentList '--again'; Start-Sleep 9
}
$conf.intro = $false; $conf.tasks_at = @(590, 220, 740, 580)
$both = $conf.docks; $conf.docks = @($both[0])
$d = $conf.docks[0]; $d.mini = $true; $d.mini_size = 64
# name, style, where it is, and where the mouse waits
foreach ($m in @(@('float', 0, 960, 420, 1180, 700), @('ext', 1, 960, 1078, 1180, 700), @('isle', 2, 960, 2, 1180, 400))) {
    $d.mini_mode = $m[1]; $d.mini_at = @($m[2], $m[3])
    [U]::to($m[4], $m[5], 0.1); fresh
    $y = [Math]::Min([Math]::Max($m[3], 34), 990)
    mark $m[0]; [U]::rest(0.4)
    [U]::to($m[2], $y, 0.7); [U]::rest(0.15); [U]::click(); [U]::rest(1.0); shot $m[0]; [U]::rest(0.6)
    [U]::to($m[4], $m[5], 0.6); [U]::click(); [U]::rest(1.2)
    mark "$($m[0])-end"
}
$d.mini = $false; $conf.docks = $both
[U]::to(1180, 640, 0.1); fresh
mark pick; [U]::rest(0.3)
[K]::ctrl($true)
[U]::to(756, 385, 0.6); [U]::click(); [U]::to(920, 385, 0.35); [U]::click(); [U]::to(1084, 480, 0.4); [U]::click(); [U]::rest(0.2)
[K]::ctrl($false); [U]::rest(0.3); shot pick
[U]::down(); [U]::rest(0.1); [U]::to(1040, 776, 0.9); [U]::rest(0.4); shot carry; [U]::up(); [U]::rest(1.4)
mark pick-end; shot picked
# the small task manager opens into the window and closes again
$d.mini = $true; $d.mini_mode = 0; $d.mini_at = @(1800, 940); $conf.docks = @($d)
$conf.tasks_on = $true; $conf.tasks_mode = 1; $conf.tasks_mini = @(@(620, 250, 300, 252), $null)
[U]::to(1080, 700, 0.1); fresh; shot tasks-small
mark tasks; [U]::rest(0.5)
[U]::to(880, 282, 0.7); [U]::rest(0.15); [U]::click(); [U]::rest(1.6); shot tasks
[U]::to(1460, 880, 0.7); [U]::click(); [U]::rest(1.2)
mark tasks-end
$rec.StandardInput.Write('q'); $rec.WaitForExit()
[IO.File]::WriteAllText("$pwd\film\path.txt", [U]::trail())
[IO.File]::WriteAllLines("$pwd\film\marks.txt", $marks)
python -m pip install -q numpy
python .github/film/cut.py film film/docs more
