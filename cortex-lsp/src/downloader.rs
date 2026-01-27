//! LSP server downloader for auto-downloading language servers from GitHub releases.

#![allow(
    clippy::collapsible_else_if,
    clippy::redundant_closure,
    clippy::useless_format,
    clippy::double_ended_iterator_last,
    clippy::io_other_error
)]

use crate::{LspError, Result};
use reqwest::Client;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tracing::{debug, info};

/// Default directory for storing LSP servers.
const LSP_SERVERS_DIR: &str = ".cortex/lsp-servers";

/// Progress callback type for download progress reporting.
pub type ProgressCallback = Box<dyn Fn(u64, u64) + Send + Sync>;

/// Installation method for LSP servers.
#[derive(Debug, Clone)]
pub enum InstallMethod {
    /// Download from GitHub releases.
    GitHubRelease {
        /// GitHub owner/repo.
        repo: String,
        /// Asset name pattern for the release.
        asset_pattern: String,
        /// Whether the asset is an archive (zip/tar.gz).
        is_archive: bool,
        /// Path within archive to the binary (if is_archive is true).
        archive_binary_path: Option<String>,
    },
    /// Install via npm.
    Npm {
        /// npm package name.
        package: String,
        /// Binary name (command to run after install).
        binary_name: String,
    },
    /// Download from a custom URL pattern.
    CustomUrl {
        /// URL pattern (supports {version}, {os}, {arch}).
        url_pattern: String,
        /// Whether the download is an archive.
        is_archive: bool,
        /// Path within archive to the binary.
        archive_binary_path: Option<String>,
    },
}

/// Downloadable LSP server definition.
#[derive(Debug, Clone)]
pub struct DownloadableServer {
    /// Server identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// GitHub owner/repo (kept for backward compatibility).
    pub github_repo: String,
    /// Binary name pattern (supports {version}, {os}, {arch}).
    pub binary_pattern: String,
    /// Asset name pattern for the release.
    pub asset_pattern: String,
    /// Whether the asset is an archive (zip/tar.gz).
    pub is_archive: bool,
    /// Path within archive to the binary (if is_archive is true).
    pub archive_binary_path: Option<String>,
    /// Installation method (optional, defaults to GitHub release).
    pub install_method: Option<InstallMethod>,
}

/// User-Agent for HTTP requests
const USER_AGENT: &str = concat!("cortex-cli/", env!("CARGO_PKG_VERSION"));

/// Default timeout for HTTP requests (30 seconds)
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Create an HTTP client with proper configuration
fn create_http_client() -> std::result::Result<Client, String> {
    Client::builder()
        .user_agent(USER_AGENT)
        .timeout(DEFAULT_TIMEOUT)
        .tcp_nodelay(true)
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))
}

/// GitHub release API response.
#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubAsset>,
}

/// GitHub release asset.
#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// LSP server downloader.
pub struct LspDownloader {
    /// Base directory for storing servers.
    base_dir: PathBuf,
    /// HTTP client for downloads.
    client: reqwest::Client,
}

impl LspDownloader {
    /// Create a new downloader.
    pub fn new() -> Result<Self> {
        let home = dirs::home_dir()
            .ok_or_else(|| LspError::StartFailed("Could not determine home directory".into()))?;
        let base_dir = home.join(LSP_SERVERS_DIR);

        let client = create_http_client()
            .map_err(|e| LspError::Communication(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { base_dir, client })
    }

    /// Create a downloader with a custom base directory.
    pub fn with_base_dir(base_dir: impl Into<PathBuf>) -> Result<Self> {
        let base_dir = base_dir.into();
        let client = create_http_client()
            .map_err(|e| LspError::Communication(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { base_dir, client })
    }

    /// Get the base directory for LSP servers.
    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    /// Check if a server is already downloaded.
    pub async fn is_installed(&self, server_id: &str) -> bool {
        let server_dir = self.base_dir.join(server_id);
        server_dir.exists()
    }

    /// Get the path to a server's binary.
    pub fn get_binary_path(&self, server: &DownloadableServer) -> PathBuf {
        let binary_name = self.resolve_pattern(&server.binary_pattern, "latest");
        self.base_dir.join(&server.id).join(binary_name)
    }

    /// Download a server if not already installed.
    pub async fn ensure_installed(&self, server: &DownloadableServer) -> Result<PathBuf> {
        self.ensure_installed_with_progress(server, None).await
    }

    /// Download a server if not already installed with progress reporting.
    pub async fn ensure_installed_with_progress(
        &self,
        server: &DownloadableServer,
        progress: Option<ProgressCallback>,
    ) -> Result<PathBuf> {
        let binary_path = self.get_binary_path(server);

        if binary_path.exists() {
            debug!(
                "Server {} already installed at {:?}",
                server.id, binary_path
            );
            return Ok(binary_path);
        }

        // Check installation method
        if let Some(ref method) = server.install_method {
            match method {
                InstallMethod::Npm {
                    package,
                    binary_name,
                } => {
                    info!("Installing {} via npm...", server.name);
                    return self.install_npm_server(package, binary_name).await;
                }
                InstallMethod::CustomUrl {
                    url_pattern,
                    is_archive,
                    archive_binary_path,
                } => {
                    info!("Downloading {} from custom URL...", server.name);
                    return self
                        .download_from_custom_url(
                            server,
                            url_pattern,
                            *is_archive,
                            archive_binary_path.clone(),
                            progress,
                        )
                        .await;
                }
                InstallMethod::GitHubRelease { .. } => {
                    // Fall through to GitHub release handling
                }
            }
        }

        info!("Downloading {} from {}...", server.name, server.github_repo);
        self.download_server_with_progress(server, progress).await
    }

    /// Download a server from GitHub releases.
    pub async fn download_server(&self, server: &DownloadableServer) -> Result<PathBuf> {
        self.download_server_with_progress(server, None).await
    }

    /// Download a server from GitHub releases with progress reporting.
    pub async fn download_server_with_progress(
        &self,
        server: &DownloadableServer,
        progress: Option<ProgressCallback>,
    ) -> Result<PathBuf> {
        // Ensure base directory exists
        let server_dir = self.base_dir.join(&server.id);
        fs::create_dir_all(&server_dir)
            .await
            .map_err(|e| LspError::Io(e))?;

        // Fetch latest release info
        let release = self.fetch_latest_release(&server.github_repo).await?;
        let version = release.tag_name.trim_start_matches('v').to_string();

        // Find matching asset
        let asset_pattern = self.resolve_pattern(&server.asset_pattern, &version);
        let asset = release
            .assets
            .iter()
            .find(|a| Self::matches_pattern(&a.name, &asset_pattern))
            .ok_or_else(|| {
                LspError::ServerNotFound(format!(
                    "No matching asset found for pattern: {} (available: {:?})",
                    asset_pattern,
                    release.assets.iter().map(|a| &a.name).collect::<Vec<_>>()
                ))
            })?;

        info!("Downloading asset: {}", asset.name);

        // Download the asset
        let download_path = server_dir.join(&asset.name);
        self.download_file_with_progress(&asset.browser_download_url, &download_path, progress)
            .await?;

        // Extract if it's an archive
        let binary_path = if server.is_archive {
            self.extract_archive(&download_path, &server_dir, server)
                .await?
        } else {
            // Just rename/move the binary
            let binary_name = self.resolve_pattern(&server.binary_pattern, &version);
            let final_path = server_dir.join(&binary_name);
            fs::rename(&download_path, &final_path)
                .await
                .map_err(|e| LspError::Io(e))?;
            final_path
        };

        // Make executable on Unix
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&binary_path)
                .await
                .map_err(|e| LspError::Io(e))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&binary_path, perms)
                .await
                .map_err(|e| LspError::Io(e))?;
        }

