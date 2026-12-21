# Opens the live window, reads the fps from its title ten times once it is running, and closes that same window again.
param([string]$Exe = "target\release\treeworld.exe", [int]$Samples = 10)
$p = Start-Process -FilePath (Resolve-Path $Exe) -ArgumentList "fly", "--w", "1600", "--h", "900" -WorkingDirectory (Get-Location) -PassThru -WindowStyle Normal
try {
    $fps = @(); $seen = ""; $deadline = (Get-Date).AddSeconds(60)
    while ($fps.Count -lt $Samples + 2 -and (Get-Date) -lt $deadline -and -not $p.HasExited) {
        Start-Sleep -Milliseconds 100
        $p.Refresh(); $t = $p.MainWindowTitle
        if ($t -ne $seen -and $t -match "(\d+) fps") { $fps += [int]$Matches[1]; $seen = $t }
        elseif ($t -match "(\d+) fps") { $script:same++; if ($script:same % 6 -eq 0) { $fps += [int]$Matches[1] } }
    }
    if ($p.HasExited) { "the window closed by itself, exit code $($p.ExitCode)" }
    "fps: " + (($fps | Select-Object -Skip 2) -join " ")
    $seen
} finally { if (-not $p.HasExited) { Stop-Process -Id $p.Id } }
