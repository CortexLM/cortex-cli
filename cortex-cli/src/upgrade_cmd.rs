//! Upgrade command - check for and install updates.
//!
//! Provides functionality to:
//! - Check for latest version on GitHub releases
//! - Download and replace binary
//! - Support specific version targeting
//! - Show changelog
//!
//! The GitHub repository URL can be configured via:
//! - `cortex_UPGRADE_REPO` environment variable (format: "owner/repo")
//! - Command line `--repo` flag
//! - Defaults to the official Cortex repository

use anyhow::{Context, Result, bail};
use clap::Parser;
use std::path::PathBuf;

// ============================================================================
// Configuration Constants
// ============================================================================

/// Default GitHub repository for Cortex releases (owner/repo format)
const DEFAULT_GITHUB_REPO: &str = "CortexLM/Cortex";

/// Environment variable name for custom GitHub repository
const GITHUB_REPO_ENV_VAR: &str = "cortex_UPGRADE_REPO";

/// Get the configured GitHub repository (owner/repo format).
///
/// Resolution order:
/// 1. Explicit repo parameter (from CLI flag)
/// 2. `cortex_UPGRADE_REPO` environment variable
/// 3. Default repository
fn get_github_repo(explicit_repo: Option<&str>) -> String {
    if let Some(repo) = explicit_repo {
        return repo.to_string();
    }

    if let Ok(repo) = std::env::var(GITHUB_REPO_ENV_VAR)
        && !repo.is_empty()
        && repo.contains('/')
    {
        return repo;
    }

    DEFAULT_GITHUB_REPO.to_string()
}

/// Build the GitHub API URL for releases endpoint
fn github_releases_url(repo: &str) -> String {
    format!("https://api.github.com/repos/{}/releases", repo)
}

/// Build the GitHub releases page URL for display to users
fn github_releases_page_url(repo: &str) -> String {
    format!("https://github.com/{}/releases", repo)
}

/// Create the shared HTTP client for upgrade operations.
fn create_upgrade_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent("Cortex-cli")
        .timeout(std::time::Duration::from_secs(30))
        .build()
}

// ============================================================================
// CLI Definitions
// ============================================================================

/// Upgrade CLI.
#[derive(Debug, Parser)]
pub struct UpgradeCli {
    /// Target version to upgrade to (e.g., "1.2.0" or "v1.2.0")
    /// If not specified, upgrades to the latest version.
    #[arg(value_name = "VERSION")]
    pub version: Option<String>,

    /// Only check for updates without installing
    #[arg(long, short = 'c')]
    pub check: bool,

    /// Show changelog for the target version
    #[arg(long)]
    pub changelog: bool,

    /// Force upgrade even if already on the target version
    #[arg(long, short = 'f')]
    pub force: bool,

    /// Skip confirmation prompts
    #[arg(long, short = 'y')]
    pub yes: bool,

    /// Custom GitHub repository (owner/repo format, e.g., "myorg/Cortex-fork")
    /// Can also be set via cortex_UPGRADE_REPO environment variable.
    #[arg(long, value_name = "OWNER/REPO")]
    pub repo: Option<String>,
}

/// GitHub release information.
#[derive(Debug, serde::Deserialize)]
struct GitHubRelease {
    tag_name: String,
    name: String,
    body: Option<String>,
    prerelease: bool,
    published_at: String,
    assets: Vec<GitHubAsset>,
}

/// GitHub release asset.
#[derive(Debug, serde::Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// Version comparison result.
#[derive(Debug, PartialEq)]
enum VersionCompare {
    Newer,
    Same,
    Older,
}

