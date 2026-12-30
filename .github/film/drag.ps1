# a window to drag things out of: a file, a second file, a link
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$dir = "$env:TEMP\from"; New-Item -ItemType Directory $dir -Force | Out-Null
'a' | Set-Content "$dir\report.txt"; 'b' | Set-Content "$dir\budget.txt"
$f = New-Object Windows.Forms.Form -Property @{ Text = 'from'; StartPosition = 'Manual'; Left = 100; Top = 700; Width = 320; Height = 160; TopMost = $true }
$i = 0
foreach ($n in 'report.txt', 'budget.txt', 'link') {
    $b = New-Object Windows.Forms.Label -Property @{ Text = $n; Left = 10 + 100 * $i++; Top = 20; Width = 90; Height = 60; BackColor = 'LightGray'; Tag = "$dir\$n" }
    $b.Add_MouseDown({
        $d = New-Object Windows.Forms.DataObject
        if ($this.Text -eq 'link') {
            $u = [Text.Encoding]::Unicode.GetBytes("https://example.com/`0")
            $d.SetData('UniformResourceLocatorW', (New-Object IO.MemoryStream (, $u)))
            $d.SetData('UniformResourceLocator', (New-Object IO.MemoryStream (, [Text.Encoding]::ASCII.GetBytes("https://example.com/`0"))))
            $d.SetText('https://example.com/')
            # a browser names the shortcut it offers, without that the desktop makes nothing of it
            $g = New-Object byte[] 596
            $g[0] = 1
            $name = [Text.Encoding]::Unicode.GetBytes('Example.url')
            [Array]::Copy($name, 0, $g, 76, $name.Length)
            $d.SetData('FileGroupDescriptorW', (New-Object IO.MemoryStream (, $g)))
            $d.SetData('FileContents', (New-Object IO.MemoryStream (, [Text.Encoding]::ASCII.GetBytes("[InternetShortcut]`r`nURL=https://example.com/`r`n"))))
        } else { $l = New-Object Collections.Specialized.StringCollection; [void]$l.Add($this.Tag); $d.SetFileDropList($l) }
        [void]$this.DoDragDrop($d, 'Copy, Link, Move')
    })
    $f.Controls.Add($b)
}
[Windows.Forms.Application]::Run($f)
