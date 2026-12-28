# Installs DIMMer: copies it to Program Files and creates a task that opens it
# elevated at sign-in, because only administrators can talk to the PawnIO driver.
# Windows asks for permission once, here.
# Uses the files next to this script (release zip) or the exe built by cargo.
param([string]$Exe, [string]$User, [string]$OldDir)
$ErrorActionPreference = 'Stop'
if (-not $Exe) {
  $Exe = "$PSScriptRoot\dimmer.exe"
  if (-not (Test-Path -LiteralPath $Exe)) { $Exe = "$PSScriptRoot\target\release\dimmer.exe" }
}
$module = "$PSScriptRoot\SmbusPIIX4.bin"
if (-not (Test-Path -LiteralPath $Exe)) { throw "Not found: $Exe. Run 'cargo build --release' first." }
if (-not (Test-Path -LiteralPath $module)) { throw "Not found: $module. See 'Build from source' in the README." }
if (-not (Test-Path -LiteralPath "$env:ProgramFiles\PawnIO\PawnIOLib.dll")) {
  throw 'The PawnIO driver is not installed. Get it from https://pawnio.eu and run this again.'
}
if (-not $User) { $User = [Security.Principal.WindowsIdentity]::GetCurrent().Name }
if (-not $OldDir) { $OldDir = Join-Path $env:USERPROFILE 'dimmer' }

$me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
  $a = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -Exe "{1}" -User "{2}" -OldDir "{3}"' -f `
    $PSCommandPath, (Resolve-Path -LiteralPath $Exe).ProviderPath, $User, $OldDir
  $p = Start-Process powershell.exe -Verb RunAs -ArgumentList $a -WindowStyle Hidden -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "The installation failed (code $($p.ExitCode))." }
  Start-ScheduledTask -TaskName 'DIMMer'
  "DIMMer installed in $env:ProgramFiles\DIMMer"
  return
}

$dir = Join-Path $env:ProgramFiles 'DIMMer'
$dest = Join-Path $dir 'dimmer.exe'
Get-Process dimmer -ErrorAction SilentlyContinue |
  Where-Object { $_.Path -in $dest, (Join-Path $OldDir 'dimmer.exe') } | ForEach-Object {
    Stop-Process -Id $_.Id -Force
    $_.WaitForExit()
  }
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item -LiteralPath $Exe $dest -Force
Copy-Item -LiteralPath $module $dir -Force
# Keeps the color chosen in versions up to 0.3, which lived in the user folder.
$cfg = Join-Path $dir 'dimmer.cfg'
$oldCfg = Join-Path $OldDir 'dimmer.cfg'
if (-not (Test-Path -LiteralPath $cfg) -and (Test-Path -LiteralPath $oldCfg)) { Copy-Item -LiteralPath $oldCfg $cfg }

$task = @{
  TaskName  = 'DIMMer'
  Action    = New-ScheduledTaskAction -Execute $dest -Argument '--startup' -WorkingDirectory $dir
  Trigger   = New-ScheduledTaskTrigger -AtLogOn -User $User
  Principal = New-ScheduledTaskPrincipal -UserId $User -LogonType Interactive -RunLevel Highest
  Settings  = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit ([TimeSpan]::Zero) -Priority 5
}
Register-ScheduledTask @task -Force | Out-Null

$sh = New-Object -ComObject WScript.Shell
$s = $sh.CreateShortcut((Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'DIMMer.lnk'))
$s.TargetPath = $dest
$s.WorkingDirectory = $dir
$s.Save()
# Shortcuts from versions up to 0.3 point to the old copy.
foreach ($folder in 'Startup', 'Programs') {
  $old = Join-Path ([Environment]::GetFolderPath($folder)) 'DIMMer.lnk'
  if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old }
}
