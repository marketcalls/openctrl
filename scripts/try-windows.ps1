# Starts openctrl on a Windows computer that nobody uses, works the bar with real keys and takes pictures.
# For the workflow "Try on Windows". Do not run it on your own computer: it types into whatever is in front.
param([string]$Program, [string]$Pictures)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Screen2 {
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [StructLayout(LayoutKind.Sequential)] public struct Area { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Area area);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window, out Area area);
}
'@
New-Item -ItemType Directory -Force $Pictures | Out-Null
$events = Join-Path $Pictures 'events.txt'
$problems = Join-Path $Pictures 'problems.txt'

function Press([byte[]]$Keys) {
  foreach ($key in $Keys) { [Screen2]::keybd_event($key, 0, 0, [UIntPtr]::Zero) }
  [array]::Reverse($Keys)
  foreach ($key in $Keys) { [Screen2]::keybd_event($key, 0, 2, [UIntPtr]::Zero) }
}

function Picture([string]$Name) {
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
  $canvas = [System.Drawing.Graphics]::FromImage($picture)
  $canvas.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $picture.Save((Join-Path $Pictures "$Name.png"))
}

function InFront {
  $process = 0
  [void][Screen2]::GetWindowThreadProcessId([Screen2]::GetForegroundWindow(), [ref]$process)
  (Get-Process -Id $process -ErrorAction SilentlyContinue).ProcessName
}

function MustBeInFront([string]$Name, [string]$When) {
  # A new app takes its time on a slow computer.
  foreach ($try in 1..100) {
    $front = InFront
    if ($front -eq $Name) { break }
    Start-Sleep -Milliseconds 100
  }
  Write-Output "In front ${When}: $front"
  if ($front -ne $Name) { Picture 'failed'; throw "$Name is not in front $When" }
}

# A frame around the bar cuts off what is at its edges.
function MustHaveNoFrame {
  $window = [Screen2]::GetForegroundWindow()
  $outside = New-Object Screen2+Area
  $inside = New-Object Screen2+Area
  [void][Screen2]::GetWindowRect($window, [ref]$outside)
  [void][Screen2]::GetClientRect($window, [ref]$inside)
  $lost = "$($outside.Right - $outside.Left - $inside.Right) x $($outside.Bottom - $outside.Top - $inside.Bottom)"
  if ($lost -ne '0 x 0') { Picture 'failed'; throw "The bar has a frame of $lost" }
}

function WaitFor([string]$Event, [int]$Times = 1) {
  foreach ($try in 1..100) {
    $seen = @(Get-Content $events -ErrorAction SilentlyContinue | Select-String "`"$Event`"").Count
    if ($seen -ge $Times) { return }
    Start-Sleep -Milliseconds 100
  }
  Picture 'failed'
  throw "openctrl did not report '$Event'"
}

$app = Start-Process $Program '--events' -PassThru -RedirectStandardOutput $events -RedirectStandardError $problems
try {
  WaitFor 'started'
  Start-Sleep 2
  Write-Output "In front at the start: $(InFront)"
  Press @(0x12, 0x20) # Alt + Space
  WaitFor 'ready'
  MustBeInFront 'openctrl' 'while typing'
  MustHaveNoFrame
  Picture '1-empty'
  [System.Windows.Forms.SendKeys]::SendWait('open note')
  Start-Sleep 1
  Picture '2-suggestions'
  [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
  WaitFor 'submitted'
  Start-Sleep 3
  Picture '3-opened'
  MustBeInFront 'notepad' 'after opening it'
  WaitFor 'hidden'
  Press @(0x12, 0x20)
  WaitFor 'ready' 2
  [System.Windows.Forms.SendKeys]::SendWait('reply to Sam{ENTER}')
  Start-Sleep 1
  Picture '4-problem'
  # Nothing started, so Return still belongs to the bar and not to the text editor.
  MustBeInFront 'openctrl' 'after the problem'
  [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
  WaitFor 'hidden' 2
  Start-Sleep 2
  Picture '5-settings'
  MustBeInFront 'openctrl' 'in the settings'
  Press @(0x12, 0x73) # Alt + F4
  Start-Sleep 1
  Press @(0x12, 0x20)
  WaitFor 'ready' 3
  [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
  WaitFor 'hidden' 3
  Write-Output "In front after Escape: $(InFront)"
  $app.Refresh()
  Write-Output "Memory while hidden: $([math]::Round($app.PrivateMemorySize64 / 1MB, 1)) MB"
} finally {
  Get-Content $events, $problems
  if ($app.HasExited) { Write-Output "openctrl ended with code $($app.ExitCode)" } else { $app.Kill() }
}
