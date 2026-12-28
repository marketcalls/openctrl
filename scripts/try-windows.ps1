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
  Write-Output "In front while typing: $(InFront)"
  Picture '1-empty'
  [System.Windows.Forms.SendKeys]::SendWait('open note')
  Start-Sleep 1
  Picture '2-suggestions'
  [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
  WaitFor 'submitted'
  Start-Sleep 3
  Picture '3-opened'
  Write-Output "In front after Return: $(InFront)"
  WaitFor 'hidden'
  Press @(0x12, 0x20)
  WaitFor 'ready' 2
  [System.Windows.Forms.SendKeys]::SendWait('reply to Sam{ENTER}')
  Start-Sleep 1
  Picture '4-problem'
  [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
  WaitFor 'ready' 3
  [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
  WaitFor 'hidden' 2
  Write-Output "In front after Escape: $(InFront)"
  $app.Refresh()
  Write-Output "Memory while hidden: $([math]::Round($app.PrivateMemorySize64 / 1MB, 1)) MB"
} finally {
  Get-Content $events, $problems
  if ($app.HasExited) { Write-Output "openctrl ended with code $($app.ExitCode)" } else { $app.Kill() }
}