impl UpgradeCli {
    /// Run the upgrade command.
    pub async fn run(self) -> Result<()> {
        let current_version = env!("CARGO_PKG_VERSION");

        // Resolve the GitHub repository to use
        let github_repo = get_github_repo(self.repo.as_deref());

        // Create a single HTTP client for all upgrade operations
        let client = create_upgrade_client().context("Failed to create HTTP client")?;

        println!("Cortex CLI Upgrade");
        println!("{}", "=".repeat(40));
        println!("Current version: v{current_version}");

        // Show which repository we're using if non-default
        if github_repo != DEFAULT_GITHUB_REPO {
            println!("Using repository: {}", github_repo);
        }

        // Check for latest version or specific version
        let target_version = if let Some(ref v) = self.version {
            normalize_version(v)
        } else {
            println!("\nChecking for updates...");
            match get_latest_release(&client, &github_repo).await {
                Ok(release) => normalize_version(&release.tag_name),
                Err(e) => {
                    eprintln!("Failed to check for updates: {e}");
                    eprintln!(
                        "\nTip: Check {} manually.",
                        github_releases_page_url(&github_repo)
                    );
                    return Ok(());
                }
            }
        };

        let comparison = compare_versions(current_version, &target_version);

        match comparison {
            VersionCompare::Same => {
                println!("\n✓ You are already on the latest version (v{target_version}).");
                if self.force {
                    println!("  (forcing reinstall due to --force flag)");
                }
            }
            VersionCompare::Newer => {
                println!("\n→ Update available: v{current_version} → v{target_version}");
            }
            VersionCompare::Older => {
                println!("\n↓ Downgrade requested: v{current_version} → v{target_version}");
            }
        }

        // Show changelog if requested
        if self.changelog {
            println!("\nChangelog for v{target_version}:");
            println!("{}", "-".repeat(40));
            match get_release_changelog(&client, &github_repo, &target_version).await {
                Ok(changelog) => println!("{changelog}"),
                Err(e) => println!("(Could not fetch changelog: {e})"),
            }
        }

        // If already on latest version and not forcing, stop here after showing changelog
        if comparison == VersionCompare::Same && !self.force {
            return Ok(());
        }

        // If check-only mode, stop here
        if self.check {
            println!("\nRun `Cortex upgrade` to install this version.");
            return Ok(());
        }

        // Confirm before proceeding
        if !self.yes && !self.force {
            println!("\nProceed with upgrade? [y/N]");
            let mut input = String::new();
            std::io::stdin().read_line(&mut input)?;
            if !input.trim().eq_ignore_ascii_case("y") {
                println!("Upgrade cancelled.");
                return Ok(());
            }
        }

        // Perform the upgrade (or reinstall if same version with --force)
        let is_reinstall = comparison == VersionCompare::Same;
        perform_upgrade(&client, &github_repo, &target_version, is_reinstall).await
    }
}

/// Normalize version string (remove 'v' prefix if present).
fn normalize_version(v: &str) -> String {
    v.trim_start_matches('v').to_string()
}

/// Compare two version strings.
fn compare_versions(current: &str, target: &str) -> VersionCompare {
    let parse = |v: &str| -> Vec<u32> { v.split('.').filter_map(|s| s.parse().ok()).collect() };

    let current_parts = parse(current);
    let target_parts = parse(target);

    for (c, t) in current_parts.iter().zip(target_parts.iter()) {
        match c.cmp(t) {
            std::cmp::Ordering::Less => return VersionCompare::Newer,
            std::cmp::Ordering::Greater => return VersionCompare::Older,
            std::cmp::Ordering::Equal => continue,
        }
    }

    // Handle different length versions (e.g., 1.0 vs 1.0.1)
    match current_parts.len().cmp(&target_parts.len()) {
        std::cmp::Ordering::Less => VersionCompare::Newer,
        std::cmp::Ordering::Greater => VersionCompare::Older,
        std::cmp::Ordering::Equal => VersionCompare::Same,
    }
}

/// Get the latest release from GitHub.
async fn get_latest_release(client: &reqwest::Client, repo: &str) -> Result<GitHubRelease> {
    let url = format!("{}/latest", github_releases_url(repo));
    let response = client
        .get(&url)
        .send()
        .await
        .context("Failed to fetch latest release")?;

    if !response.status().is_success() {
        bail!("GitHub API returned status: {}", response.status());
    }

    let release: GitHubRelease = response
        .json()
        .await
        .context("Failed to parse release data")?;

    Ok(release)
}

