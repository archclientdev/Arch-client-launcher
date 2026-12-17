# Builds Arch Client for Windows 7 / 8 / 8.1 / 10 / 11, x64 and x86 (32-bit).
# Needs: Visual Studio Build Tools (C++ workload) and rustup.
# Usage (PowerShell):  .\packaging\windows\build.ps1 [-Arch x64|x86|both] [-Installer]
param(
  [ValidateSet('x64','x86','both')][string]$Arch = 'both',
  [switch]$Installer   # also build the Inno Setup installer(s) when ISCC.exe is available
)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
# 1.77.2 is the last Rust release that runs on Windows 7. Do not upgrade it if you need Windows 7/8 support.
rustup toolchain install 1.77.2 --profile minimal | Out-Null
$targets = @{ x64 = 'x86_64-pc-windows-msvc'; x86 = 'i686-pc-windows-msvc' }
$todo = if ($Arch -eq 'both') { @('x64','x86') } else { @($Arch) }
foreach ($a in $todo) {
  $t = $targets[$a]
  rustup target add $t --toolchain 1.77.2 | Out-Null
  cargo +1.77.2 build --release --locked --target $t -p arch-client -p arch-browser
  if ($LASTEXITCODE -ne 0) { throw "build failed ($a)" }
  $out = "dist\windows-$a"
  New-Item -ItemType Directory -Force $out | Out-Null
  Copy-Item "target\$t\release\arch-client.exe","target\$t\release\arch-browser.exe" $out -Force
  Copy-Item README.md,LICENSE $out -Force
  & "$out\arch-client.exe" --selftest
  if ($LASTEXITCODE -ne 0) { throw "selftest failed ($a)" }
  Compress-Archive -Path "$out\*" -DestinationPath "dist\ArchClient-$version-windows-$a.zip" -Force
  Write-Host "OK  dist\ArchClient-$version-windows-$a.zip"
  if ($Installer) {
    $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found' }
    & $iscc "/DArch=$a" "/DAppVer=$version" packaging\windows\installer.iss
    if ($LASTEXITCODE -ne 0) { throw "installer failed ($a)" }
  }
}
