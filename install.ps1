# Installs DIMMer for the current user: copies the exe to %USERPROFILE%\dimmer
# and creates the Startup and Start menu shortcuts. No administrator needed.
# Uses the dimmer.exe next to this script (release zip) or the one built by cargo.
param([string]$Exe)
$ErrorActionPreference = 'Stop'
if (-not $Exe) {
  $Exe = "$PSScriptRoot\dimmer.exe"
  if (-not (Test-Path -LiteralPath $Exe)) { $Exe = "$PSScriptRoot\target\release\dimmer.exe" }
}
if (-not (Test-Path -LiteralPath $Exe)) { throw "Not found: $Exe. Run 'cargo build --release' first." }

$dir = Join-Path $env:USERPROFILE 'dimmer'
$dest = Join-Path $dir 'dimmer.exe'
Get-Process dimmer -ErrorAction SilentlyContinue | Where-Object Path -eq $dest | ForEach-Object {
  Stop-Process -Id $_.Id -Force
  $_.WaitForExit()
}
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item -LiteralPath $Exe $dest -Force

$sh = New-Object -ComObject WScript.Shell
function New-Link($folder, $arguments) {
  $s = $sh.CreateShortcut((Join-Path ([Environment]::GetFolderPath($folder)) 'DIMMer.lnk'))
  $s.TargetPath = $dest
  $s.Arguments = $arguments
  $s.WorkingDirectory = $dir
  $s.IconLocation = "$dest,0"
  $s.Save()
}
New-Link 'Startup' '--startup'
New-Link 'Programs' ''
Start-Process $dest -ArgumentList '--startup'
"DIMMer installed in $dir"
