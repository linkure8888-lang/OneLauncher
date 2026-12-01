# RemixClient dev helper: capture the screen or a specific window to a PNG
# so the agent can inspect UI/HUD during design iteration.
#
# Usage:
#   powershell -NoProfile -File tools/remix-shot.ps1                    # whole screen -> %TEMP%\oc9\shots\last.png
#   powershell -NoProfile -File tools/remix-shot.ps1 -Window Minecraft  # window whose title contains "Minecraft"
#   powershell -NoProfile -File tools/remix-shot.ps1 -Out C:\path\a.png # custom output path
param(
    [string]$Out = "",
    [string]$Window = ""
)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

if (-not $Out) {
    $dir = Join-Path $env:TEMP "oc9\shots"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $Out = Join-Path $dir "last.png"
}

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32Rect {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

function Capture-Rect([System.Drawing.Rectangle]$r, [string]$path) {
    $bmp = New-Object System.Drawing.Bitmap $r.Width, $r.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($r.X, $r.Y, 0, 0, $bmp.Size)
    $g.Dispose()
    $bmp.Save($path)
    $bmp.Dispose()
    Write-Output "saved: $path ($($r.Width)x$($r.Height))"
}

if ($Window) {
    $proc = Get-Process | Where-Object { $_.MainWindowTitle -like "*$Window*" -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if (-not $proc) { Write-Output "window not found: $Window"; exit 1 }
    [Win32Rect]::SetForegroundWindow($proc.MainWindowHandle) | Out-Null
    Start-Sleep -Milliseconds 400
    $rect = New-Object Win32Rect+RECT
    [Win32Rect]::GetWindowRect($proc.MainWindowHandle, [ref]$rect) | Out-Null
    $r = New-Object System.Drawing.Rectangle $rect.Left, $rect.Top, ($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top)
    Capture-Rect $r $Out
} else {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $r = New-Object System.Drawing.Rectangle $b.X, $b.Y, $b.Width, $b.Height
    Capture-Rect $r $Out
}
