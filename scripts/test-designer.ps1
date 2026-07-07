param(
    [string]$Step = "bind"
)

$ErrorActionPreference = "Stop"
$configPath = Join-Path $env:ProgramData "Obnovlyator\config.toml"
if (-not (Test-Path $configPath)) {
    Write-Error "Config not found: $configPath"
}

function Get-TomlValue($content, $section, $key) {
    $inSection = $false
    foreach ($line in $content -split "`n") {
        $line = $line.Trim()
        if ($line -match '^\[(.+)\]$') {
            $inSection = ($Matches[1] -eq $section)
            continue
        }
        if ($inSection -and $line -match "^$key\s*=\s*\"(.+)\"$") {
            return $Matches[1]
        }
    }
    return $null
}

$raw = Get-Content $configPath -Raw
$server = Get-TomlValue $raw "database" "server"
$ref = Get-TomlValue $raw "database" "reference"
$user = Get-TomlValue $raw "database" "user"
$pass = Get-TomlValue $raw "database" "password"
$bin = Get-TomlValue $raw "platform" "bin_dir"
$repoUrl = Get-TomlValue $raw "repository" "url"
$repoUser = Get-TomlValue $raw "repository" "user"
$repoPass = Get-TomlValue $raw "repository" "password"

$logDir = Join-Path $env:ProgramData "Obnovlyator\logs"
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
$log = Join-Path $logDir "$Step.log"
Remove-Item $log -ErrorAction SilentlyContinue

$exe = Join-Path $bin "1cv8.exe"
$conn = "$server\$ref"

$args = @(
    "DESIGNER",
    "/S`"$conn`"",
    "/N`"$user`"",
    "/P`"$pass`"",
    "/DisableStartupDialogs",
    "/DisableStartupMessages",
    "/ConfigurationRepositoryF`"$repoUrl`"",
    "/ConfigurationRepositoryN`"$repoUser`"",
    "/ConfigurationRepositoryP`"$repoPass`""
)

switch ($Step) {
    "bind" {
        $args += @("/ConfigurationRepositoryBindCfg", "-forceBindAlreadyBindedUser", "-forceReplaceCfg")
    }
    "update" {
        $args += @("/ConfigurationRepositoryUpdateCfg", "-force", "-revised")
    }
    "db" {
        $args = @(
            "DESIGNER",
            "/S`"$conn`"",
            "/N`"$user`"",
            "/P`"$pass`"",
            "/DisableStartupDialogs",
            "/DisableStartupMessages",
            "/UpdateDBCfg",
            "-force"
        )
    }
}

$args += "/Out`"$log`""

Write-Host "Running: $exe $($args -join ' ')"
$p = Start-Process -FilePath $exe -ArgumentList $args -Wait -PassThru -NoNewWindow
Write-Host "Exit:" $p.ExitCode
if (Test-Path $log) {
    Write-Host "--- LOG ---"
    Get-Content $log -Encoding Default
}
