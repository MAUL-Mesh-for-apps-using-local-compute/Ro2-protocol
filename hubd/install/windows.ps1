# Installs maul-hubd as a Windows service, or removes it. Run as Administrator.
#
#   cargo build --release -p maul-hubd
#   .\hubd\install\windows.ps1 -Binary .\target\release\maul-hubd.exe
#   .\hubd\install\windows.ps1 -Uninstall
#
# The service runs as LocalService, not SYSTEM. Its keys, config and web
# address live in %ProgramData%\maul, readable by administrators and the
# service only. Uninstalling keeps that folder.
param(
    [string]$Binary,
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
$name = 'maul-hubd'
$data = Join-Path $env:ProgramData 'maul'
$programs = Join-Path $env:ProgramFiles 'maul'
$exe = Join-Path $programs 'maul-hubd.exe'
$config = Join-Path $data 'hubd.json'

function Invoke-Native {
    $command, $rest = $args
    & $command @rest | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$command failed with status $LASTEXITCODE" }
}

$principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run this from an Administrator PowerShell.'
}

if (Get-Service $name -ErrorAction SilentlyContinue) {
    Stop-Service $name -Force
    Invoke-Native sc.exe delete $name
}
Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue | Remove-NetFirewallRule
if ($Uninstall) {
    Remove-Item $programs -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "Removed. Keys and config are still in $data."
    return
}
if (-not $Binary) { throw 'Pass -Binary <path to maul-hubd.exe>.' }

# The binary goes where only administrators can replace it.
New-Item -ItemType Directory -Force $programs, $data | Out-Null
Copy-Item $Binary $exe -Force

# SYSTEM and Administrators: full. LocalService: modify. Nobody else.
Invoke-Native icacls.exe $data /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' '*S-1-5-19:(OI)(CI)M'

if (-not (Test-Path $config)) {
    $json = @{ home = $data; web_port = 8766 } | ConvertTo-Json
    [IO.File]::WriteAllText($config, $json)
}

New-Service -Name $name -DisplayName 'Rule of Two hub' -StartupType Automatic `
    -BinaryPathName "`"$exe`" --service `"$config`"" | Out-Null
Invoke-Native sc.exe config $name obj= 'NT AUTHORITY\LocalService'
Invoke-Native sc.exe failure $name reset= 86400 actions= restart/5000/restart/30000/restart/60000
New-NetFirewallRule -DisplayName $name -Direction Inbound -Program $exe -Action Allow `
    -Profile Private, Domain | Out-Null
Start-Service $name
Write-Host "Installed. Open the address in $data\web-url. Config: $config"
