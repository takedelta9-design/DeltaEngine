# Opens the live window, pictures that window alone (normal, then resized) into out\bark, and closes it again.
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int ht, bool p);
}
"@
[void][W]::SetProcessDPIAware()
$p = Start-Process -FilePath (Resolve-Path "target\release\treeworld.exe") -ArgumentList "fly", "--w", "1600", "--h", "900" -WorkingDirectory (Get-Location) -PassThru
function Wait-Titles([int]$n) {      # the title changes or is rewritten every half second while frames are drawn
    $deadline = (Get-Date).AddSeconds(40); $k = 0
    while ($k -lt $n -and (Get-Date) -lt $deadline -and -not $p.HasExited) { $p.Refresh(); if ($p.MainWindowTitle -match "fps") { $k++ }; Start-Sleep -Milliseconds 100 }
    if ($k -lt $n) { throw "the window stopped drawing" }
}
function Save-Window([string]$file) {
    $r = New-Object W+R; [void][W]::GetWindowRect($p.MainWindowHandle, [ref]$r)
    $b = New-Object System.Drawing.Bitmap ($r.Rr - $r.L), ($r.B - $r.T)
    $g = [System.Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc()
    $ok = [W]::PrintWindow($p.MainWindowHandle, $dc, 2); $g.ReleaseHdc($dc); $b.Save((Join-Path (Get-Location) $file)); "$file $($b.Width)x$($b.Height) $ok"
}
try {
    Wait-Titles 10; Save-Window "out\bark\live1.png"
    [void][W]::MoveWindow($p.MainWindowHandle, 60, 60, 1100, 900, $true)
    Wait-Titles 10; Save-Window "out\bark\live2.png"
    $p.MainWindowTitle
} finally { if (-not $p.HasExited) { Stop-Process -Id $p.Id } else { "exited with $($p.ExitCode)" } }
