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
        PROCESS_INFORMATION pi;
        string cmd = string.IsNullOrEmpty(args) ? '"' + exe + '"' : '"' + exe + "\" " + args;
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
        $ok = [Desk]::Launch($DESK, $exe, ($rest -join ' '))
        if (-not $ok) { throw "CreateProcess failed for $exe" }
        Write-Output "started on ${DESK}: $exe"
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
