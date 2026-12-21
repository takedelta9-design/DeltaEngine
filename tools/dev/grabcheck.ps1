# Opens the creator, grabs the body with messages sent to its own window (the real mouse is not touched), closes it and shows what it said.
param($exe = "target\check\release\treeworld.exe")
Add-Type 'using System;using System.Runtime.InteropServices;public class W{[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]public static extern bool GetClientRect(IntPtr h,out R r);public struct R{public int l,t,r,b;}}'
$log = "out\hum\live.txt"
$p = Start-Process $exe -ArgumentList "creator --w 1600 --h 900" -RedirectStandardOutput $log -PassThru -WindowStyle Normal
for ($i = 0; $i -lt 100 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 100; $p.Refresh() }
$h = $p.MainWindowHandle
for ($i = 0; $i -lt 100 -and -not $p.Responding; $i++) { Start-Sleep -Milliseconds 100; $p.Refresh() }
Start-Sleep -Milliseconds 800
$r = New-Object W+R; [void][W]::GetClientRect($h, [ref]$r)
function At($x, $y) { [IntPtr](([int]($y * $r.b) -shl 16) -bor [int]($x * $r.r)) }
function Send-Pull($x, $y, $dx, $dy) {
    [void][W]::PostMessage($h, 0x200, [IntPtr]0, (At $x $y)); Start-Sleep -Milliseconds 150
    [void][W]::PostMessage($h, 0x201, [IntPtr]1, (At $x $y))
    for ($k = 1; $k -le 12; $k++) { [void][W]::PostMessage($h, 0x200, [IntPtr]1, (At ($x + $dx * $k / 12) ($y + $dy * $k / 12))); Start-Sleep -Milliseconds 30 }
    Start-Sleep -Milliseconds 300
    [void][W]::PostMessage($h, 0x202, [IntPtr]0, (At ($x + $dx) ($y + $dy))); Start-Sleep -Milliseconds 150
}
Send-Pull 0.605 0.48 0.01 0     # the middle of the body, sideways
Send-Pull 0.605 0.24 0 0.006    # the face, down
[void][W]::PostMessage($h, 0x100, [IntPtr]0x43, [IntPtr]0x2E0001)   # C: film by itself
Start-Sleep -Milliseconds 2500
$p.Refresh(); "alive: $(-not $p.HasExited), answering: $($p.Responding)"
if (-not $p.HasExited) { Stop-Process -Id $p.Id }
Get-Content $log
