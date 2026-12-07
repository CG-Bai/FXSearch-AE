$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $RootDir

# Auto-import MSVC x64 toolchain environment (link.exe / rc.exe / Windows SDK) if not in PATH
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vsCandidates = @(
        "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\18\Professional\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
    )
    $vcvars = $vsCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($vcvars) {
        Write-Host "Loading MSVC environment from $vcvars ..." -ForegroundColor DarkGray
        $envDump = cmd /c "`"$vcvars`" >nul 2>&1 && set"
        foreach ($line in $envDump) {
            if ($line -match '^([^=]+)=(.*)$') {
                [System.Environment]::SetEnvironmentVariable($Matches[1], $Matches[2], "Process")
            }
        }
    }
}

# Read unified workspace version from Cargo.toml
$cargoContent = Get-Content -Path (Join-Path $RootDir "Cargo.toml") -Raw
if ($cargoContent -match '\[workspace\.package\][\s\S]*?version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "Could not parse workspace.package version from Cargo.toml"
}

Write-Host "=== Building FXSearch v$Version (Plugin + Installer) ===" -ForegroundColor Cyan

# 1. Build native AEGP plugin (FXSearch.aex)
Write-Host "[1/3] Compiling FXSearch.aex..." -ForegroundColor Yellow
cargo build --release -p fx_search
if ($LASTEXITCODE -ne 0) { throw "Failed to build fx_search plugin" }

$PluginSrc = Join-Path $RootDir "target\release\fx_search.dll"
$FxLabDir = Join-Path $RootDir "FXLab"
$PluginDst = Join-Path $FxLabDir "FXSearch.aex"

New-Item -ItemType Directory -Force -Path $FxLabDir | Out-Null
Copy-Item -Path $PluginSrc -Destination $PluginDst -Force

# Keep legacy FXSearch/FXSearch.aex synced if directory exists
$LegacyDir = Join-Path $RootDir "FXSearch"
if (Test-Path $LegacyDir) {
    Copy-Item -Path $PluginSrc -Destination (Join-Path $LegacyDir "FXSearch.aex") -Force
}

# 2. Build standalone installer with embedded FXSearch.aex
Write-Host "[2/3] Compiling FXSearch_Installer_v$Version.exe..." -ForegroundColor Yellow
cargo build --release -p fxsearch-installer
if ($LASTEXITCODE -ne 0) { throw "Failed to build fxsearch-installer" }

# 3. Stage versioned release outputs into dist/
Write-Host "[3/3] Packaging release artifacts..." -ForegroundColor Yellow
$DistDir = Join-Path $RootDir "dist"
$DistFxLab = Join-Path $DistDir "FXLab"
$DistScriptPanels = Join-Path $DistDir "Scripts\ScriptUI Panels"
New-Item -ItemType Directory -Force -Path $DistFxLab | Out-Null
New-Item -ItemType Directory -Force -Path $DistScriptPanels | Out-Null

$InstallerSrc = Join-Path $RootDir "target\release\FXSearch_Installer.exe"
$InstallerDst = Join-Path $DistDir "FXSearch_Installer_v$Version.exe"
$JsxSrc = Join-Path $RootDir "src\FXSearch.jsx"

Copy-Item -Path $InstallerSrc -Destination $InstallerDst -Force
Copy-Item -Path $PluginDst -Destination (Join-Path $DistFxLab "FXSearch.aex") -Force
Copy-Item -Path $JsxSrc -Destination (Join-Path $DistScriptPanels "FXSearch.jsx") -Force

Write-Host ""
Write-Host "Build completed successfully!" -ForegroundColor Green
Write-Host "  Installer : $InstallerDst"
Write-Host "  Plugin    : $PluginDst"
Write-Host "  Panel JSX : $(Join-Path $DistScriptPanels 'FXSearch.jsx')"
