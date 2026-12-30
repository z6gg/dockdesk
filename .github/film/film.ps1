$ErrorActionPreference = 'Stop'
$slow = 4
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms @'
using System; using System.Threading; using System.Drawing; using System.Runtime.InteropServices; using System.Text;
public static class U {
    [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
    [DllImport("user32")] static extern void keybd_event(byte v, byte s, uint f, IntPtr e);
    [DllImport("user32")] public static extern bool SetProcessDPIAware();
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool SystemParametersInfo(uint a, uint b, string c, uint d);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
    [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int c);
    delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32")] static extern bool EnumWindows(Each e, IntPtr l);
    [DllImport("user32")] static extern bool EnumChildWindows(IntPtr p, Each e, IntPtr l);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
    [DllImport("user32")] static extern int GetWindowRgnBox(IntPtr h, out R r);
    public struct R { public int a, b, c, d; }
    public static double slow = 1, x = 960, y = 900;
    public static void wall(string p) { SystemParametersInfo(20, 0, p, 3); }
    public static void bar(bool on) { ShowWindow(FindWindow("Shell_TrayWnd", null), on ? 5 : 0); }
    public static string windows() {
        var s = new StringBuilder();
        Each f = (h, l) => {
            var c = new StringBuilder(99); GetClassName(h, c, 99);
            if (IsWindowVisible(h)) { var t = new StringBuilder(99); GetWindowText(h, t, 99); R r, g; GetWindowRect(h, out r); int k = GetWindowRgnBox(h, out g);
                s.AppendLine(c + " '" + t + "' " + r.a + "," + r.b + "," + r.c + "," + r.d + " region " + k + ": " + g.a + "," + g.b + "," + g.c + "," + g.d); }
            return true; };
        EnumWindows(f, IntPtr.Zero); return s.ToString();
    }
    public static void rest(double s) { Thread.Sleep((int)(s * 1000 * slow)); }
    // like a hand: starts and ends gently
    public static void to(double nx, double ny, double s) {
        double ax = x, ay = y; var w = System.Diagnostics.Stopwatch.StartNew(); s *= slow;
        for (;;) {
            double k = Math.Min(1, w.Elapsed.TotalSeconds / s), e = k * k * k * (k * (k * 6 - 15) + 10);
            x = ax + (nx - ax) * e; y = ay + (ny - ay) * e; SetCursorPos((int)Math.Round(x), (int)Math.Round(y));
            if (k >= 1) return; Thread.Sleep(5);
        }
    }
    public static void down() { mouse_event(2, 0, 0, 0, IntPtr.Zero); }
    public static void up() { mouse_event(4, 0, 0, 0, IntPtr.Zero); }
    public static void click() { down(); rest(.07); up(); }
    public static void right() { mouse_event(8, 0, 0, 0, IntPtr.Zero); rest(.07); mouse_event(16, 0, 0, 0, IntPtr.Zero); }
    public static void wheel(int n) { mouse_event(0x800, 0, 0, n * 120, IntPtr.Zero); }
    public static void key(int v) { keybd_event((byte)v, 0, 0, IntPtr.Zero); Thread.Sleep(30); keybd_event((byte)v, 0, 2, IntPtr.Zero); }
    public static void type(string t) { foreach (char c in t.ToUpper()) { key(c); rest(.13); } }
    public static void shot(string p) { using (var b = new Bitmap(1920, 1080)) using (var g = Graphics.FromImage(b)) { g.CopyFromScreen(0, 0, 0, 0, b.Size); b.Save(p); } }
}
'@
[void][U]::SetProcessDPIAware()
New-Item -ItemType Directory film -Force | Out-Null
Set-DisplayResolution -Width 1920 -Height 1080 -Force
Start-Sleep 3
$desk = [Environment]::GetFolderPath('Desktop')
Get-ChildItem $desk, 'C:\Users\Public\Desktop' -File -ErrorAction Ignore | Remove-Item -Force -ErrorAction Ignore
$ico = "$env:TEMP\ico"
python .github/film/icons.py $ico
$sh = New-Object -ComObject WScript.Shell
Get-ChildItem $ico -Filter *.ico | ForEach-Object {
    $l = $sh.CreateShortcut("$desk\$($_.BaseName).lnk")
    $l.TargetPath = "$env:WINDIR\notepad.exe"; $l.IconLocation = "$($_.FullName),0"; $l.Save()
}
[U]::wall((Resolve-Path .github/film/wall.jpg).Path)
[U]::bar($false)
(New-Object -ComObject Shell.Application).MinimizeAll()
$k = { param($names) @($names | ForEach-Object { "$desk\$_.lnk" }) }
$conf = @{
    docks = @(
        @{ pos = @(704, 290); cols = 6; rows = 2; title = 'Desktop'; tabs_on = $true; tab = 0; tabs = @(
                @{ name = 'Apps'; items = & $k @('Mail', 'Calendar', 'Messages', 'Browser', 'Maps', 'Weather', 'Notes', 'Photos', 'Camera', 'Cloud', 'Clock', 'Calculator') },
                @{ name = 'Play'; items = & $k @('Games', 'Movies', 'Paint') }) },
        @{ pos = @(786, 690); cols = 4; rows = 1; title = 'Dock 2'; tabs = @(@{ name = 'Favorites'; items = & $k @('Music', 'Terminal', 'Books') }) })
    mode = 2; radius = 24; labels = $true; intro = $true; delay = 0; updates = $false; shadow = 0.3; icon = 56
}
New-Item -ItemType Directory "$env:APPDATA\DockDesk" -Force | Out-Null
$conf | ConvertTo-Json -Depth 9 | ForEach-Object { [IO.File]::WriteAllText("$env:APPDATA\DockDesk\config.json", $_) }
[U]::slow = $slow
$env:DOCKDESK_SLOW = "$slow"
$ff = New-Object Diagnostics.ProcessStartInfo 'ffmpeg', "-v error -y -f gdigrab -framerate $(60 / $slow) -i desktop -c:v libx264 -preset ultrafast -crf 8 -pix_fmt yuv444p film/raw.mkv"
$ff.UseShellExecute = $false; $ff.RedirectStandardInput = $true
$rec = [Diagnostics.Process]::Start($ff)
$t0 = [Diagnostics.Stopwatch]::StartNew()
function mark($n) { "{0:0.00} {1}" -f $t0.Elapsed.TotalSeconds, $n | Tee-Object film/marks.txt -Append }
try { . ./.github/film/scenes.ps1 } finally {
    $rec.StandardInput.Write('q'); $rec.WaitForExit()
    [U]::windows() | Set-Content film/windows.txt
    Copy-Item "$env:APPDATA\DockDesk\*" film -ErrorAction Ignore
}
