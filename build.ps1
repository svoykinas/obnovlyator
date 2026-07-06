$winlibs = "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin"
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "C:\Dev\obnovlyator-target" }

$env:RUSTUP_HOME = "$env:USERPROFILE\.rustup"
$env:CARGO_HOME = "$env:USERPROFILE\.cargo"
$env:CARGO_TARGET_DIR = $targetDir
$env:Path = "$winlibs;$env:USERPROFILE\.cargo\bin;" + [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path", "User")

Set-Location $PSScriptRoot
cargo build --release @args

Write-Host ""
Write-Host "Бинарники:"
Write-Host "  $targetDir\release\obnovlyator-service.exe"
Write-Host "  $targetDir\release\obnovlyator-ui.exe"
