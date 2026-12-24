<#
    Opens each program, takes a picture of the screen, and fails when one closed by itself.
    It also writes down the memory and processor time each one used.
#>
param(
    [Parameter(Mandatory)] [string[]] $Programs,
    [Parameter(Mandatory)] [string] $From,
    [Parameter(Mandatory)] [string] $Into
)

$ErrorActionPreference = 'Stop'
$secondsToOpen = 5
$secondsAtRest = 10

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Into | Out-Null

function Save-Screen([string] $path) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    $canvas = [System.Drawing.Graphics]::FromImage($picture)
    try {
        $canvas.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $picture.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    }
    finally {
        $canvas.Dispose()
        $picture.Dispose()
    }
}

foreach ($name in $Programs) {
    $errors = Join-Path $Into "$name.txt"
    $program = Start-Process (Join-Path $From "$name.exe") -PassThru -RedirectStandardError $errors
    Start-Sleep $secondsToOpen
    Save-Screen (Join-Path (Resolve-Path $Into) "$name.png")
    $program.Refresh()
    if ($program.HasExited) {
        Get-Content $errors
        throw "$name closed by itself with code $($program.ExitCode)"
    }
    $before = $program.TotalProcessorTime
    Start-Sleep $secondsAtRest
    $program.Refresh()
    $busy = ($program.TotalProcessorTime - $before).TotalMilliseconds
    $memory = [math]::Round($program.PrivateMemorySize64 / 1MB)
    Write-Output "${name}: $memory MB of its own memory, $busy ms of processor time in $secondsAtRest s at rest"
    Stop-Process $program
}
