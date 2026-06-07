# ============================================================
# xchi-floating-bar — One-click installer builder
# ============================================================
#
# Prerequisites:
#   - Rust toolchain (cargo)
#   - Inno Setup 6+  (https://jrsoftware.org/isinfo.php)
#
# Usage:
#   .\scripts\build-installer.ps1
#
# Output:
#   target\installer\xchi-floating-bar-install-v0.1.0.exe
# ============================================================

$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $ProjectRoot

Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  xchi-floating-bar Installer Builder"   -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

# ---- Step 1: Build release binary ----
Write-Host "[1/3] Building release binary..." -ForegroundColor Yellow
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "ERROR: cargo build --release failed" -ForegroundColor Red
    exit 1
}

$Binary = "target\release\xchi-floating-bar.exe"
if (-not (Test-Path $Binary)) {
    Write-Host "ERROR: $Binary not found after build" -ForegroundColor Red
    exit 1
}
$BinarySize = "{0:N2} MB" -f ((Get-Item $Binary).Length / 1MB)
Write-Host "  -> $Binary ($BinarySize)" -ForegroundColor Green

# ---- Step 2: Locate Inno Setup compiler ----
Write-Host "[2/3] Locating Inno Setup compiler..." -ForegroundColor Yellow

$IsccPaths = @()

# Search for ISCC.exe across all common Inno Setup versions (6, 7, etc.)
$SearchRoots = @(
    "${env:ProgramFiles(x86)}",
    "${env:ProgramFiles}",
    "${env:LOCALAPPDATA}\Programs"
)
foreach ($root in $SearchRoots) {
    if (Test-Path $root) {
        $found = Get-ChildItem -Path $root -Directory -Filter "Inno Setup*" -ErrorAction SilentlyContinue
        foreach ($dir in $found) {
            $candidate = Join-Path $dir.FullName "ISCC.exe"
            if (Test-Path $candidate) {
                $IsccPaths += $candidate
            }
        }
    }
}

$Iscc = $null
foreach ($p in $IsccPaths) {
    $Iscc = $p
    break
}

if (-not $Iscc) {
    Write-Host "ERROR: Inno Setup compiler (ISCC.exe) not found." -ForegroundColor Red
    Write-Host "Please install Inno Setup 6+ from: https://jrsoftware.org/isinfo.php" -ForegroundColor Red
    Write-Host ""
    Write-Host "Searched paths:" -ForegroundColor DarkYellow
    foreach ($p in $IsccPaths) {
        Write-Host "  $p" -ForegroundColor DarkYellow
    }
    exit 1
}
Write-Host "  -> $Iscc" -ForegroundColor Green

# ---- Step 3: Compile installer ----
Write-Host "[3/3] Compiling installer..." -ForegroundColor Yellow

$SetupScript = "installer\setup.iss"
if (-not (Test-Path $SetupScript)) {
    Write-Host "ERROR: $SetupScript not found" -ForegroundColor Red
    exit 1
}

# Ensure output directory
$OutputDir = "target\installer"
if (-not (Test-Path $OutputDir)) {
    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
}

& $Iscc $SetupScript
if ($LASTEXITCODE -ne 0) {
    Write-Host "ERROR: Inno Setup compilation failed" -ForegroundColor Red
    exit 1
}

# Find the generated installer
$Installer = Get-ChildItem -Path $OutputDir -Filter "*.exe" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $Installer) {
    Write-Host "ERROR: Installer .exe not found in $OutputDir" -ForegroundColor Red
    exit 1
}

$InstallerSize = "{0:N2} MB" -f ($Installer.Length / 1MB)
Write-Host ""
Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Installer built successfully!"         -ForegroundColor Green
Write-Host "  $($Installer.FullName)"                 -ForegroundColor Green
Write-Host "  Size: $InstallerSize"                   -ForegroundColor Green
Write-Host "========================================" -ForegroundColor Cyan
