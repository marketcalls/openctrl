# Installs openctrl on a Windows computer that nobody uses, installs it again while it runs, and removes it.
# For the workflow "Release". Do not run it on your own computer: it ends openctrl and deletes its settings.
param([string]$Setup, [string]$Version)
$ErrorActionPreference = 'Stop'
if ($env:CI -ne 'true') { throw 'This deletes the settings of openctrl, so it only runs in CI.' }
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Icons {
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
  public static extern uint ExtractIconEx(string file, int index, IntPtr large, IntPtr small, uint count);
}
'@
$folder = Join-Path $env:LOCALAPPDATA 'Programs\openctrl'
$program = Join-Path $folder 'openctrl.exe'
$helper = Join-Path $folder 'openctrl-agent.exe'
$settings = Join-Path $env:APPDATA 'openctrl\settings.json'
$models = Join-Path $env:LOCALAPPDATA 'openctrl'
$menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\openctrl.lnk'
$listed = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\openctrl_is1'
$atLogin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

function Must([bool]$Right, [string]$What) {
  if (-not $Right) { throw "WRONG  $What" }
  Write-Output "ok     $What"
}

function WaitFor([scriptblock]$Reached, [string]$What) {
  foreach ($try in 1..300) {
    if (& $Reached) { Write-Output "ok     $What"; return }
    Start-Sleep -Milliseconds 100
  }
  throw "This did not happen within 30 seconds: $What"
}

function Finish([string]$File, [string[]]$Options, [string]$What) {
  $process = Start-Process $File $Options -PassThru
  $null = $process.Handle # or there is no exit code
  if (-not $process.WaitForExit(180000)) { throw "It did not end: $What" }
  Must ($process.ExitCode -eq 0) $What
}

function Install { Finish (Resolve-Path $Setup) ($quiet + '/LOG=setup.log') 'the setup ends well' }

function Remove([string[]]$More = @()) {
  New-Item -ItemType Directory -Force (Join-Path $models 'speech\english-1') | Out-Null
  Set-Content (Join-Path $models 'speech\english-1\encoder.int8.onnx') 'a model'
  Finish (Join-Path $folder 'unins000.exe') ($quiet + $More) 'removing ends well'
  WaitFor { -not (Test-Path $folder) } 'the folder of openctrl is gone'
  WaitFor { -not (Get-Process '_*.tmp') } 'the copy that removes the last files has ended'
  Must (-not (Test-Path $models)) 'the speech models are gone'
  Must (-not (Test-Path $menu)) 'it is no longer in the Start menu'
  Must (-not (Test-Path $listed)) 'it is no longer in the list of installed apps'
  Must (-not (Get-ItemProperty $atLogin).openctrl) 'it no longer starts with Windows'
}

function Start-Both {
  $events = Join-Path $env:TEMP 'openctrl-events.txt'
  Remove-Item $events -ErrorAction SilentlyContinue
  $script:app = Start-Process $program '--events' -PassThru -RedirectStandardOutput $events
  WaitFor { Select-String -Path $events -Pattern '"started"' -Quiet -ErrorAction SilentlyContinue } 'openctrl started'
  # As a coding agent does it: the helper runs as long as its input stays open.
  $start = New-Object System.Diagnostics.ProcessStartInfo $helper
  $start.RedirectStandardInput = $true
  $start.UseShellExecute = $false
  $start.CreateNoWindow = $true
  $script:agent = [System.Diagnostics.Process]::Start($start)
  Must (-not $agent.HasExited) 'the helper runs'
}

function HasKey { [bool](cmdkey /list | Select-String -SimpleMatch 'target=openctrl try') }

try {
  Install
  foreach ($name in 'openctrl.exe', 'openctrl-agent.exe', 'LICENSE.txt', 'THIRD-PARTY.txt') {
    Must (Test-Path (Join-Path $folder $name)) "$name is there"
  }
  Must (Test-Path $menu) 'it is in the Start menu'
  Must ((Get-ItemProperty $listed).DisplayVersion -eq $Version) 'it is in the list of installed apps'
  foreach ($file in $program, $helper) {
    $name = [System.IO.Path]::GetFileNameWithoutExtension($file)
    $about = (Get-Item $file).VersionInfo
    Must ($about.ProductVersion -eq $Version -and $about.FileDescription -eq $name) "$name has its name and version"
    Must ([Icons]::ExtractIconEx($file, -1, [IntPtr]::Zero, [IntPtr]::Zero, 0) -ge 1) "$name has its icon"
  }
  $notices = Get-Content (Join-Path $folder 'THIRD-PARTY.txt') -Raw
  Must ($notices.Contains('ONNX Runtime') -and $notices.Contains('sherpa-onnx')) 'the engine for speech has its notices'
  $bytes = [System.Text.Encoding]::Latin1.GetString([System.IO.File]::ReadAllBytes($program))
  Must ($bytes.Contains('PerMonitorV2')) 'the program has the manifest of the UI library'

  # What a person has after a while.
  New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
  if (-not (Test-Path $settings)) { Set-Content $settings '{}' }
  cmdkey '/generic:openctrl try' '/user:API key' '/pass:made-up' | Out-Null
  Must (HasKey) 'there is a key in the key store'
  Set-ItemProperty $atLogin openctrl "`"$program`""
  New-Item -ItemType Directory -Force $models | Out-Null
  Set-Content (Join-Path $models 'a model') 'x'
  Set-Content (Join-Path $folder 'LICENSE.txt') 'of an old version'
  New-Item -ItemType Directory (Join-Path $folder '.update\old') | Out-Null

  Start-Both
  Install
  WaitFor { $app.HasExited -and $agent.HasExited } 'the setup closed what was running'
  Must ((Get-Content (Join-Path $folder 'LICENSE.txt') -Raw) -match 'Apache License') 'the old files are replaced'
  Must (-not (Test-Path (Join-Path $folder '.update'))) 'the rest of an old update is gone'
  Must ($null -ne (Get-ItemProperty $atLogin).openctrl) 'it still starts with Windows'
  Must (Test-Path (Join-Path $models 'a model')) 'the speech models are still there'

  Start-Both
  Set-Content (Join-Path $folder 'added-by-an-update.dll') 'x'
  Remove
  Must ($app.HasExited -and $agent.HasExited) 'nothing of it runs any more'
  Must ((Test-Path $settings) -and (HasKey)) 'the settings and the key stay'

  Install
  Remove '/REMOVESETTINGS'
  WaitFor { -not (Test-Path (Split-Path $settings)) } 'the settings are gone when the person wants that'
  WaitFor { -not (HasKey) } 'the key is gone, too'
} catch {
  Get-Content setup.log -Tail 60 -ErrorAction SilentlyContinue
  throw
}
