# RemixDesk - a hidden Windows desktop for autonomous testing.
# The launcher and the game run on a separate Win32 desktop (CreateDesktop),
# so windows never appear on the player's screen. The agent can screenshot,
# click and type there through this script while the player keeps working.
#
# Usage:
#   powershell -File remixdesk.ps1 start "C:\path\to\app.exe" [args...]  # launch on the hidden desk
#   powershell -File remixdesk.ps1 shot C:\path\shot.png                 # screenshot of the hidden desk
#   powershell -File remixdesk.ps1 shot <procName> C:\path\shot.png      # window shot by process name
#   powershell -File remixdesk.ps1 click <x> <y> [left|right|double]     # click on the hidden desk
#   powershell -File remixdesk.ps1 key <text>                            # type text there
#   powershell -File remixdesk.ps1 key <vk>                              # raw virtual key by number
#   powershell -File remixdesk.ps1 windows                               # visible windows on the desk
#   powershell -File remixdesk.ps1 kill                                  # close everything started there

param(
    [Parameter(Position = 0, Mandatory = $true)]
    [string]$Command,
    [Parameter(Position = 1, ValueFromRemainingArguments = $true)]
    [string[]]$Args
)

$code = @"
using System;
using System.Text;
using System.Linq;
using System.Runtime.InteropServices;

