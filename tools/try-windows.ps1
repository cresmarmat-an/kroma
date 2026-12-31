<#
    Opens the counter and the reading ruler over it, and tries on a real screen what only a system
    can do with windows: show what is behind them, let clicks through, stay on top, stay out of the
    way of the keyboard, and follow the mouse. It fails with the first thing that doesn't work.
#>
param(
    [Parameter(Mandatory)] [string] $From,
    [Parameter(Mandatory)] [string] $Into
)

$ErrorActionPreference = 'Stop'
$secondsToOpen = 6
$millisecondsToReact = 700
# How far a color on the screen may be off, for the rounding of different GPUs.
$tolerance = 6

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class Desk {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }

    delegate bool Each(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr window, int index);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool SetWindowPos(
        IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();

    public static string TitleOf(IntPtr window) {
        var text = new StringBuilder(200);
        GetWindowText(window, text, text.Capacity);
        return text.ToString();
    }

    public static IntPtr Find(string title) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, data) => {
            if (TitleOf(window) == title && IsWindowVisible(window)) { found = window; }
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }

    public static Rect PlaceOf(IntPtr window) {
        Rect rect;
        GetWindowRect(window, out rect);
        return rect;
    }

    public static void Move(IntPtr window, int x, int y) {
        // Its size and its place among the others stay.
        SetWindowPos(window, IntPtr.Zero, x, y, 0, 0, 0x0001 | 0x0004 | 0x0010);
    }

    public static void Press() { mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero); }
    public static void Release() { mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero); }
}
'@
[Desk]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force $Into | Out-Null
$into = Resolve-Path $Into

