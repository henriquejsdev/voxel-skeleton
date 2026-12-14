# Captures a window by title substring to a PNG (dev utility, no assets).
# Usage: powershell -File tools/capture-window.ps1 -Title "Minecraft" -Out "$env:TEMP\opencode\mc.png"
param(
    [string]$Title = "Minecraft",
    [string]$Out = "$env:TEMP\opencode\shot.png",
    [int]$WaitSeconds = 0
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$deadline = (Get-Date).AddSeconds($WaitSeconds)
$proc = $null
while ($true) {
    $proc = Get-Process | Where-Object {
        $_.MainWindowTitle -and $_.MainWindowTitle -like "*$Title*"
    } | Select-Object -First 1
    if ($proc -or (Get-Date) -gt $deadline) { break }
    Start-Sleep -Seconds 2
}
if (-not $proc) {
    Write-Output "NO_WINDOW"
    exit 1
}

$wshell = New-Object -ComObject WScript.Shell
$wshell.AppActivate($proc.Id) | Out-Null
Start-Sleep -Milliseconds 500

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinCap {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
$h = $proc.MainWindowHandle
[WinCap]::ShowWindow($h, 9) | Out-Null
[WinCap]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 400
$rect = New-Object WinCap+RECT
[WinCap]::GetWindowRect($h, [ref]$rect) | Out-Null
$w = $rect.Right - $rect.Left
$hh = $rect.Bottom - $rect.Top
if ($w -le 0 -or $hh -le 0) {
    Write-Output "BAD_RECT ${w}x${hh}"
    exit 1
}
$bmp = New-Object System.Drawing.Bitmap $w, $hh
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size $w, $hh))
$g.Dispose()
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Output "$Out ($w x $hh) title=$($proc.MainWindowTitle)"
