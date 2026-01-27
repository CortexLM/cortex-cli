#Requires -Version 5.1
<#
.SYNOPSIS
    Cortex CLI Installation Script for Windows

.DESCRIPTION
    Downloads and installs the Cortex CLI on Windows systems.
    Supports checksum verification for security.

.PARAMETER Version
    Specific version to install (e.g., "0.1.0"). If not specified, installs the latest version.

.PARAMETER InstallDir
    Installation directory. Defaults to $env:LOCALAPPDATA\Cortex

.EXAMPLE
    # Install latest version
    irm https://software.cortex.foundation/install.ps1 | iex

.EXAMPLE
    # Install specific version
    $env:CORTEX_VERSION = "0.1.0"; irm https://software.cortex.foundation/install.ps1 | iex

.NOTES
    For security, this script verifies SHA256 checksums of downloaded files.
#>

[CmdletBinding()]
param(
    [Parameter()]
    [string]$Version = $env:CORTEX_VERSION,
    
    [Parameter()]
    [string]$InstallDir = $env:CORTEX_HOME
)

$ErrorActionPreference = "Stop"

# Configuration
$BaseUrl = "https://software.cortex.foundation"
$BinaryName = "cortex.exe"

function Write-ColorOutput {
    param(
        [string]$Message,
        [string]$Type = "Info"
    )
    
    switch ($Type) {
        "Info"    { Write-Host "[INFO] " -ForegroundColor Blue -NoNewline; Write-Host $Message }
        "Success" { Write-Host "[SUCCESS] " -ForegroundColor Green -NoNewline; Write-Host $Message }
        "Warning" { Write-Host "[WARNING] " -ForegroundColor Yellow -NoNewline; Write-Host $Message }
        "Error"   { Write-Host "[ERROR] " -ForegroundColor Red -NoNewline; Write-Host $Message }
    }
}

function Get-Platform {
    $arch = $env:PROCESSOR_ARCHITECTURE
    
    switch ($arch) {
        "AMD64" { return "windows-x86_64" }
        "ARM64" { return "windows-aarch64" }
        default {
            Write-ColorOutput "Unsupported architecture: $arch" "Error"
            exit 1
        }
    }
}

# Validate version format to prevent path traversal (#3058)
function Test-VersionFormat {
    param([string]$Ver)
    
    if ([string]::IsNullOrEmpty($Ver)) {
        return $true  # Empty is ok, will use latest
    }
    
    # Check for path traversal attempts
    if ($Ver -match '\.\.|\\/|/') {
        Write-ColorOutput "Invalid version format: contains path traversal characters" "Error"
        exit 1
    }
    
    # Validate version format: must be semver-like (e.g., 0.1.0, 1.2.3-beta, 0.0.4-alpha)
    if ($Ver -notmatch '^\d+\.\d+\.\d+(-[a-zA-Z0-9]+)?$') {
        Write-ColorOutput "Invalid version format: $Ver" "Error"
        Write-ColorOutput "Expected format: X.Y.Z or X.Y.Z-suffix (e.g., 0.1.0, 1.2.3-beta)" "Error"
        exit 1
    }
    
    return $true
}

# Verify SHA256 checksum (#3057)
function Test-FileChecksum {
    param(
        [string]$FilePath,
        [string]$ExpectedHash
    )
    
    Write-ColorOutput "Verifying checksum..."
    
    try {
        $actualHash = (Get-FileHash -Path $FilePath -Algorithm SHA256).Hash.ToLower()
        $expectedHash = $ExpectedHash.Trim().ToLower()
        
        if ($actualHash -ne $expectedHash) {
            Write-ColorOutput "Checksum verification failed!" "Error"
            Write-ColorOutput "Expected: $expectedHash" "Error"
            Write-ColorOutput "Actual:   $actualHash" "Error"
            return $false
        }
        
        Write-ColorOutput "Checksum verified" "Success"
        return $true
    }
    catch {
        Write-ColorOutput "Failed to calculate checksum: $_" "Warning"
        return $false
    }
}

function Get-LatestVersion {
    $manifestUrl = "$BaseUrl/releases/manifest.json"
    
    try {
        $response = Invoke-RestMethod -Uri $manifestUrl -UseBasicParsing
        if ($response.stable -and $response.stable.version) {
            return $response.stable.version
        }
        
        Write-ColorOutput "Could not determine latest version from manifest" "Error"
        exit 1
    }
    catch {
        Write-ColorOutput "Failed to fetch version manifest: $_" "Error"
        exit 1
    }
}