function Save-Screen([string] $name) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    $canvas = [System.Drawing.Graphics]::FromImage($picture)
    $canvas.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $canvas.Dispose()
    $picture.Save((Join-Path $into "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $picture
}

function Test-Color($picture, [int] $x, [int] $y, [int[]] $wanted, [string] $what) {
    $pixel = $picture.GetPixel($x, $y)
    $found = @($pixel.R, $pixel.G, $pixel.B)
    $isOff = (0..2 | Where-Object { [math]::Abs($found[$_] - $wanted[$_]) -gt $tolerance }).Count
    if ($isOff -gt 0) { throw "$what is ($found) at $x, $y and not ($wanted)" }
    Write-Output "${what}: ($found), as it should be"
}

function Confirm-That([bool] $isSo, [string] $what) {
    if (-not $isSo) { throw "Not so: $what" }
    Write-Output "Yes: $what"
}

function Wait-Moment { Start-Sleep -Milliseconds $millisecondsToReact }

# What lies below a shade of the ruler, or below its film.
function Get-Mixed([int[]] $below, [int[]] $above, [double] $share) {
    0..2 | ForEach-Object { [int]($below[$_] * (1 - $share) + $above[$_] * $share) }
}

$counterErrors = Join-Path $into 'try-counter.txt'
$rulerErrors = Join-Path $into 'try-ruler.txt'
$env:KROMA_LOG = '1'
$counter = Start-Process (Join-Path $From 'counter.exe') -PassThru -RedirectStandardError $counterErrors
$ruler = $null
try {
    Start-Sleep $secondsToOpen
    $below = [Desk]::Find('Counter')
    Confirm-That ($below -ne [IntPtr]::Zero) 'the counter is open'
    [Desk]::Move($below, 300, 150)

    $ruler = Start-Process (Join-Path $From 'ruler.exe') -PassThru -RedirectStandardError $rulerErrors
    Start-Sleep $secondsToOpen
    Get-Content $rulerErrors | Select-Object -First 6
    $settings = [Desk]::Find('Reading ruler')
    $layer = [Desk]::Find('Reading ruler, the layer')
    $grip = [Desk]::Find('Reading ruler, the grip')
    Confirm-That ($settings -ne [IntPtr]::Zero) 'the settings are open'
    Confirm-That ($layer -ne [IntPtr]::Zero) 'the layer is open'
    Confirm-That ($grip -ne [IntPtr]::Zero) 'the grip is open'
    [Desk]::Move($settings, 560, 420)
    Wait-Moment

    $front = [Desk]::TitleOf([Desk]::GetForegroundWindow())
    Write-Output "The keyboard is in '$front'"
    Confirm-That ($front -notin 'Reading ruler, the layer', 'Reading ruler, the grip') `
        'the layer and the grip left the keyboard alone'
    $extended = -20
    $topmost = 0x8
    foreach ($window in $layer, $grip) {
        $style = [Desk]::GetWindowLong($window, $extended)
        Confirm-That (($style -band $topmost) -ne 0) "'$([Desk]::TitleOf($window))' stays on top"
    }

    # The background of the counter, seen through the shade and through the lemon film.
    $plain = @(0xF2, 0xF3, 0xF3)
    $shade = Get-Mixed $plain @(0x1D, 0x1B, 0x17) 0.6
    $film = Get-Mixed $plain @(0xF7, 0xDC, 0x4B) 0.24
    $place = [Desk]::PlaceOf($below)
    $gripPlace = [Desk]::PlaceOf($grip)
    $line = $gripPlace.Top + 56
    $picture = Save-Screen 'try-1-open'
    Test-Color $picture ($place.Left + 450) ($line + 10) $film 'The counter through the film'
    Test-Color $picture ($place.Left + 450) ($line + 90) $shade 'The counter through the shade'
    $picture.Dispose()

    # A click on the counter's button goes through the layer.
    $button = @(($place.Left + 60), ($place.Top + 118))
    [Desk]::SetCursorPos($button[0], $button[1]) | Out-Null
    Wait-Moment
    [Desk]::Press(); [Desk]::Release()
    Wait-Moment
    $front = [Desk]::TitleOf([Desk]::GetForegroundWindow())
    Confirm-That ($front -eq 'Counter') "a click went through the layer to the counter ('$front' has the keyboard)"
    Confirm-That ([Desk]::IsWindowVisible($layer)) 'the layer still shows'

    # The grip takes clicks on its wood, and none beside it.
    [Desk]::SetCursorPos($gripPlace.Left + 58, $gripPlace.Top + 56) | Out-Null
    Wait-Moment
    $front = [Desk]::TitleOf([Desk]::GetForegroundWindow())
    Confirm-That ($front -eq 'Counter') 'a mouse over the grip leaves the keyboard alone'
    [Desk]::Press()
    foreach ($step in 1..10) {
        [Desk]::SetCursorPos($gripPlace.Left + 58, $gripPlace.Top + 56 + $step * 12) | Out-Null
        Start-Sleep -Milliseconds 40
    }
    $picture = Save-Screen 'try-2-dragging'
    $picture.Dispose()
    [Desk]::Release()
    Wait-Moment
    $moved = [Desk]::PlaceOf($grip).Top - $gripPlace.Top
    Confirm-That ($moved -gt 60) "the grip followed the mouse by $moved pixels"
    $line += $moved
    $picture = Save-Screen 'try-3-dragged'
    Test-Color $picture ($place.Left + 450) ($line + 10) $film 'The counter through the film, farther down'
    $picture.Dispose()

    # A click on the wood puts the layer away.
    $gripPlace = [Desk]::PlaceOf($grip)
    [Desk]::SetCursorPos($gripPlace.Left + 60, $gripPlace.Top + 58) | Out-Null
    Wait-Moment
    [Desk]::Press(); [Desk]::Release()
    Wait-Moment
    Confirm-That ([Desk]::Find('Reading ruler, the layer') -eq [IntPtr]::Zero) 'a click on the grip put the layer away'
    $picture = Save-Screen 'try-4-aside'
    Test-Color $picture ($place.Left + 450) ($line + 10) $plain 'The counter without the ruler'
    $picture.Dispose()

    # Beside the wood, the window of the grip lets a click through to the counter below it.
    [Desk]::Move($below, $gripPlace.Left - 100, $gripPlace.Top - 60)
    [Desk]::SetForegroundWindow($settings) | Out-Null
    [Desk]::SetCursorPos($gripPlace.Left + 8, $gripPlace.Top + 110) | Out-Null
    Wait-Moment
    [Desk]::Press(); [Desk]::Release()
    Wait-Moment
    $front = [Desk]::TitleOf([Desk]::GetForegroundWindow())
    $picture = Save-Screen 'try-5-beside'
    $picture.Dispose()
    Confirm-That ($front -eq 'Counter') "a click beside the wood went to what is behind ('$front' has the keyboard)"
    Confirm-That (-not $ruler.HasExited -and -not $counter.HasExited) 'both programs still run'
}
catch {
    (Save-Screen 'try-failed').Dispose()
    Get-Content $rulerErrors -ErrorAction SilentlyContinue | Select-Object -Last 20
    throw
}
finally {
    foreach ($program in $ruler, $counter) {
        if ($program -and -not $program.HasExited) { Stop-Process $program }
    }
}
