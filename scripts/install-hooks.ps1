# Install git hooks for Cortex CLI development (Windows)

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Split-Path -Parent $ScriptDir
$HooksDir = Join-Path $RepoRoot ".github\hooks"
$GitHooksDir = Join-Path $RepoRoot ".git\hooks"

Write-Host "Installing git hooks..."

# Copy hooks (Windows doesn't support symlinks easily)
Copy-Item -Path (Join-Path $HooksDir "pre-commit") -Destination (Join-Path $GitHooksDir "pre-commit") -Force
Copy-Item -Path (Join-Path $HooksDir "pre-push") -Destination (Join-Path $GitHooksDir "pre-push") -Force

Write-Host "Git hooks installed successfully!"
Write-Host ""
Write-Host "Hooks installed:"
Write-Host "  - pre-commit: Runs cargo fmt check"
Write-Host "  - pre-push: Runs cargo fmt, clippy, and check"
