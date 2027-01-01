<#
    Presses keys on a real screen, with an American and a German keyboard layout, and looks at what
    the app hears. On the German one, Ctrl and Alt write an @ with Q, and nothing with S.
#>
param([Parameter(Mandatory)] [string] $From)

$ErrorActionPreference = 'Stop'
$secondsToOpen = 6
$millisecondsToReact = 400

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class Keyboard {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr FindWindow(string kind, string title);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr LoadKeyboardLayout(string name, uint flags);
    [DllImport("user32.dll")]
    static extern bool PostMessage(IntPtr window, uint message, IntPtr first, IntPtr second);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint key, uint kind);
    [DllImport("user32.dll")]
    static extern void keybd_event(byte key, byte place, uint flags, UIntPtr extra);

    const uint EXTENDED = 1, RELEASED = 2, CHANGE_LAYOUT = 0x50;

    public static IntPtr Find(string title) { return FindWindow(null, title); }

    public static void UseLayout(IntPtr window, string name) {
        PostMessage(window, CHANGE_LAYOUT, IntPtr.Zero, LoadKeyboardLayout(name, 0));
    }

    static void Send(byte key, uint flags) {
        bool isFarAway = key == 0xA5 || (key >= 0x25 && key <= 0x28);
        keybd_event(key, (byte)MapVirtualKey(key, 0), flags | (isFarAway ? EXTENDED : 0), UIntPtr.Zero);
    }

    public static void Press(byte[] keys) {
        foreach (byte key in keys) { Send(key, 0); }
        Array.Reverse(keys);
        foreach (byte key in keys) { Send(key, RELEASED); }
    }
}
'@

$ctrl, $shift, $alt, $rightAlt, $tab, $up = 0xA2, 0xA0, 0xA4, 0xA5, 0x09, 0x26
$q, $s, $v = 0x51, 0x53, 0x56
$american, $german = '00000409', '00000407'

$heard = Join-Path ([System.IO.Path]::GetTempPath()) 'kroma-keys.txt'
$program = Start-Process (Join-Path $From 'kroma-keys.exe') -PassThru -RedirectStandardOutput $heard

function Confirm-Keys([int[]] $keys, [string] $line) {
    $before = @(Get-Content $heard).Count
    [Keyboard]::Press([byte[]] $keys)
    Start-Sleep -Milliseconds $millisecondsToReact
    $new = @(Get-Content $heard) | Select-Object -Skip $before
    if (($new -join ' / ') -ne $line) { throw "Not so: '$line'. The app heard '$($new -join ' / ')'" }
    Write-Output "Yes: '$line'"
}

try {
    Start-Sleep $secondsToOpen
    $window = [Keyboard]::Find('Kroma keys')
    if ($window -eq [IntPtr]::Zero) { throw 'The window is not open' }
    [Keyboard]::SetForegroundWindow($window) | Out-Null
    Start-Sleep -Milliseconds $millisecondsToReact
    if ([Keyboard]::GetForegroundWindow() -ne $window) { throw 'The window has no keyboard' }
    [Keyboard]::Press([byte[]] @($tab))
    Start-Sleep -Milliseconds $millisecondsToReact

    Write-Output 'With an American keyboard'
    [Keyboard]::UseLayout($window, $american)
    Start-Sleep -Milliseconds $millisecondsToReact
    Confirm-Keys @($ctrl, $alt, $s) 'keys: Ctrl+Alt+S'
    Confirm-Keys @($ctrl, $alt, $q) 'keys: Ctrl+Alt+Q'
    Confirm-Keys @($ctrl, $alt, $up) 'keys: Ctrl+Alt+Up'
    Confirm-Keys @($ctrl, $shift, $v) 'keys: Ctrl+Shift+V'
    Confirm-Keys @(, $s) 'words: s'

    Write-Output 'With a German keyboard'
    [Keyboard]::UseLayout($window, $german)
    Start-Sleep -Milliseconds $millisecondsToReact
    Confirm-Keys @($ctrl, $alt, $s) 'keys: Ctrl+Alt+S'
    Confirm-Keys @($ctrl, $alt, $up) 'keys: Ctrl+Alt+Up'
    Confirm-Keys @($ctrl, $alt, $q) 'words: s@'
    Confirm-Keys @($rightAlt, $q) 'words: s@@'
}
finally {
    Write-Output 'Everything the app heard:'
    Get-Content $heard
    if (-not $program.HasExited) { Stop-Process $program }
}