public static class Desk {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr devMode, uint flags, uint access, IntPtr attrs);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr OpenDesktop(string name, uint flags, bool inherit, uint access);

    [DllImport("user32.dll")]
    public static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);

    [DllImport("user32.dll")]
    public static extern bool CloseDesktop(IntPtr desk);

    [DllImport("user32.dll")]
    public static extern bool SetThreadDesktop(IntPtr desk);

    [DllImport("user32.dll")]
    public static extern IntPtr GetThreadDesktop(uint thread);

    [DllImport("user32.dll")]
    public static extern bool SwitchDesktop(IntPtr desk);

    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);

    [DllImport("user32.dll")]
    public static extern int GetSystemMetrics(int index);

    [DllImport("gdi32.dll", CharSet = CharSet.Unicode, EntryPoint = "CreateDCW")]
    public static extern IntPtr CreateDC(string driver, string device, string output, IntPtr data);

    [DllImport("gdi32.dll")]
    public static extern bool BitBlt(IntPtr dst, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint op);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool EnumDesktopWindows(IntPtr desk, EnumProc cb, IntPtr param);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr h);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr h, StringBuilder text, int max);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassName(IntPtr h, StringBuilder text, int max);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr h, out RECT r);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);

    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr h, uint msg, IntPtr wp, IntPtr lp);

    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr h, uint msg, int wp, int lp);

    [DllImport("user32.dll")]
    public static extern uint SendInput(uint count, INPUT[] inputs, int size);

    [DllImport("user32.dll")]
    public static extern uint MapVirtualKey(uint code, uint kind);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern bool CreateProcess(
        string app, string cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string dir,
        ref STARTUPINFO si, out PROCESS_INFORMATION pi);

    public delegate bool EnumProc(IntPtr h, IntPtr param);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int L, T, R, B; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct STARTUPINFO {
        public uint cb;
        public string reserved, desktop, title;
        public uint x, y, w, h;
        public uint colors, reserved2;
        public IntPtr reserved3;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct PROCESS_INFORMATION {
        public IntPtr hProcess, hThread;
        public uint pid, tid;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct INPUT {
        public uint type;
        public InputUnion u;
    }

    [StructLayout(LayoutKind.Explicit)]
    public struct InputUnion {
        [FieldOffset(0)] public KeyInput key;
        [FieldOffset(0)] public MouseInput mouse;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MouseInput {
        public int x, y;
        public uint data, flags, time;
        public IntPtr extra;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct KeyInput {
        public ushort vk, scan;
        public uint flags, time;
        public IntPtr extra;
    }

    public const uint MOUSEEVENTF_LEFTDOWN = 0x0002, MOUSEEVENTF_LEFTUP = 0x0004;
    public const uint MOUSEEVENTF_RIGHTDOWN = 0x0008, MOUSEEVENTF_RIGHTUP = 0x0010;
    public const uint MOUSEEVENTF_MOVE = 0x0001, MOUSEEVENTF_ABSOLUTE = 0x8000;
    public const uint KEYEVENTF_KEYUP = 0x0002, KEYEVENTF_UNICODE = 0x0004;
    public const uint INPUT_MOUSE = 0, INPUT_KEYBOARD = 1;
    public const uint DESKTOP_ALL = 0x01FF, GENERIC_ALL = 0x10000000;

    public static IntPtr MakeDesktop(string name) {
        return CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0, DESKTOP_ALL, IntPtr.Zero);
    }

    public static bool Launch(string desk, string exe, string args) {
        STARTUPINFO si = new STARTUPINFO();
        si.cb = (uint)Marshal.SizeOf(si);
        si.desktop = desk;
        // quote every token with spaces or the launcher splits cluster names
        var rest = "";
        if (!string.IsNullOrEmpty(args)) {
            var parts = args.Split('\n');
            for (int i = 0; i < parts.Length; i++) {
                var t = parts[i].Trim();
                if (t.Length == 0) continue;
                bool openQuote = t[0] == '"';
                if (t.Contains(' ') && !openQuote) t = '"' + t + '"';
                rest = rest.Length == 0 ? t : rest + " " + t;
            }
        }
        string cmd = rest.Length == 0 ? '"' + exe + '"' : '"' + exe + "\" " + rest;
        PROCESS_INFORMATION pi;
        return CreateProcess(null, cmd, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref si, out pi);
    }
}
"@

Add-Type -TypeDefinition $code -ErrorAction Stop | Out-Null
Add-Type -AssemblyName System.Drawing | Out-Null
Add-Type -AssemblyName System.Windows.Forms | Out-Null

$DESK = 'RemixDesk'

function Get-Desk {
    $h = [Desk]::OpenDesktop($DESK, 0, $false, [Desk]::DESKTOP_ALL)
    if ($h -eq [IntPtr]::Zero) {
        # CreateDesktop opens an existing desk as well as creating a new one
        $h = [Desk]::MakeDesktop($DESK)
    }
    if ($h -eq [IntPtr]::Zero) { throw "cannot open desktop $DESK" }
    return $h
}

function New-ThreadOnDesk {
    # returns the desktop handle with the current thread attached to it
    param($handle)
    [Desk]::SetThreadDesktop($handle) | Out-Null
    return $handle
}

switch ($Command) {
    'start' {
        $handle = [Desk]::MakeDesktop($DESK)
        if ($handle -eq [IntPtr]::Zero) { throw 'CreateDesktop failed' }
        $exe = $Args[0]
        $rest = @()
        if ($Args.Count -gt 1) { $rest = $Args[1..($Args.Count - 1)] }
        $ok = [Desk]::Launch($DESK, $exe, ($rest -join "`n"))
        if (-not $ok) { throw "CreateProcess failed for $exe" }
        Write-Output "started on ${DESK}: $exe"
    }

    'screen' {
        # full-screen BitBlt; only meaningful while the hidden desk is ACTIVE
        $handle = Get-Desk
        $old = [Desk]::SetThreadDesktop($handle)
        $w = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width
        $h2 = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
        $bmp = New-Object System.Drawing.Bitmap $w, $h2
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size)
        $bmp.Save($Args[0], [System.Drawing.Imaging.ImageFormat]::Png)
        $g.Dispose(); $bmp.Dispose()
        Write-Output "saved $($Args[0]) (${w}x${h2})"
    }

    'shot' {
        # BitBlt on an inactive desktop mirrors the visible screen (DWM only
        # composites the input desk), so the desk's windows are captured with
        # PrintWindow instead: it makes the window render itself on request
        if (-not $Args -or $Args.Count -eq 0) {
            $Args = @("$env:TEMP\oc9\shots")
        }
        $dir = Split-Path $Args[0]
        if (-not $dir) { $dir = $Args[0] }
        if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
        # the Win32 callback scriptblock cannot see $Args (it has its own),
        # so bind the target as a fixed name variable
        $shotDir = $dir
        $handle = Get-Desk
        Add-Type -AssemblyName System.Drawing | Out-Null
        $saved = 0
        $targets = if ($Args.Count -gt 1) { @($Args[0]) } else { @() }
        $byProcess = ($Args.Count -gt 1)
        $cb = [Desk+EnumProc]{
            param($h, $param)
            if ([Desk]::IsWindowVisible($h)) {
                $cls = New-Object System.Text.StringBuilder 256
                [Desk]::GetClassName($h, $cls, 256) | Out-Null
                $title = New-Object System.Text.StringBuilder 256
                [Desk]::GetWindowText($h, $title, 256) | Out-Null
                $r = New-Object Desk+RECT
                [Desk]::GetWindowRect($h, [ref]$r) | Out-Null
                $w = $r.R - $r.L; $ht = $r.B - $r.T
                if ($w -gt 0 -and $ht -gt 0) {
                    try {
                        $bmp = New-Object System.Drawing.Bitmap($w, $ht)
                        $g = [System.Drawing.Graphics]::FromImage($bmp)
                        $g.Clear([System.Drawing.Color]::Magenta)
                        $ok = [Desk]::PrintWindow($h, $g.GetHdc(), 2)
                        $g.ReleaseHdc(); $g.Dispose()
                        if ($ok) {
                            $path = Join-Path $shotDir ("win_{0}.png" -f $h.ToInt64())
                            $bmp.Save($path)
                            Write-Host ("saved {0} ({1}x{2}) [{3}]" -f $path, $w, $ht, $title.ToString())
                            $saved++
                        }
                        $bmp.Dispose()
                    } catch { Write-Host ("shot error: {0}" -f $_.Exception.Message) }
                }
            }
            return $true
        }
        [Desk]::EnumDesktopWindows($handle, $cb, [IntPtr]::Zero) | Out-Null
        if ($saved -eq 0) { Write-Output 'no capturable windows on the hidden desk' }
    }

    'msgkey' {
        # keyboard via the window message queue: works on inactive-desktop
        # windows where SendInput cannot reach
        $h = [Desk]::FindWindowEx([IntPtr]::Zero, [IntPtr]::Zero, $null, $Args[0])
        if ($h -eq [IntPtr]::Zero) { throw "window not found: $($Args[0])" }
        $vk = if ($Args[1] -match '^0x') { [Convert]::ToInt32($Args[1], 16) } else { [int]$Args[1] }
        $scan = [Desk]::MapVirtualKey([uint32]$vk, 0)
        $lp = (1 -shl 25) -bor ($scan -shl 16)
        [Desk]::PostMessage($h, 0x0100, [IntPtr]$vk, [IntPtr]$lp) | Out-Null
        Start-Sleep -Milliseconds 80
        [Desk]::PostMessage($h, 0x0101, [IntPtr]$vk, [IntPtr]($lp -bor (1 -shl 30) -bor (1 -shl 31))) | Out-Null
        Write-Output "msgkey vk=0x{0:X} -> {1}" -f $vk, $Args[0]
    }

    'msgclick' {
        # mouse click via the window message queue at window-relative coords
        $h = [Desk]::FindWindowEx([IntPtr]::Zero, [IntPtr]::Zero, $null, $Args[0])
        if ($h -eq [IntPtr]::Zero) { throw "window not found: $($Args[0])" }
        $x = [int]$Args[1]; $y = [int]$Args[2]
        $lp = [IntPtr](($y -shl 16) -bor ($x -band 0xFFFF))
        [Desk]::PostMessage($h, 0x0200, [IntPtr]::Zero, $lp) | Out-Null
        Start-Sleep -Milliseconds 60
        [Desk]::PostMessage($h, 0x0201, [IntPtr]1, $lp) | Out-Null
        Start-Sleep -Milliseconds 60
        [Desk]::PostMessage($h, 0x0202, [IntPtr]::Zero, $lp) | Out-Null
        Write-Output "msgclick ${x},${y} -> $($Args[0])"
    }

    'switch' {
        # DANGEROUS: shows the hidden desk on the user's monitor. Locked behind
        # an explicit opt-in so an agent can never flash the screen by accident.
        if ($env:REMIXDESK_ALLOW_SWITCH -ne '1') {
            throw 'switch is locked: it flashes the user screen. Set REMIXDESK_ALLOW_SWITCH=1 only when the user explicitly agreed.'
        }
        # make the hidden desk the ACTIVE one: the screen will show it until
        # 'switchback'. SendInput lands only in the active input desk.
        $script:prev = [Desk]::OpenInputDesktop(0, $false, [Desk]::DESKTOP_ALL)
        if ($script:prev -ne [IntPtr]::Zero) {
            # remember which desk to return to
            $sb = New-Object System.Text.StringBuilder 256
            $null = $sb
            Set-Content -Path "$env:TEMP\oc9_prev_desk.txt" -Value 'default'
        }
        $handle = Get-Desk
        [Desk]::SwitchDesktop($handle) | Out-Null
        Write-Output 'hidden desk is now ACTIVE - send switchback to return'
    }

    'switchback' {
        if ($env:REMIXDESK_ALLOW_SWITCH -ne '1') {
            throw 'switchback is locked together with switch (REMIXDESK_ALLOW_SWITCH=1 to enable).'
        }
        # returning to the desktop the player saw before the switch: the only
        # safe target is the input desktop that was active before 'switch'
        $handle = [Desk]::OpenInputDesktop(0, $false, [Desk]::DESKTOP_ALL)
        # after the switch the input desktop IS RemixDesk, so reopen the
        # original by name recorded at switch time
        $prev = 'Default'
        try { $prev = (Get-Content "$env:TEMP\oc9_prev_desk.txt" -ErrorAction Stop | Select-Object -First 1) } catch { }
        $h = [Desk]::OpenDesktop($prev, 0, $false, [Desk]::DESKTOP_ALL)
        if ($h -eq [IntPtr]::Zero -or $prev -eq 'default') {
            # the default interactive desk is always named 'Default'
            $h = [Desk]::OpenDesktop('Default', 0, $false, [Desk]::DESKTOP_ALL)
        }
        if ($h -ne [IntPtr]::Zero) {
            [Desk]::SwitchDesktop($h) | Out-Null
            Write-Output "switched back to $prev"
        } else {
            throw 'cannot switch back'
        }
    }

    'showtitle' {
        # restore+focus the window whose title contains the substring
        $handle = Get-Desk
        $script:needle = $Args[0]
        $script:found = [IntPtr]::Zero
        $cb = [Desk+EnumProc]{
            param($h, $param)
            if ([Desk]::IsWindowVisible($h)) {
                $sb = New-Object System.Text.StringBuilder 256
                [Desk]::GetWindowText($h, $sb, 256) | Out-Null
                if ($sb.ToString() -like "*$script:needle*") { $script:found = $h; return $false }
            }
            return $true
        }
        [Desk]::EnumDesktopWindows($handle, $cb, [IntPtr]::Zero) | Out-Null
        if ($script:found -ne [IntPtr]::Zero) {
            Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class SW2 { [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern IntPtr SetFocus(IntPtr h); [DllImport("user32.dll")] public static extern IntPtr SetActiveWindow(IntPtr h); }' -ErrorAction SilentlyContinue | Out-Null
            [SW2]::ShowWindow($script:found, 9) | Out-Null
            [SW2]::SetActiveWindow($script:found) | Out-Null
            [SW2]::SetForegroundWindow($script:found) | Out-Null
            [SW2]::SetFocus($script:found) | Out-Null
            Write-Output "restored $($script:found.ToInt64())"
        } else {
            Write-Output "not found: $needle"
        }
    }

    'scroll' {
        # vertical wheel over a window on the hidden desk; PostMessage-based
        $h = [IntPtr][long]$Args[0]
        $amount = if ($Args.Count -gt 1) { [int]$Args[1] } else { -400 }
        $pos = [IntPtr]((400 -shl 16) -bor (600 -band 0xFFFF))
        for ($i = 0; $i -lt [Math]::Abs([int]($amount / 120)); $i++) {
            $delta = if ($amount -lt 0) { -120 } else { 120 }
            [Desk]::PostMessage($h, 0x020A, [IntPtr]($delta -shl 16), $pos) | Out-Null
            Start-Sleep -Milliseconds 60
        }
        Write-Output 'scrolled'
    }

    'tall' {
        # grow the window beyond the screen so PrintWindow captures all content
        $h = [IntPtr][long]$Args[0]
        $hgt = if ($Args.Count -gt 1) { [int]$Args[1] } else { 2400 }
        Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class WP { [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hgt, uint flags); }' -ErrorAction SilentlyContinue | Out-Null
        [WP]::SetWindowPos($h, [IntPtr]::Zero, 0, 0, 1200, $hgt, 0x0002 -bor 0x0004) | Out-Null
        Write-Output "resized to 1200x$hgt"
    }

    'show' {
        # SW_RESTORE = 9 for a window on the hidden desk by handle
        $h = [IntPtr][long]$Args[0]
        Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class SW { [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetFocus(IntPtr h); }' -ErrorAction SilentlyContinue | Out-Null
        [SW]::ShowWindow($h, 9) | Out-Null
        [SW]::SetForegroundWindow($h) | Out-Null
        [SW]::SetFocus($h) | Out-Null
        Write-Output 'restored+foreground'
    }

    'hwnd' {
        # prints the handle of the largest visible window on the hidden desk
        $handle = Get-Desk
        $best = [IntPtr]::Zero
        $bestArea = 0
        $bestTitle = ''
        $cb = [Desk+EnumProc]{
            param($h, $param)
            if ([Desk]::IsWindowVisible($h)) {
                $r = New-Object Desk+RECT
                [Desk]::GetWindowRect($h, [ref]$r) | Out-Null
                $area = ($r.R - $r.L) * ($r.B - $r.T)
                if ($area -gt $script:bestArea) {
                    $sb = New-Object System.Text.StringBuilder 256
                    [Desk]::GetWindowText($h, $sb, 256) | Out-Null
                    $script:bestArea = $area
                    $script:best = $h
                    $script:bestTitle = $sb.ToString()
                }
            }
            return $true
        }
        [Desk]::EnumDesktopWindows($handle, $cb, [IntPtr]::Zero) | Out-Null
        if ($script:best -ne [IntPtr]::Zero) {
            Write-Output "$($script:best.ToInt64()) [$($script:bestTitle)]"
        } else {
            Write-Output 'none'
        }
    }

    'windows' {
        $handle = Get-Desk
        $found = @()
        $cb = [Desk+EnumProc]{
            param($h, $param)
            if ([Desk]::IsWindowVisible($h)) {
                $sb = New-Object System.Text.StringBuilder 256
                [Desk]::GetWindowText($h, $sb, 256) | Out-Null
                $cls = New-Object System.Text.StringBuilder 256
                [Desk]::GetClassName($h, $cls, 256) | Out-Null
                $r = New-Object Desk+RECT
                [Desk]::GetWindowRect($h, [ref]$r) | Out-Null
                Write-Host ("{0} [{1}] ({2},{3}) {4}x{5}" -f $sb.ToString(), $cls.ToString(), $r.L, $r.T, ($r.R - $r.L), ($r.B - $r.T))
            }
            return $true
        }
        [Desk]::EnumDesktopWindows($handle, $cb, [IntPtr]::Zero) | Out-Null
    }

    'click' {
        $handle = Get-Desk
        New-ThreadOnDesk $handle | Out-Null
        $x = [int]$Args[0]; $y = [int]$Args[1]
        $kind = if ($Args.Count -gt 2) { $Args[2] } else { 'left' }
        # absolute coordinates in 0..65535 space
        $w = [Desk]::GetSystemMetrics(0)
        $ht = [Desk]::GetSystemMetrics(1)
        $ax = [int]([double]$x * 65535 / ($w - 1))
        $ay = [int]([double]$y * 65535 / ($ht - 1))
        $move = New-Object Desk+INPUT
        $move.type = [Desk]::INPUT_MOUSE
        $move.u.mouse.flags = [Desk]::MOUSEEVENTF_MOVE -bor [Desk]::MOUSEEVENTF_ABSOLUTE
        $move.u.mouse.x = $ax; $move.u.mouse.y = $ay
        $down = New-Object Desk+INPUT
        $down.type = [Desk]::INPUT_MOUSE
        $up = New-Object Desk+INPUT
        $up.type = [Desk]::INPUT_MOUSE
        if ($kind -eq 'right') {
            $down.u.mouse.flags = [Desk]::MOUSEEVENTF_RIGHTDOWN
            $up.u.mouse.flags = [Desk]::MOUSEEVENTF_RIGHTUP
        } else {
            $down.u.mouse.flags = [Desk]::MOUSEEVENTF_LEFTDOWN
            $up.u.mouse.flags = [Desk]::MOUSEEVENTF_LEFTUP
        }
        [Desk]::SendInput(1, @($move), [Runtime.InteropServices.Marshal]::SizeOf([type][Desk+INPUT])) | Out-Null
        Start-Sleep -Milliseconds 80
        [Desk]::SendInput(1, @($down), [Runtime.InteropServices.Marshal]::SizeOf([type][Desk+INPUT])) | Out-Null
        Start-Sleep -Milliseconds 60
        [Desk]::SendInput(1, @($up), [Runtime.InteropServices.Marshal]::SizeOf([type][Desk+INPUT])) | Out-Null
        Write-Output "clicked $kind at ${x},${y}"
    }

    'key' {
        $handle = Get-Desk
        New-ThreadOnDesk $handle | Out-Null
        foreach ($text in $Args) {
            foreach ($ch in $text.ToCharArray()) {
                $down = New-Object Desk+INPUT
                $down.type = [Desk]::INPUT_KEYBOARD
                $down.u.key.vk = $ch
                $down.u.key.scan = $ch
                $down.u.key.flags = [Desk]::KEYEVENTF_UNICODE
                $up = New-Object Desk+INPUT
                $up.type = [Desk]::INPUT_KEYBOARD
                $up.u.key.vk = $ch
                $up.u.key.scan = $ch
                $up.u.key.flags = [Desk]::KEYEVENTF_UNICODE -bor [Desk]::KEYEVENTF_KEYUP
                $size = [Runtime.InteropServices.Marshal]::SizeOf([type][Desk+INPUT])
                [Desk]::SendInput(1, @($down), $size) | Out-Null
                [Desk]::SendInput(1, @($up), $size) | Out-Null
            }
        }
        Write-Output "typed: $($Args -join ' ')"
    }

    'kill' {
        $handle = Get-Desk
        $cb = [Desk+EnumProc]{
            param($h, $param)
            if ([Desk]::IsWindowVisible($h)) {
                $sb = New-Object System.Text.StringBuilder 256
                [Desk]::GetWindowText($h, $sb, 256) | Out-Null
                Write-Host ("closing: {0}" -f $sb.ToString())
                # WM_CLOSE = 0x0010
                [Desk]::PostMessage($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
            }
            return $true
        }
        [Desk]::EnumDesktopWindows($handle, $cb, [IntPtr]::Zero) | Out-Null
        Write-Output 'kill sent'
    }

    default {
        Write-Output "unknown command: $Command"
        Write-Output 'use: start | shot | windows | click | key | kill'
    }
}