/// Get changelog for a specific version.
async fn get_release_changelog(
    client: &reqwest::Client,
    repo: &str,
    version: &str,
) -> Result<String> {
    let tag = format!("v{version}");
    let url = format!("{}/tags/{}", github_releases_url(repo), tag);

    let response = client.get(&url).send().await?;

    if !response.status().is_success() {
        bail!("Release v{version} not found");
    }

    let release: GitHubRelease = response.json().await?;

    Ok(release
        .body
        .unwrap_or_else(|| "No changelog available.".to_string()))
}

/// Get a release by version tag.
async fn get_release(client: &reqwest::Client, repo: &str, version: &str) -> Result<GitHubRelease> {
    let tag = format!("v{version}");
    let url = format!("{}/tags/{}", github_releases_url(repo), tag);

    let response = client.get(&url).send().await?;

    if !response.status().is_success() {
        bail!("Release v{version} not found");
    }

    let release: GitHubRelease = response.json().await?;
    Ok(release)
}

/// Perform the actual upgrade.
///
/// # Arguments
/// * `client` - HTTP client for API requests
/// * `repo` - GitHub repository (owner/repo format)
/// * `version` - Target version to install
/// * `is_reinstall` - Whether this is a reinstall of the same version (via --force)
async fn perform_upgrade(
    client: &reqwest::Client,
    repo: &str,
    version: &str,
    is_reinstall: bool,
) -> Result<()> {
    if is_reinstall {
        println!("\nReinstalling v{version}...");
    } else {
        println!("\nDownloading v{version}...");
    }

    let release = get_release(client, repo, version).await?;

    // Determine the correct asset for this platform
    let asset_name = get_platform_asset_name();
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.contains(&asset_name))
        .ok_or_else(|| anyhow::anyhow!("No download available for this platform ({asset_name})"))?;

    println!("  Asset: {}", asset.name);
    println!("  Size: {} bytes", asset.size);

    // Download the asset
    let response = client.get(&asset.browser_download_url).send().await?;

    if !response.status().is_success() {
        bail!("Failed to download: {}", response.status());
    }

    let bytes = response.bytes().await?;
    println!("  Downloaded {} bytes", bytes.len());

    // Get the current executable path
    let current_exe = std::env::current_exe().context("Failed to get current executable path")?;

    // Create a backup
    let backup_path = current_exe.with_extension("old");
    println!("\nCreating backup at: {}", backup_path.display());

    // On Windows, we need to rename the current exe first
    #[cfg(windows)]
    {
        if backup_path.exists() {
            std::fs::remove_file(&backup_path)?;
        }
        std::fs::rename(&current_exe, &backup_path)?;
    }

    // Write the new binary
    let temp_path = get_temp_download_path(&asset.name);
    std::fs::write(&temp_path, &bytes).context("Failed to write downloaded file")?;

    // Extract if it's an archive
    if asset.name.ends_with(".zip") {
        println!("Extracting archive...");
        extract_zip(&temp_path, &current_exe)?;
    } else if asset.name.ends_with(".tar.gz") || asset.name.ends_with(".tgz") {
        println!("Extracting archive...");
        extract_tar_gz(&temp_path, &current_exe)?;
    } else {
        // Direct binary - just move it
        #[cfg(not(windows))]
        {
            std::fs::copy(&temp_path, &current_exe)?;
            // Make executable on Unix
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&current_exe)?.permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&current_exe, perms)?;
            }
        }
        #[cfg(windows)]
        {
            std::fs::copy(&temp_path, &current_exe)?;
        }
    }

    // Clean up temp file
    let _ = std::fs::remove_file(&temp_path);

    if is_reinstall {
        println!("\n✓ Successfully reinstalled v{version}!");
    } else {
        println!("\n✓ Successfully upgraded to v{version}!");
    }
    println!("  Run `Cortex --version` to verify.");

    // On Windows, remind user that old backup can be removed
    #[cfg(windows)]
    if backup_path.exists() {
        println!("\n  Backup saved at: {}", backup_path.display());
        println!("  You can delete it after verifying the upgrade works.");
    }

    Ok(())
}

