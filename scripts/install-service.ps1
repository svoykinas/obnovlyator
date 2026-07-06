param(
    [string]$ServiceName = "ObnovlyatorService",
    [string]$DisplayName = "Obnovlyator 1C Updater",
    [string]$ExePath = $(if ($env:CARGO_TARGET_DIR) {
        Join-Path $env:CARGO_TARGET_DIR "release\obnovlyator-service.exe"
    } else {
        "C:\Dev\obnovlyator-target\release\obnovlyator-service.exe"
    })
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ExePath)) {
    Write-Error "Сначала соберите release: cargo build --release -p obnovlyator-service"
}

$configDir = Join-Path $env:ProgramData "Obnovlyator"
New-Item -ItemType Directory -Force -Path $configDir | Out-Null

$example = Join-Path $PSScriptRoot "..\config.toml.example"
$config = Join-Path $configDir "config.toml"
if (-not (Test-Path $config)) {
    Copy-Item $example $config
    Write-Host "Создан конфиг: $config — заполните пароли"
}

$existing = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
if ($existing) {
    if ($existing.Status -eq "Running") {
        Stop-Service -Name $ServiceName -Force
    }
    sc.exe delete $ServiceName | Out-Null
    Start-Sleep -Seconds 2
}

New-Service -Name $ServiceName -BinaryPathName "`"$ExePath`"" -DisplayName $DisplayName -StartupType Automatic | Out-Null
Start-Service -Name $ServiceName
Write-Host "Сервис $ServiceName установлен и запущен"