        info!(
            "Successfully installed {} at {:?}",
            server.name, binary_path
        );
        Ok(binary_path)
    }

    /// Install a server via npm.
    async fn install_npm_server(&self, package: &str, binary_name: &str) -> Result<PathBuf> {
        // Check if npm is available
        let npm_available = Command::new("npm")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false);

        if !npm_available {
            return Err(LspError::StartFailed(
                "npm is not installed. Please install Node.js and npm to use this language server."
                    .into(),
            ));
        }

        info!("Installing {} via npm (this may take a moment)...", package);

        // Install globally
        let status = Command::new("npm")
            .args(["install", "-g", package])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .status()
            .await
            .map_err(|e| LspError::StartFailed(format!("Failed to run npm install: {}", e)))?;

        if !status.success() {
            return Err(LspError::StartFailed(format!(
                "npm install -g {} failed with exit code: {:?}",
                package,
                status.code()
            )));
        }

        // Find the installed binary
        let which_cmd = if cfg!(windows) { "where" } else { "which" };
        let output = Command::new(which_cmd)
            .arg(binary_name)
            .output()
            .await
            .map_err(|e| {
                LspError::StartFailed(format!("Failed to locate installed binary: {}", e))
            })?;

        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();

            if !path.is_empty() {
                info!("Successfully installed {} at {}", package, path);
                return Ok(PathBuf::from(path));
            }
        }

        // Fallback: try common npm global paths
        let binary_path = self.find_npm_binary(binary_name).await?;
        info!("Successfully installed {} at {:?}", package, binary_path);
        Ok(binary_path)
    }

    /// Find an npm binary in common locations.
    async fn find_npm_binary(&self, binary_name: &str) -> Result<PathBuf> {
        // Try npm bin -g to get global bin directory
        let output = Command::new("npm").args(["bin", "-g"]).output().await.ok();

        if let Some(output) = output {
            if output.status.success() {
                let bin_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let binary_path = PathBuf::from(&bin_dir).join(if cfg!(windows) {
                    format!("{}.cmd", binary_name)
                } else {
                    binary_name.to_string()
                });

                if binary_path.exists() {
                    return Ok(binary_path);
                }
            }
        }

        Err(LspError::ServerNotFound(format!(
            "Could not find {} after npm installation. Try running 'npm install -g {}' manually.",
            binary_name, binary_name
        )))
    }

    /// Download from a custom URL.
    async fn download_from_custom_url(
        &self,
        server: &DownloadableServer,
        url_pattern: &str,
        is_archive: bool,
        archive_binary_path: Option<String>,
        progress: Option<ProgressCallback>,
    ) -> Result<PathBuf> {
        let server_dir = self.base_dir.join(&server.id);
        fs::create_dir_all(&server_dir)
            .await
            .map_err(|e| LspError::Io(e))?;

        let url = self.resolve_pattern(url_pattern, "latest");
        let file_name = url.split('/').last().unwrap_or("download");
        let download_path = server_dir.join(file_name);

        info!("Downloading from: {}", url);
        self.download_file_with_progress(&url, &download_path, progress)
            .await?;

        let binary_path = if is_archive {
            let temp_server = DownloadableServer {
                id: server.id.clone(),
                name: server.name.clone(),
                github_repo: server.github_repo.clone(),
                binary_pattern: server.binary_pattern.clone(),
                asset_pattern: server.asset_pattern.clone(),
                is_archive: true,
                archive_binary_path,
                install_method: None,
            };
            self.extract_archive(&download_path, &server_dir, &temp_server)
                .await?
        } else {
            let binary_name = self.resolve_pattern(&server.binary_pattern, "latest");
            let final_path = server_dir.join(&binary_name);
            fs::rename(&download_path, &final_path)
                .await
                .map_err(|e| LspError::Io(e))?;
            final_path
        };

        // Make executable on Unix
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&binary_path)
                .await
                .map_err(|e| LspError::Io(e))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&binary_path, perms)
                .await
                .map_err(|e| LspError::Io(e))?;
        }

        info!(
            "Successfully installed {} at {:?}",
            server.name, binary_path
        );
        Ok(binary_path)
    }

    /// Fetch the latest release from GitHub.
    async fn fetch_latest_release(&self, repo: &str) -> Result<GitHubRelease> {
        let url = format!("https://api.github.com/repos/{}/releases/latest", repo);

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| LspError::Communication(format!("Failed to fetch release: {}", e)))?;

        if !response.status().is_success() {
            return Err(LspError::Communication(format!(
                "GitHub API returned status: {}",
                response.status()
            )));
        }

        response
            .json()
            .await
            .map_err(|e| LspError::Communication(format!("Failed to parse release JSON: {}", e)))
    }

    /// Download a file from a URL.
    #[allow(dead_code)]
    async fn download_file(&self, url: &str, path: &Path) -> Result<()> {
        self.download_file_with_progress(url, path, None).await
    }

    /// Download a file from a URL with progress reporting.
    async fn download_file_with_progress(
        &self,
        url: &str,
        path: &Path,
        progress: Option<ProgressCallback>,
    ) -> Result<()> {
        use futures::StreamExt;

        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| LspError::Communication(format!("Failed to download: {}", e)))?;

        if !response.status().is_success() {
            return Err(LspError::Communication(format!(
                "Download failed with status: {}",
                response.status()
            )));
        }

        let total_size = response.content_length().unwrap_or(0);
        let mut downloaded: u64 = 0;

        let mut file = fs::File::create(path).await.map_err(|e| LspError::Io(e))?;

        let mut stream = response.bytes_stream();

        while let Some(chunk) = stream.next().await {
            let chunk = chunk
                .map_err(|e| LspError::Communication(format!("Failed to read chunk: {}", e)))?;

            file.write_all(&chunk).await.map_err(|e| LspError::Io(e))?;

            downloaded += chunk.len() as u64;

            if let Some(ref cb) = progress {
                cb(downloaded, total_size);
            }
        }

        // Log download size for large files
        if total_size > 10 * 1024 * 1024 {
            info!("Downloaded {:.1} MB", total_size as f64 / (1024.0 * 1024.0));
        }

        Ok(())
    }

    /// Extract an archive and return the path to the binary.
    async fn extract_archive(
        &self,
        archive_path: &Path,
        dest_dir: &Path,
        server: &DownloadableServer,
    ) -> Result<PathBuf> {
        let archive_name = archive_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        if archive_name.ends_with(".zip") {
            self.extract_zip(archive_path, dest_dir).await?;
        } else if archive_name.ends_with(".tar.gz") || archive_name.ends_with(".tgz") {
            self.extract_tar_gz(archive_path, dest_dir).await?;
        } else if archive_name.ends_with(".tar.xz") || archive_name.ends_with(".txz") {
            self.extract_tar_xz(archive_path, dest_dir).await?;
        } else {
            return Err(LspError::Communication(format!(
                "Unsupported archive format: {}",
                archive_name
            )));
        }

        // Clean up the archive
        let _ = fs::remove_file(archive_path).await;

        // Find the binary
        if let Some(ref binary_subpath) = server.archive_binary_path {
            let binary_path = dest_dir.join(binary_subpath);
            if binary_path.exists() {
                return Ok(binary_path);
            }
        }

        // Try to find the binary by pattern
        let binary_name = self.resolve_pattern(&server.binary_pattern, "latest");
        let binary_path = dest_dir.join(&binary_name);
        if binary_path.exists() {
            return Ok(binary_path);
        }

        // Search for the binary in subdirectories
        if let Some(path) = self.find_binary_recursive(dest_dir, &binary_name).await? {
            return Ok(path);
        }

        Err(LspError::ServerNotFound(format!(
            "Could not find binary {} in extracted archive",
            binary_name
        )))
    }

    /// Validate that a path does not escape the destination directory.
    /// Prevents ZIP slip / path traversal attacks.
    fn validate_path_safe(
        dest_dir: &Path,
        entry_name: &str,
    ) -> std::result::Result<PathBuf, String> {
        // Reject paths with null bytes
        if entry_name.contains('\0') {
            return Err("Path contains null byte".to_string());
        }

        // Reject absolute paths
        let entry_path = std::path::Path::new(entry_name);
        if entry_path.is_absolute() {
            return Err(format!("Absolute path not allowed: {}", entry_name));
        }

        // Check for path traversal patterns
        for component in entry_path.components() {
            match component {
                std::path::Component::ParentDir => {
                    return Err(format!(
                        "Path traversal (parent directory) not allowed: {}",
                        entry_name
                    ));
                }
                std::path::Component::Prefix(_) => {
                    return Err(format!("Path prefix not allowed: {}", entry_name));
                }
                std::path::Component::RootDir => {
                    return Err(format!("Root directory not allowed: {}", entry_name));
                }
                _ => {}
            }
        }

        // Build the full path
        let full_path = dest_dir.join(entry_name);

        // Canonicalize destination to resolve any symlinks
        let canonical_dest = dest_dir
            .canonicalize()
            .unwrap_or_else(|_| dest_dir.to_path_buf());

        // For the full path, we can't canonicalize yet since it may not exist
        // Instead, we verify each component doesn't escape
        let mut current = canonical_dest.clone();
        for component in entry_path.components() {
            if let std::path::Component::Normal(name) = component {
                current = current.join(name);
            }
        }

        // Verify the resolved path is still under dest_dir
        // This handles edge cases with symlinks in the destination
        if !current.starts_with(&canonical_dest) {
            return Err(format!(
                "Path would escape destination directory: {}",
                entry_name
            ));
        }

        Ok(full_path)
    }

    /// Extract a ZIP archive.
    async fn extract_zip(&self, archive_path: &Path, dest_dir: &Path) -> Result<()> {
        let archive_path = archive_path.to_path_buf();
        let dest_dir = dest_dir.to_path_buf();

        tokio::task::spawn_blocking(move || {
            let file = std::fs::File::open(&archive_path)?;
            let mut archive = zip::ZipArchive::new(file)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

            for i in 0..archive.len() {
                let mut file = archive
                    .by_index(i)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

                let entry_name = file.name().to_string();

                // Validate path to prevent directory traversal
                let outpath = Self::validate_path_safe(&dest_dir, &entry_name)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;

                if entry_name.ends_with('/') {
                    std::fs::create_dir_all(&outpath)?;
                } else {
                    if let Some(parent) = outpath.parent() {
                        // Validate parent is also safe
                        if !parent.starts_with(&dest_dir) {
                            return Err(std::io::Error::new(
                                std::io::ErrorKind::InvalidInput,
                                format!(
                                    "Parent directory would escape destination: {}",
                                    entry_name
                                ),
                            ));
                        }
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut outfile = std::fs::File::create(&outpath)?;
                    std::io::copy(&mut file, &mut outfile)?;
                }
            }
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|e| LspError::Communication(format!("Join error: {}", e)))?
        .map_err(|e| LspError::Io(e))
    }

    /// Safely extract a tar archive with path validation.
    fn safe_tar_unpack<R: std::io::Read>(
        archive: &mut tar::Archive<R>,
        dest_dir: &Path,
    ) -> std::io::Result<()> {
        for entry_result in archive.entries()? {
            let mut entry = entry_result?;
            let entry_path = entry.path()?;
            let entry_name = entry_path.to_string_lossy().to_string();

            // Validate path to prevent directory traversal
            let outpath = Self::validate_path_safe(dest_dir, &entry_name)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;

            let entry_type = entry.header().entry_type();

            match entry_type {
                tar::EntryType::Directory => {
                    std::fs::create_dir_all(&outpath)?;
                }
                tar::EntryType::Regular | tar::EntryType::Continuous => {
                    if let Some(parent) = outpath.parent() {
                        if !parent.starts_with(dest_dir) {
                            return Err(std::io::Error::new(
                                std::io::ErrorKind::InvalidInput,
                                format!(
                                    "Parent directory would escape destination: {}",
                                    entry_name
                                ),
                            ));
                        }
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut outfile = std::fs::File::create(&outpath)?;
                    std::io::copy(&mut entry, &mut outfile)?;

                    // Preserve permissions on Unix
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        if let Ok(mode) = entry.header().mode() {
                            let perms = std::fs::Permissions::from_mode(mode);
                            let _ = std::fs::set_permissions(&outpath, perms);
                        }
                    }
                }
                tar::EntryType::Symlink | tar::EntryType::Link => {
                    // Skip symlinks and hard links for security
                    // They could be used for path traversal attacks
                    tracing::warn!(
                        "Skipping symlink/hardlink in archive for security: {}",
                        entry_name
                    );
                }
                _ => {
                    // Skip other entry types (block devices, char devices, fifos, etc.)
                }
            }
        }
        Ok(())
    }

    /// Extract a tar.gz archive.
    async fn extract_tar_gz(&self, archive_path: &Path, dest_dir: &Path) -> Result<()> {
        let archive_path = archive_path.to_path_buf();
        let dest_dir = dest_dir.to_path_buf();

        tokio::task::spawn_blocking(move || {
            let file = std::fs::File::open(&archive_path)?;
            let gz = flate2::read::GzDecoder::new(file);
            let mut archive = tar::Archive::new(gz);
            Self::safe_tar_unpack(&mut archive, &dest_dir)?;
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|e| LspError::Communication(format!("Join error: {}", e)))?
        .map_err(|e| LspError::Io(e))
    }

    /// Extract a tar.xz archive.
    async fn extract_tar_xz(&self, archive_path: &Path, dest_dir: &Path) -> Result<()> {
        let archive_path = archive_path.to_path_buf();
        let dest_dir = dest_dir.to_path_buf();

        tokio::task::spawn_blocking(move || {
            let file = std::fs::File::open(&archive_path)?;
            let xz = xz2::read::XzDecoder::new(file);
            let mut archive = tar::Archive::new(xz);
            Self::safe_tar_unpack(&mut archive, &dest_dir)?;
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|e| LspError::Communication(format!("Join error: {}", e)))?
        .map_err(|e| LspError::Io(e))
    }

    /// Find a binary recursively in a directory.
    async fn find_binary_recursive(
        &self,
        dir: &Path,
        binary_name: &str,
    ) -> Result<Option<PathBuf>> {
        let mut entries = fs::read_dir(dir).await.map_err(|e| LspError::Io(e))?;

        while let Some(entry) = entries.next_entry().await.map_err(|e| LspError::Io(e))? {
            let path = entry.path();
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

            if file_name == binary_name || file_name == format!("{}.exe", binary_name) {
                return Ok(Some(path));
            }

            if path.is_dir() {
                if let Some(found) =
                    Box::pin(self.find_binary_recursive(&path, binary_name)).await?
                {
                    return Ok(Some(found));
                }
            }
        }

        Ok(None)
    }

    /// Resolve a pattern with OS/arch/version placeholders.
    fn resolve_pattern(&self, pattern: &str, version: &str) -> String {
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

        let ext = if cfg!(target_os = "windows") {
            ".exe"
        } else {
            ""
        };

        pattern
            .replace("{version}", version)
            .replace("{os}", os)
            .replace("{arch}", arch)
            .replace("{ext}", ext)
    }

    /// Check if an asset name matches a pattern (supports wildcards).
    fn matches_pattern(name: &str, pattern: &str) -> bool {
        if pattern.contains('*') {
            let parts: Vec<&str> = pattern.split('*').collect();
            let mut remaining = name;

            for (i, part) in parts.iter().enumerate() {
                if part.is_empty() {
                    continue;
                }

                if i == 0 {
                    if !remaining.starts_with(part) {
                        return false;
                    }
                    remaining = &remaining[part.len()..];
                } else if i == parts.len() - 1 {
                    if !remaining.ends_with(part) {
                        return false;
                    }
                } else {
                    if let Some(pos) = remaining.find(part) {
                        remaining = &remaining[pos + part.len()..];
                    } else {
                        return false;
                    }
                }
            }
            true
        } else {
            name == pattern
        }
    }
}

impl Default for LspDownloader {
    fn default() -> Self {
        Self::new().expect("Failed to create LspDownloader")
    }
}

/// Predefined downloadable server configurations.
pub mod servers {
    use super::{DownloadableServer, InstallMethod};

    /// Gopls (Go language server).
    pub fn gopls() -> DownloadableServer {
        DownloadableServer {
            id: "gopls".to_string(),
            name: "gopls".to_string(),
            github_repo: "golang/tools".to_string(),
            binary_pattern: "gopls{ext}".to_string(),
            asset_pattern: "gopls.{os}-{arch}*".to_string(),
            is_archive: false,
            archive_binary_path: None,
            install_method: None,
        }
    }

    /// Rust Analyzer (Rust language server).
    pub fn rust_analyzer() -> DownloadableServer {
        let os_arch = if cfg!(target_os = "windows") {
            "x86_64-pc-windows-msvc"
        } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                "aarch64-apple-darwin"
            } else {
                "x86_64-apple-darwin"
            }
        } else {
            if cfg!(target_arch = "aarch64") {
                "aarch64-unknown-linux-gnu"
            } else {
                "x86_64-unknown-linux-gnu"
            }
        };

        DownloadableServer {
            id: "rust-analyzer".to_string(),
            name: "Rust Analyzer".to_string(),
            github_repo: "rust-lang/rust-analyzer".to_string(),
            binary_pattern: "rust-analyzer{ext}".to_string(),
            asset_pattern: format!("rust-analyzer-{}.gz", os_arch),
            is_archive: false, // It's a gzip, but we handle it specially
            archive_binary_path: None,
            install_method: None,
        }
    }

    /// Pyright (Python language server).
    pub fn pyright() -> DownloadableServer {
        DownloadableServer {
            id: "pyright".to_string(),
            name: "Pyright".to_string(),
            github_repo: "microsoft/pyright".to_string(),
            binary_pattern: "pyright-langserver{ext}".to_string(),
            asset_pattern: "pyright-*.tgz".to_string(),
            is_archive: true,
            archive_binary_path: Some("package/dist/pyright-langserver.js".to_string()),
            install_method: None,
        }
    }

    /// TypeScript Language Server.
    pub fn typescript_language_server() -> DownloadableServer {
        DownloadableServer {
            id: "typescript-language-server".to_string(),
            name: "TypeScript Language Server".to_string(),
            github_repo: "typescript-language-server/typescript-language-server".to_string(),
            binary_pattern: "typescript-language-server{ext}".to_string(),
            asset_pattern: "typescript-language-server-*.tgz".to_string(),
            is_archive: true,
            archive_binary_path: Some("package/lib/cli.mjs".to_string()),
            install_method: None,
        }
    }

    /// Vue Language Server (Volar).
    pub fn vue_language_server() -> DownloadableServer {
        DownloadableServer {
            id: "vue-language-server".to_string(),
            name: "Vue Language Server (Volar)".to_string(),
            github_repo: "vuejs/language-tools".to_string(),
            binary_pattern: "vue-language-server{ext}".to_string(),
            asset_pattern: "vue-language-server-*.tgz".to_string(),
            is_archive: true,
            archive_binary_path: Some("package/bin/vue-language-server.js".to_string()),
            install_method: None,
        }
    }

    /// Svelte Language Server.
    pub fn svelte_language_server() -> DownloadableServer {
        DownloadableServer {
            id: "svelte-language-server".to_string(),
            name: "Svelte Language Server".to_string(),
            github_repo: "sveltejs/language-tools".to_string(),
            binary_pattern: "svelteserver{ext}".to_string(),
            asset_pattern: "svelte-language-server-*.tgz".to_string(),
            is_archive: true,
            archive_binary_path: Some("package/bin/server.js".to_string()),
            install_method: None,
        }
    }

    /// Biome (JavaScript/TypeScript linter and formatter with LSP).
    pub fn biome() -> DownloadableServer {
        let os_arch = if cfg!(target_os = "windows") {
            "win32-x64"
        } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                "darwin-arm64"
            } else {
                "darwin-x64"
            }
        } else {
            if cfg!(target_arch = "aarch64") {
                "linux-arm64"
            } else {
                "linux-x64"
            }
        };

        DownloadableServer {
            id: "biome".to_string(),
            name: "Biome".to_string(),
            github_repo: "biomejs/biome".to_string(),
            binary_pattern: "biome{ext}".to_string(),
            asset_pattern: format!("biome-{}.zip", os_arch),
            is_archive: true,
            archive_binary_path: Some("biome".to_string()),
            install_method: None,
        }
    }

    // ============================================================
    // NEW SERVERS
    // ============================================================

    /// ZLS (Zig Language Server).
    pub fn zls() -> DownloadableServer {
        let os_arch = if cfg!(target_os = "windows") {
            "x86_64-windows"
        } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                "aarch64-macos"
            } else {
                "x86_64-macos"
            }
        } else {
            if cfg!(target_arch = "aarch64") {
                "aarch64-linux"
            } else {
                "x86_64-linux"
            }
        };

        DownloadableServer {
            id: "zls".to_string(),
            name: "ZLS (Zig Language Server)".to_string(),
            github_repo: "zigtools/zls".to_string(),
            binary_pattern: "zls{ext}".to_string(),
            asset_pattern: format!("zls-{}.tar.xz", os_arch),
            is_archive: true,
            archive_binary_path: Some("zls".to_string()),
            install_method: None,
        }
    }

    /// Clangd (C/C++ Language Server).
    pub fn clangd() -> DownloadableServer {
        let os_arch = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "mac"
        } else {
            "linux"
        };

        DownloadableServer {
            id: "clangd".to_string(),
            name: "clangd (C/C++ Language Server)".to_string(),
            github_repo: "clangd/clangd".to_string(),
            binary_pattern: "clangd{ext}".to_string(),
            asset_pattern: format!("clangd-{}-*.zip", os_arch),
            is_archive: true,
            archive_binary_path: Some(if cfg!(target_os = "windows") {
                "clangd_*/bin/clangd.exe".to_string()
            } else {
                "clangd_*/bin/clangd".to_string()
            }),
            install_method: None,
        }
    }

    /// Lua Language Server.
    pub fn lua_language_server() -> DownloadableServer {
        let os_arch = if cfg!(target_os = "windows") {
            "win32-x64"
        } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                "darwin-arm64"
            } else {
                "darwin-x64"
            }
        } else {
            if cfg!(target_arch = "aarch64") {
                "linux-arm64"
            } else {
                "linux-x64"
            }
        };

        DownloadableServer {
            id: "lua-language-server".to_string(),
            name: "Lua Language Server".to_string(),
            github_repo: "LuaLS/lua-language-server".to_string(),
            binary_pattern: if cfg!(target_os = "windows") {
                "lua-language-server.exe".to_string()
            } else {
                "lua-language-server".to_string()
            },
            asset_pattern: format!("lua-language-server-*-{}.tar.gz", os_arch),
            is_archive: true,
            archive_binary_path: Some("bin/lua-language-server".to_string()),
            install_method: None,
        }
    }

    /// Elixir LS (Elixir Language Server).
    /// Note: Requires Elixir/Erlang OTP runtime to be installed.
    pub fn elixir_ls() -> DownloadableServer {
        DownloadableServer {
            id: "elixir-ls".to_string(),
            name: "ElixirLS".to_string(),
            github_repo: "elixir-lsp/elixir-ls".to_string(),
            binary_pattern: if cfg!(target_os = "windows") {
                "language_server.bat".to_string()
            } else {
                "language_server.sh".to_string()
            },
            asset_pattern: "elixir-ls-*.zip".to_string(),
            is_archive: true,
            archive_binary_path: Some(if cfg!(target_os = "windows") {
                "language_server.bat".to_string()
            } else {
                "language_server.sh".to_string()
            }),
            install_method: None,
        }
    }

    /// Eclipse JDT Language Server (Java).
    pub fn jdtls() -> DownloadableServer {
        let os = if cfg!(target_os = "windows") {
            "win32"
        } else if cfg!(target_os = "macos") {
            "macosx"
        } else {
            "linux"
        };

        let arch = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "x86_64"
        };

        // JDTLS uses a custom URL from Eclipse downloads
        DownloadableServer {
            id: "jdtls".to_string(),
            name: "Eclipse JDT Language Server (Java)".to_string(),
            github_repo: "eclipse-jdtls/eclipse.jdt.ls".to_string(),
            binary_pattern: if cfg!(target_os = "windows") {
                "jdtls.bat".to_string()
            } else {
                "jdtls".to_string()
            },
            asset_pattern: format!("jdt-language-server-*-{}-{}.tar.gz", os, arch),
            is_archive: true,
            archive_binary_path: Some("bin/jdtls".to_string()),
            install_method: Some(InstallMethod::CustomUrl {
                url_pattern: format!(
                    "https://www.eclipse.org/downloads/download.php?file=/jdtls/snapshots/jdt-language-server-latest.tar.gz&r=1"
                ),
                is_archive: true,
                archive_binary_path: Some("bin/jdtls".to_string()),
            }),
        }
    }

    /// Terraform Language Server.
    pub fn terraform_ls() -> DownloadableServer {
        let os = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "darwin"
        } else {
            "linux"
        };

        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "amd64"
        };

        DownloadableServer {
            id: "terraform-ls".to_string(),
            name: "Terraform Language Server".to_string(),
            github_repo: "hashicorp/terraform-ls".to_string(),
            binary_pattern: "terraform-ls{ext}".to_string(),
            asset_pattern: format!("terraform-ls_*_{}_{}.zip", os, arch),
            is_archive: true,
            archive_binary_path: Some("terraform-ls".to_string()),
            install_method: None,
        }
    }

    /// YAML Language Server (npm).
    pub fn yaml_language_server() -> DownloadableServer {
        DownloadableServer {
            id: "yaml-language-server".to_string(),
            name: "YAML Language Server".to_string(),
            github_repo: "redhat-developer/yaml-language-server".to_string(),
            binary_pattern: "yaml-language-server{ext}".to_string(),
            asset_pattern: String::new(), // Not used for npm install
            is_archive: false,
            archive_binary_path: None,
            install_method: Some(InstallMethod::Npm {
                package: "yaml-language-server".to_string(),
                binary_name: "yaml-language-server".to_string(),
            }),
        }
    }

    /// Bash Language Server (npm).
    pub fn bash_language_server() -> DownloadableServer {
        DownloadableServer {
            id: "bash-language-server".to_string(),
            name: "Bash Language Server".to_string(),
            github_repo: "bash-lsp/bash-language-server".to_string(),
            binary_pattern: "bash-language-server{ext}".to_string(),
            asset_pattern: String::new(), // Not used for npm install
            is_archive: false,
            archive_binary_path: None,
            install_method: Some(InstallMethod::Npm {
                package: "bash-language-server".to_string(),
                binary_name: "bash-language-server".to_string(),
            }),
        }
    }

    /// Dockerfile Language Server (npm).
    pub fn dockerfile_language_server() -> DownloadableServer {
        DownloadableServer {
            id: "dockerfile-language-server".to_string(),
            name: "Dockerfile Language Server".to_string(),
            github_repo: "rcjsuen/dockerfile-language-server-nodejs".to_string(),
            binary_pattern: "docker-langserver{ext}".to_string(),
            asset_pattern: String::new(), // Not used for npm install
            is_archive: false,
            archive_binary_path: None,
            install_method: Some(InstallMethod::Npm {
                package: "dockerfile-language-server-nodejs".to_string(),
                binary_name: "docker-langserver".to_string(),
            }),
        }
    }

    /// TexLab (LaTeX Language Server).
    pub fn texlab() -> DownloadableServer {
        let os_arch = if cfg!(target_os = "windows") {
            "x86_64-windows"
        } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                "aarch64-macos"
            } else {
                "x86_64-macos"
            }
        } else {
            if cfg!(target_arch = "aarch64") {
                "aarch64-linux"
            } else {
                "x86_64-linux"
            }
        };

        DownloadableServer {
            id: "texlab".to_string(),
            name: "TexLab (LaTeX Language Server)".to_string(),
            github_repo: "latex-lsp/texlab".to_string(),
            binary_pattern: "texlab{ext}".to_string(),
            asset_pattern: format!("texlab-{}.tar.gz", os_arch),
            is_archive: true,
            archive_binary_path: Some("texlab".to_string()),
            install_method: None,
        }
    }

    /// Tinymist (Typst Language Server).
    pub fn tinymist() -> DownloadableServer {
        let os_arch = if cfg!(target_os = "windows") {
            "x86_64-pc-windows-msvc"
        } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                "aarch64-apple-darwin"
            } else {
                "x86_64-apple-darwin"
            }
        } else {
            if cfg!(target_arch = "aarch64") {
                "aarch64-unknown-linux-gnu"
            } else {
                "x86_64-unknown-linux-gnu"
            }
        };

        DownloadableServer {
            id: "tinymist".to_string(),
            name: "Tinymist (Typst Language Server)".to_string(),
            github_repo: "Myriad-Dreamin/tinymist".to_string(),
            binary_pattern: "tinymist{ext}".to_string(),
            asset_pattern: format!(
                "tinymist-{}{}",
                os_arch,
                if cfg!(target_os = "windows") {
                    ".exe"
                } else {
                    ""
                }
            ),
            is_archive: false,
            archive_binary_path: None,
            install_method: None,
        }
    }

    /// Clojure LSP.
    pub fn clojure_lsp() -> DownloadableServer {
        let os = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        };

        let arch = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "amd64"
        };

        DownloadableServer {
            id: "clojure-lsp".to_string(),
            name: "Clojure LSP".to_string(),
            github_repo: "clojure-lsp/clojure-lsp".to_string(),
            binary_pattern: "clojure-lsp{ext}".to_string(),
            asset_pattern: format!("clojure-lsp-native-{}-{}.zip", os, arch),
            is_archive: true,
            archive_binary_path: Some("clojure-lsp".to_string()),
            install_method: None,
        }
    }

    /// Get all downloadable servers.
    pub fn all() -> Vec<DownloadableServer> {
        vec![
            // Original servers
            gopls(),
            rust_analyzer(),
            pyright(),
            typescript_language_server(),
            vue_language_server(),
            svelte_language_server(),
            biome(),
            // New servers
            zls(),
            clangd(),
            lua_language_server(),
            elixir_ls(),
            jdtls(),
            terraform_ls(),
            yaml_language_server(),
            bash_language_server(),
            dockerfile_language_server(),
            texlab(),
            tinymist(),
            clojure_lsp(),
        ]
    }

    /// Find a downloadable server by ID.
    pub fn find_by_id(id: &str) -> Option<DownloadableServer> {
        all().into_iter().find(|s| s.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_pattern() {
        let temp_dir = std::env::temp_dir().join("lsp");
        let downloader = LspDownloader::with_base_dir(&temp_dir).unwrap();
        let result = downloader.resolve_pattern("binary-{os}-{arch}{ext}", "1.0.0");

        #[cfg(target_os = "linux")]
        assert!(result.contains("linux"));

        #[cfg(target_os = "macos")]
        assert!(result.contains("darwin"));

        #[cfg(target_os = "windows")]
        assert!(result.contains("windows") && result.ends_with(".exe"));
    }

    #[test]
    fn test_matches_pattern() {
        assert!(LspDownloader::matches_pattern(
            "gopls.linux-amd64",
            "gopls.*"
        ));
        assert!(LspDownloader::matches_pattern(
            "rust-analyzer-x86_64-unknown-linux-gnu.gz",
            "rust-analyzer-*.gz"
        ));
        assert!(!LspDownloader::matches_pattern("foo.zip", "bar-*.zip"));
    }

    #[test]
    fn test_path_validation_safe_paths() {
        let dest = std::env::temp_dir().join("test");

        // Normal paths should be accepted
        assert!(LspDownloader::validate_path_safe(&dest, "file.txt").is_ok());
        assert!(LspDownloader::validate_path_safe(&dest, "subdir/file.txt").is_ok());
        assert!(LspDownloader::validate_path_safe(&dest, "a/b/c/file.txt").is_ok());
    }

    #[test]
    fn test_path_validation_traversal_attacks() {
        let dest = std::env::temp_dir().join("test");

        // Parent directory traversal should be rejected
        assert!(LspDownloader::validate_path_safe(&dest, "../etc/passwd").is_err());
        assert!(LspDownloader::validate_path_safe(&dest, "foo/../../../etc/passwd").is_err());
        assert!(LspDownloader::validate_path_safe(&dest, "..").is_err());
        assert!(LspDownloader::validate_path_safe(&dest, "foo/..").is_err());
    }

    #[test]
    fn test_path_validation_absolute_paths() {
        let dest = std::env::temp_dir().join("test");

        // Absolute paths should be rejected
        #[cfg(unix)]
        assert!(LspDownloader::validate_path_safe(&dest, "/etc/passwd").is_err());

        #[cfg(windows)]
        assert!(LspDownloader::validate_path_safe(&dest, "C:\\Windows\\System32").is_err());
    }

    #[test]
    fn test_path_validation_null_bytes() {
        let dest = std::env::temp_dir().join("test");

        // Null bytes should be rejected
        assert!(LspDownloader::validate_path_safe(&dest, "file\0.txt").is_err());
    }

    #[test]
    fn test_all_servers() {
        let servers = servers::all();
        assert!(!servers.is_empty());
        // Original servers
        assert!(servers.iter().any(|s| s.id == "gopls"));
        assert!(servers.iter().any(|s| s.id == "rust-analyzer"));
        assert!(servers.iter().any(|s| s.id == "pyright"));
        assert!(servers.iter().any(|s| s.id == "typescript-language-server"));
        assert!(servers.iter().any(|s| s.id == "vue-language-server"));
        assert!(servers.iter().any(|s| s.id == "svelte-language-server"));
        assert!(servers.iter().any(|s| s.id == "biome"));
        // New servers
        assert!(servers.iter().any(|s| s.id == "zls"));
        assert!(servers.iter().any(|s| s.id == "clangd"));
        assert!(servers.iter().any(|s| s.id == "lua-language-server"));
        assert!(servers.iter().any(|s| s.id == "elixir-ls"));
        assert!(servers.iter().any(|s| s.id == "jdtls"));
        assert!(servers.iter().any(|s| s.id == "terraform-ls"));
        assert!(servers.iter().any(|s| s.id == "yaml-language-server"));
        assert!(servers.iter().any(|s| s.id == "bash-language-server"));
        assert!(servers.iter().any(|s| s.id == "dockerfile-language-server"));
        assert!(servers.iter().any(|s| s.id == "texlab"));
        assert!(servers.iter().any(|s| s.id == "tinymist"));
        assert!(servers.iter().any(|s| s.id == "clojure-lsp"));
    }

    #[test]
    fn test_npm_servers() {
        let yaml_ls = servers::yaml_language_server();
        assert!(matches!(
            yaml_ls.install_method,
            Some(InstallMethod::Npm { .. })
        ));

        let bash_ls = servers::bash_language_server();
        assert!(matches!(
            bash_ls.install_method,
            Some(InstallMethod::Npm { .. })
        ));

        let dockerfile_ls = servers::dockerfile_language_server();
        assert!(matches!(
            dockerfile_ls.install_method,
            Some(InstallMethod::Npm { .. })
        ));
    }

    #[test]
    fn test_find_by_id() {
        assert!(servers::find_by_id("zls").is_some());
        assert!(servers::find_by_id("clangd").is_some());
        assert!(servers::find_by_id("lua-language-server").is_some());
        assert!(servers::find_by_id("nonexistent").is_none());
    }
}
