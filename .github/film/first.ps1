# a test: a selection that starts from another window
$rec.StandardInput.Write('q'); $rec.WaitForExit()
$conf.docks += @{ pos = @(200, 300); cols = 2; rows = 2; title = 'Third'; tabs = @(@{ name = 'Main'; items = @() }) }
$conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
$env:DOCKDESK_SLOW = '1'; [U]::slow = 1
function keys($k) { [System.Windows.Forms.SendKeys]::SendWait($k); [U]::rest(1.5) }
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public static class F{[StructLayout(LayoutKind.Sequential)]public struct P{public int x,y;}[DllImport("user32")]static extern IntPtr GetForegroundWindow();[DllImport("user32")]static extern IntPtr WindowFromPoint(P p);[DllImport("user32")]static extern IntPtr GetAncestor(IntPtr h,uint f);[DllImport("user32",CharSet=CharSet.Unicode)]static extern int GetClassName(IntPtr h,StringBuilder s,int n);static string n(IntPtr h){var c=new StringBuilder(99);GetClassName(h,c,99);return h+" "+c;}public static string now(){var p=new P{x=60,y=60};var h=WindowFromPoint(p);return DateTime.Now.ToString("mm:ss.fff")+" fg "+n(GetForegroundWindow())+" at "+n(h)+" root "+n(GetAncestor(h,2));}}'
$say = @()
[U]::to(1500, 860, 0.1)
Start-Process app/DockDesk.exe
[U]::rest(6)
[U]::to(60, 60, 0.3); [U]::click(); [U]::rest(1)
Start-Process notepad; [U]::rest(3); shot notepad
[U]::to(60, 60, 0.3); $say += [F]::now(); [U]::down(); 1..10 | % { Start-Sleep -Milliseconds 40; $say += [F]::now() }; [U]::to(300, 1000, 0.6); [U]::rest(0.3); shot first; [U]::up()
[U]::rest(1)

$say += [F]::now(); $say | Out-File film/fg.txt
