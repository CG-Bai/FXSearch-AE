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

# 1. Build native AEGP plugin (target\release\fx_search.dll)
Write-Host "[1/3] Compiling FXSearch.aex..." -ForegroundColor Yellow
cargo build --release -p fx_search
if ($LASTEXITCODE -ne 0) { throw "Failed to build fx_search plugin" }

$PluginSrc = Join-Path $RootDir "target\release\fx_search.dll"

# 2. Build standalone installer with embedded target\release\fx_search.dll & src\FXSearch.jsx
Write-Host "[2/3] Compiling FXSearch_Installer_v$Version.exe..." -ForegroundColor Yellow
cargo build --release -p fxsearch-installer
if ($LASTEXITCODE -ne 0) { throw "Failed to build fxsearch-installer" }

# 3. Stage outputs into its own versioned folder dist\FXSearch-v<Version>\ (preserving all older versions!)
Write-Host "[3/3] Packaging release artifacts into dist\FXSearch-v$Version\..." -ForegroundColor Yellow
$VersionDir = Join-Path $RootDir "dist\FXSearch-v$Version"
$DistFxLab = Join-Path $VersionDir "FXLab"
$DistScriptPanels = Join-Path $VersionDir "Scripts\ScriptUI Panels"
New-Item -ItemType Directory -Force -Path $DistFxLab | Out-Null
New-Item -ItemType Directory -Force -Path $DistScriptPanels | Out-Null

$InstallerSrc = Join-Path $RootDir "target\release\FXSearch_Installer.exe"
$InstallerDst = Join-Path $VersionDir "FXSearch_Installer_v$Version.exe"
$PluginDst = Join-Path $DistFxLab "FXSearch.aex"
$JsxSrc = Join-Path $RootDir "src\FXSearch.jsx"
$JsxDst = Join-Path $DistScriptPanels "FXSearch.jsx"

Copy-Item -Path $InstallerSrc -Destination $InstallerDst -Force
Copy-Item -Path $PluginSrc -Destination $PluginDst -Force
Copy-Item -Path $JsxSrc -Destination $JsxDst -Force

Write-Host ""
Write-Host "Build completed successfully!" -ForegroundColor Green
Write-Host "  Release Dir : $VersionDir"
Write-Host "  Installer   : $InstallerDst"
Write-Host "  Plugin      : $PluginDst"
Write-Host "  Panel JSX   : $JsxDst"
