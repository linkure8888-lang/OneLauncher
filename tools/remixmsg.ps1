param(
    [string]$Title,
    [Parameter(Mandatory = $true)][string]$Action,
    [int]$X = 0,
    [int]$Y = 0,
    [int]$Vk = 0,
    [long]$Hwnd = 0
)

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class FW {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")]
    public static extern uint MapVirtualKey(uint code, uint kind);
}
'@

$h = [IntPtr]::Zero
if ($Hwnd -gt 0) {
    $h = [IntPtr]$Hwnd
} else {
    $out = & (Join-Path $PSScriptRoot 'remixdesk.ps1') hwnd 2>$null | Select-Object -First 1
    if ($out -match '^(\d+)') { $h = [IntPtr][long]$Matches[1] }
}
if ($h -eq [IntPtr]::Zero) { throw 'no window on the hidden desk' }

switch ($Action) {
    'focus' {
        [FW]::PostMessage($h, 0x0006, [IntPtr]2, [IntPtr]::Zero) | Out-Null
        [FW]::PostMessage($h, 0x0007, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        Write-Output 'focus sent'
    }

    'enter' {
        [FW]::PostMessage($h, 0x0006, [IntPtr]2, [IntPtr]::Zero) | Out-Null
        [FW]::PostMessage($h, 0x0007, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
        $vk = 0x0D
        $scan = [FW]::MapVirtualKey($vk, 0)
        $lp = [IntPtr]((1 -shl 25) -bor ($scan -shl 16))
        [FW]::PostMessage($h, 0x0100, [IntPtr]$vk, $lp) | Out-Null
        Start-Sleep -Milliseconds 90
        [FW]::PostMessage($h, 0x0101, [IntPtr]$vk, [IntPtr]([Int64]$lp -bor (1 -shl 30) -bor (1 -shl 31))) | Out-Null
        Write-Output 'enter sent'
    }
    'key' {
        $scan = [FW]::MapVirtualKey([uint32]$Vk, 0)
        $lp = [IntPtr]((1 -shl 25) -bor ($scan -shl 16))
        [FW]::PostMessage($h, 0x0100, [IntPtr]$Vk, $lp) | Out-Null
        Start-Sleep -Milliseconds 90
        [FW]::PostMessage($h, 0x0101, [IntPtr]$Vk, [IntPtr]([Int64]$lp -bor (1 -shl 30) -bor (1 -shl 31))) | Out-Null
        Write-Output "key 0x{0:X} sent" -f $Vk
    }
    'click' {
        $lp = [IntPtr](($Y -shl 16) -bor ($X -band 0xFFFF))
        [FW]::PostMessage($h, 0x0020, [IntPtr]::Zero, $lp) | Out-Null
        Start-Sleep -Milliseconds 60
        [FW]::PostMessage($h, 0x0201, [IntPtr]1, $lp) | Out-Null
        Start-Sleep -Milliseconds 70
        [FW]::PostMessage($h, 0x0202, [IntPtr]::Zero, $lp) | Out-Null
        Write-Output "click sent ${X},${Y}"
    }
}
