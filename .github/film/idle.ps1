# what it needs while nothing moves, also after another program sent it something. The version before 1.3.0 is there to compare
$rec.StandardInput.Write('q'); $rec.WaitForExit(); Remove-Item film/raw.mkv -ErrorAction Ignore
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class N {
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string n);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern uint RegisterWindowMessageW(string n);
    [DllImport("user32")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
    public static string send() { IntPtr r, h = FindWindowW("DockDeskWindow", "DockDeskMain"); SendMessageTimeoutW(h, RegisterWindowMessageW("dockdesk test"), IntPtr.Zero, IntPtr.Zero, 0, 2000, out r); return h.ToString(); }
}
'@
$env:DOCKDESK_SLOW = ''
function idle($n) {
    $p = Get-Process DockDesk | Sort-Object StartTime | Select-Object -First 1
    $a = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 20; $p.Refresh()
    $w = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate / 1MB
    "{0}: {1:0.00}% of a core, {2:0.0} MB private, {3:0.0} MB working set" -f $n, (($p.TotalProcessorTime.TotalMilliseconds - $a) / 200), $w, ($p.WorkingSet64 / 1MB) | Tee-Object film/idle.txt -Append
}
Invoke-WebRequest https://github.com/z6gg/dockdesk/releases/download/v1.2.0/DockDesk.exe -OutFile old.exe -UseBasicParsing
New-Item -ItemType Directory old -Force | Out-Null; Move-Item old.exe old/DockDesk.exe -Force
foreach ($e in 'old/DockDesk.exe', 'app/DockDesk.exe') {
    Get-Process DockDesk -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 2
    "$e $((Get-Item $e).Length) bytes" | Tee-Object film/idle.txt -Append
    Start-Process $e -ArgumentList '--again'; Start-Sleep 20
    idle 'started'
    "sent to $([N]::send())" | Tee-Object film/idle.txt -Append; idle 'after a message'
    Start-Process $e; Start-Sleep 6; [U]::windows() | Set-Content film/w.txt
    Get-Process DockDesk | Sort-Object StartTime | Select-Object -First 1 | Out-Null
    1..20 | ForEach-Object { [void][N]::send(); Start-Sleep -Milliseconds 50 }; idle 'settings open'
}
