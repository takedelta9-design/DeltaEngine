# Opens the creator, drags sliders with mouse messages sent to that window alone, pictures it before and after (out\hum\live_*.png), closes it.
param([string]$exe = "target\release\treeworld.exe")
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
"@
[void][W]::SetProcessDPIAware()
$p = Start-Process -FilePath (Resolve-Path $exe) -ArgumentList "creator","--w","1600","--h","900" -WorkingDirectory (Get-Location) -PassThru
function Save-Window([string]$file) {
    $r = New-Object W+R; [void][W]::GetClientRect($p.MainWindowHandle, [ref]$r)
    $b = New-Object System.Drawing.Bitmap $r.Rr, $r.B
    $g = [System.Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc()
    [void][W]::PrintWindow($p.MainWindowHandle, $dc, 3); $g.ReleaseHdc($dc); $b.Save((Join-Path (Get-Location) $file)); "$file $($b.Width)x$($b.Height) dpi $([W]::GetDpiForWindow($p.MainWindowHandle))"
}
function Send([uint32]$m, [int]$w, [int]$x, [int]$y) { [void][W]::PostMessage($p.MainWindowHandle, $m, [IntPtr]$w, [IntPtr](($y -shl 16) -bor $x)); Start-Sleep -Milliseconds 60 }
function Drag($x0, $y, $x1) { Send 0x200 0 $x0 $y; Send 0x201 1 $x0 $y; for ($i = 1; $i -le 5; $i++) { Send 0x200 1 ([int]($x0 + ($x1 - $x0) * $i / 5)) $y }; Send 0x202 0 $x1 $y }
try {
    $end = (Get-Date).AddSeconds(30)
    $r = New-Object W+R
    do { Start-Sleep -Milliseconds 100; $p.Refresh(); if ($p.MainWindowTitle -eq "DELTAENGINE creator") { [void][W]::GetClientRect($p.MainWindowHandle, [ref]$r) } } while ($r.B -eq 0 -and (Get-Date) -lt $end)
    Start-Sleep 2; Save-Window "out\hum\live_1.png"
    Send 0x200 0 175 107; Send 0x201 1 175 107; Send 0x202 0 175 107     # mix parts: every part gets a shape of its own
    Start-Sleep -Milliseconds 700; Save-Window "out\hum\live_2.png"
    Drag 182 256 285     # weight up, with all those parts
    Start-Sleep -Milliseconds 700; Save-Window "out\hum\live_3.png"
} finally { if (-not $p.HasExited) { Stop-Process -Id $p.Id } else { "exited with $($p.ExitCode)" } }
