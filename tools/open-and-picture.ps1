<#
    Opens each program and takes a picture of the screen. It fails when a program closed by itself,
    or when the color that only its own drawing has is missing from the picture. It also writes
    down the memory and processor time each one used.
#>
param(
    # The name of each program and a color it must show, as in @{ looks = 'FFC857' }.
    [Parameter(Mandatory)] [hashtable] $Programs,
    [Parameter(Mandatory)] [string] $From,
    [Parameter(Mandatory)] [string] $Into
)

$ErrorActionPreference = 'Stop'
$secondsToOpen = 5
$secondsAtRest = 10
# Every fourth pixel in both directions is looked at, and this many must have the color.
$pixelStep = 4
$leastPixels = 100

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Into | Out-Null

# Saves a picture of the screen and counts how many of the pixels looked at have a color.
function Save-Screen([string] $path, [int] $color) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    $canvas = [System.Drawing.Graphics]::FromImage($picture)
    try {
        $canvas.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $picture.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
        $found = 0
        for ($y = 0; $y -lt $bounds.Height; $y += $pixelStep) {
            for ($x = 0; $x -lt $bounds.Width; $x += $pixelStep) {
                if (($picture.GetPixel($x, $y).ToArgb() -band 0xFFFFFF) -eq $color) { $found++ }
            }
        }
        $found
    }
    finally {
        $canvas.Dispose()
        $picture.Dispose()
    }
}

foreach ($name in $Programs.Keys) {
    $errors = Join-Path $Into "$name.txt"
    $program = Start-Process (Join-Path $From "$name.exe") -PassThru -RedirectStandardError $errors
    Start-Sleep $secondsToOpen
    $color = [Convert]::ToInt32($Programs[$name], 16)
    $found = Save-Screen (Join-Path (Resolve-Path $Into) "$name.png") $color
    $program.Refresh()
    if ($program.HasExited) {
        Get-Content $errors
        throw "$name closed by itself with code $($program.ExitCode)"
    }
    if ($found -lt $leastPixels) {
        throw "$name shows #$($Programs[$name]) in only $found of the pixels looked at"
    }
    $before = $program.TotalProcessorTime
    Start-Sleep $secondsAtRest
    $program.Refresh()
    $busy = ($program.TotalProcessorTime - $before).TotalMilliseconds
    $memory = [math]::Round($program.PrivateMemorySize64 / 1MB)
    Write-Output "${name}: drew its colors, $memory MB of its own memory, $busy ms of processor time in $secondsAtRest s at rest"
    Stop-Process $program
}