function Install-Cortex {
    # Banner
    Write-Host ""
    Write-Host "  ____           _            " -ForegroundColor Cyan
    Write-Host " / ___|___  _ __| |_ _____  __" -ForegroundColor Cyan
    Write-Host "| |   / _ \| '__| __/ _ \ \/ /" -ForegroundColor Cyan
    Write-Host "| |__| (_) | |  | ||  __/>  < " -ForegroundColor Cyan
    Write-Host " \____\___/|_|   \__\___/_/\_\" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "Cortex CLI Installer for Windows"
    Write-Host "================================="
    Write-Host ""
    
    # Detect platform
    $platform = Get-Platform
    Write-ColorOutput "Detected platform: $platform"
    
    # Validate and determine version
    Test-VersionFormat -Ver $Version | Out-Null
    
    if ([string]::IsNullOrEmpty($Version)) {
        Write-ColorOutput "Fetching latest version..."
        $Version = Get-LatestVersion
    }
    
    Write-ColorOutput "Installing version: $Version"
    
    # Set up paths
    if ([string]::IsNullOrEmpty($InstallDir)) {
        $InstallDir = Join-Path $env:LOCALAPPDATA "Cortex"
    }
    $binDir = Join-Path $InstallDir "bin"
    
    $downloadUrl = "$BaseUrl/v1/assets/$platform/$Version/cortex.zip"
    $checksumUrl = "$BaseUrl/v1/assets/$platform/$Version/cortex.zip.sha256"
    
    # Create temp directory
    $tempDir = Join-Path $env:TEMP "cortex-install-$(Get-Random)"
    New-Item -ItemType Directory -Path $tempDir -Force | Out-Null
    
    try {
        $archivePath = Join-Path $tempDir "cortex.zip"
        
        # Download the archive
        Write-ColorOutput "Downloading from: $downloadUrl"
        try {
            Invoke-WebRequest -Uri $downloadUrl -OutFile $archivePath -UseBasicParsing
        }
        catch {
            Write-ColorOutput "Failed to download Cortex: $_" "Error"
            exit 1
        }
        
        # Download and verify checksum
        $checksumPath = Join-Path $tempDir "cortex.zip.sha256"
        $checksumVerified = $false
        
        try {
            Invoke-WebRequest -Uri $checksumUrl -OutFile $checksumPath -UseBasicParsing
            $expectedChecksum = (Get-Content $checksumPath -Raw).Trim().Split()[0]
            
            if (-not (Test-FileChecksum -FilePath $archivePath -ExpectedHash $expectedChecksum)) {
                Write-ColorOutput "Checksum verification failed. The download may be corrupted." "Error"
                exit 1
            }
            $checksumVerified = $true
        }
        catch {
            Write-ColorOutput "Could not download checksum file, skipping verification" "Warning"
        }
        
        # Create installation directory
        Write-ColorOutput "Installing to: $binDir"
        New-Item -ItemType Directory -Path $binDir -Force | Out-Null
        
        # Extract archive
        Write-ColorOutput "Extracting..."
        $extractDir = Join-Path $tempDir "extracted"
        Expand-Archive -Path $archivePath -DestinationPath $extractDir -Force
        
        # Find and install the binary
        $binaryPath = Get-ChildItem -Path $extractDir -Filter $BinaryName -Recurse | Select-Object -First 1
        
        if (-not $binaryPath) {
            Write-ColorOutput "Could not find $BinaryName in archive" "Error"
            exit 1
        }
        
        Copy-Item -Path $binaryPath.FullName -Destination (Join-Path $binDir $BinaryName) -Force
        
        Write-ColorOutput "Cortex $Version installed successfully!" "Success"
        Write-Host ""
        
        # Add to PATH instructions
        $currentPath = [Environment]::GetEnvironmentVariable("Path", "User")
        if ($currentPath -notlike "*$binDir*") {
            Write-ColorOutput "Add Cortex to your PATH by running:"
            Write-Host ""
            Write-Host "  [Environment]::SetEnvironmentVariable('Path', '$binDir;' + [Environment]::GetEnvironmentVariable('Path', 'User'), 'User')" -ForegroundColor White
            Write-Host ""
            Write-ColorOutput "Or add it manually via System Properties > Environment Variables"
            Write-Host ""
            
            # Offer to add to PATH automatically
            $addToPath = Read-Host "Would you like to add Cortex to your PATH now? (y/N)"
            if ($addToPath -eq 'y' -or $addToPath -eq 'Y') {
                [Environment]::SetEnvironmentVariable("Path", "$binDir;$currentPath", "User")
                Write-ColorOutput "Added to PATH. Please restart your terminal." "Success"
            }
        }
        
        Write-ColorOutput "Run 'cortex --help' to get started"
    }
    finally {
        # Clean up temp directory
        if (Test-Path $tempDir) {
            Remove-Item -Path $tempDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

# Run installation
Install-Cortex