/// Get the platform-specific asset name pattern.
fn get_platform_asset_name() -> String {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };

    let arch = if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    };

    format!("{os}-{arch}")
}

/// Get a temporary path for downloading.
fn get_temp_download_path(name: &str) -> PathBuf {
    let temp_dir = std::env::temp_dir();
    temp_dir.join(format!("Cortex-upgrade-{name}"))
}

/// Extract a zip file.
fn extract_zip(zip_path: &PathBuf, target_exe: &PathBuf) -> Result<()> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    // Find the Cortex binary in the archive
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name();

        if name.ends_with("Cortex") || name.ends_with("Cortex.exe") {
            let mut outfile = std::fs::File::create(target_exe)?;
            std::io::copy(&mut file, &mut outfile)?;

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(target_exe)?.permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(target_exe, perms)?;
            }

            return Ok(());
        }
    }

    bail!("Could not find Cortex binary in archive")
}

/// Extract a tar.gz file.
fn extract_tar_gz(tar_path: &PathBuf, target_exe: &PathBuf) -> Result<()> {
    use flate2::read::GzDecoder;
    use tar::Archive;

    let file = std::fs::File::open(tar_path)?;
    let gz = GzDecoder::new(file);
    let mut archive = Archive::new(gz);

    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?;
        let name = path.to_string_lossy();

        if name.ends_with("Cortex") || name.ends_with("Cortex.exe") {
            entry.unpack(target_exe)?;

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(target_exe)?.permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(target_exe, perms)?;
            }

            return Ok(());
        }
    }

    bail!("Could not find Cortex binary in archive")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_version() {
        assert_eq!(normalize_version("v1.2.3"), "1.2.3");
        assert_eq!(normalize_version("1.2.3"), "1.2.3");
        assert_eq!(normalize_version("v0.1.0"), "0.1.0");
    }

    #[test]
    fn test_compare_versions() {
        assert_eq!(compare_versions("1.0.0", "1.0.0"), VersionCompare::Same);
        assert_eq!(compare_versions("1.0.0", "1.0.1"), VersionCompare::Newer);
        assert_eq!(compare_versions("1.0.1", "1.0.0"), VersionCompare::Older);
        assert_eq!(compare_versions("1.0.0", "2.0.0"), VersionCompare::Newer);
        assert_eq!(compare_versions("2.0.0", "1.0.0"), VersionCompare::Older);
        assert_eq!(compare_versions("1.0", "1.0.1"), VersionCompare::Newer);
    }

    #[test]
    fn test_get_github_repo_explicit() {
        // Explicit repo takes highest priority
        assert_eq!(get_github_repo(Some("myorg/myrepo")), "myorg/myrepo");
    }

    #[test]
    fn test_get_github_repo_default() {
        // When no explicit repo and no env var, use default
        // Note: This test assumes cortex_UPGRADE_REPO is not set
        // SAFETY: This is test code running in a single-threaded test context.
        // No other threads are concurrently accessing this environment variable.
        unsafe {
            std::env::remove_var(GITHUB_REPO_ENV_VAR);
        }
        assert_eq!(get_github_repo(None), DEFAULT_GITHUB_REPO);
    }

    #[test]
    fn test_github_releases_url() {
        assert_eq!(
            github_releases_url("owner/repo"),
            "https://api.github.com/repos/owner/repo/releases"
        );
        assert_eq!(
            github_releases_url("CortexLM/Cortex"),
            "https://api.github.com/repos/CortexLM/Cortex/releases"
        );
    }

    #[test]
    fn test_github_releases_page_url() {
        assert_eq!(
            github_releases_page_url("owner/repo"),
            "https://github.com/owner/repo/releases"
        );
    }
}
