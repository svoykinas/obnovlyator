param(
    [string]$ServiceName = "ObnovlyatorService",
    [string]$ExePath = $(if ($env:CARGO_TARGET_DIR) {
        Join-Path $env:CARGO_TARGET_DIR "release\obnovlyator-service.exe"
    } else {
        "C:\Dev\obnovlyator-target\release\obnovlyator-service.exe"
    })
)

$ErrorActionPreference = "Stop"

# Kill hung process if SCM stuck in STOP_PENDING
$proc = Get-Process -Name obnovlyator-service -ErrorAction SilentlyContinue
if ($proc) {
    Stop-Process -Name obnovlyator-service -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
}

$svc = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
if ($svc) {
    if ($svc.Status -eq "Running") {
        Stop-Service -Name $ServiceName -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 3
    }
    sc.exe delete $ServiceName | Out-Null
    Start-Sleep -Seconds 2
}

Start-Process powershell -Verb RunAs -Wait -ArgumentList @(
    "-NoProfile", "-ExecutionPolicy", "Bypass",
    "-File", (Join-Path $PSScriptRoot "install-service.ps1"),
    "-ExePath", $ExePath
)

Get-Service -Name $ServiceName | Format-List Name, Status, StartType
