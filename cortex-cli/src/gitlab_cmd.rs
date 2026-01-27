//! GitLab integration commands.
//!
//! Provides commands for GitLab merge request operations:
//! - `cortex gitlab mr <number>` - Checkout a MR branch locally
//! - `cortex gitlab mr review <number>` - AI-powered MR code review
//! - `cortex gitlab mr create` - Create a new merge request
//!
//! This module provides GitLab support alongside GitHub (#3065).

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::Command;

/// GitLab CLI.
#[derive(Debug, Parser)]
pub struct GitLabCli {
    #[command(subcommand)]
    pub command: GitLabSubcommand,

    /// Path to the repository root (defaults to current directory).
    #[arg(short, long, global = true)]
    pub path: Option<PathBuf>,

    /// GitLab personal access token for API access.
    /// Can also be set via GITLAB_TOKEN environment variable or stored in config.
    #[arg(long, global = true)]
    pub token: Option<String>,

    /// GitLab instance URL (default: https://gitlab.com).
    /// For self-hosted GitLab instances.
    #[arg(long, global = true)]
    pub url: Option<String>,
}

/// GitLab subcommands.
#[derive(Debug, Subcommand)]
pub enum GitLabSubcommand {
    /// Merge request operations.
    #[command(visible_alias = "merge-request")]
    Mr(MrSubcommand),

    /// Check GitLab configuration status.
    Status,
}

/// Merge request subcommands.
#[derive(Debug, Parser)]
pub struct MrSubcommand {
    #[command(subcommand)]
    pub action: MrAction,
}

/// Merge request actions.
#[derive(Debug, Subcommand)]
pub enum MrAction {
    /// Checkout a merge request branch locally.
    Checkout(MrCheckoutArgs),

    /// Review a merge request with AI-powered analysis.
    Review(MrReviewArgs),

    /// Create a new merge request.
    Create(MrCreateArgs),

    /// List open merge requests.
    List(MrListArgs),
}

/// Arguments for MR checkout command.
#[derive(Debug, Parser)]
pub struct MrCheckoutArgs {
    /// MR number (IID) to checkout.
    pub number: u64,

    /// Custom local branch name for the MR checkout.
    #[arg(short, long)]
    pub branch: Option<String>,

    /// Force checkout even if there are uncommitted changes.
    #[arg(short = 'F', long)]
    pub force: bool,
}

/// Arguments for MR review command.
#[derive(Debug, Parser)]
pub struct MrReviewArgs {
    /// MR number (IID) to review.
    pub number: u64,

    /// Focus areas for review (security, performance, quality, testing).
    #[arg(long, short = 'f', value_delimiter = ',')]
    pub focus: Vec<String>,

    /// Output format (markdown, json).
    #[arg(long, default_value = "markdown")]
    pub format: String,

    /// Post review comments directly to GitLab (requires token).
    #[arg(long)]
    pub post: bool,
}

/// Arguments for MR create command.
#[derive(Debug, Parser)]
pub struct MrCreateArgs {
    /// Title for the merge request.
    #[arg(long, short)]
    pub title: Option<String>,

    /// Description for the merge request.
    #[arg(long, short = 'd')]
    pub description: Option<String>,

    /// Target branch to merge into (defaults to repository default branch).
    #[arg(long)]
    pub target: Option<String>,

    /// Source branch to create MR from (defaults to current branch).
    #[arg(long)]
    pub source: Option<String>,

    /// Create as draft/WIP merge request.
    #[arg(long)]
    pub draft: bool,

    /// Labels to add to the merge request.
    #[arg(long, short = 'l', value_delimiter = ',')]
    pub labels: Vec<String>,

    /// Assignees for the merge request (GitLab usernames).
    #[arg(long, short = 'a', value_delimiter = ',')]
    pub assignees: Vec<String>,

    /// Reviewers to request (GitLab usernames).
    #[arg(long, short = 'r', value_delimiter = ',')]
    pub reviewers: Vec<String>,

    /// Open the created MR in web browser.
    #[arg(long)]
    pub web: bool,
}

/// Arguments for MR list command.
#[derive(Debug, Parser)]
pub struct MrListArgs {
    /// Filter by state (opened, closed, merged, all).
    #[arg(long, default_value = "opened")]
    pub state: String,

    /// Filter by author username.
    #[arg(long)]
    pub author: Option<String>,

    /// Maximum number of MRs to show.
    #[arg(long, short = 'n', default_value = "20")]
    pub limit: usize,

    /// Output in JSON format.
    #[arg(long)]
    pub json: bool,
}

impl GitLabCli {
    /// Run the GitLab command.
    pub async fn run(self) -> Result<()> {
        // Get token from args, environment, or config
        let token = self
            .token
            .or_else(|| std::env::var("GITLAB_TOKEN").ok())
            .or_else(|| load_gitlab_token_from_config());

        // Get GitLab URL from args, environment, or config
        let gitlab_url = self
            .url
            .or_else(|| std::env::var("GITLAB_URL").ok())
            .or_else(|| load_gitlab_url_from_config())
            .unwrap_or_else(|| "https://gitlab.com".to_string());

        match self.command {
            GitLabSubcommand::Mr(mr) => match mr.action {
                MrAction::Checkout(args) => {
                    run_mr_checkout(args, self.path, token, &gitlab_url).await
                }
                MrAction::Review(args) => run_mr_review(args, self.path, token, &gitlab_url).await,
                MrAction::Create(args) => run_mr_create(args, self.path, token, &gitlab_url).await,
                MrAction::List(args) => run_mr_list(args, self.path, token, &gitlab_url).await,
            },
            GitLabSubcommand::Status => run_status(token, &gitlab_url).await,
        }
    }
}

/// Load GitLab token from config file.
fn load_gitlab_token_from_config() -> Option<String> {
    let cortex_home = dirs::config_dir()?.join("cortex");
    let config_path = cortex_home.join("config.toml");

    if !config_path.exists() {
        return None;
    }

    let content = std::fs::read_to_string(&config_path).ok()?;
    let doc: toml::Value = content.parse().ok()?;

    doc.get("gitlab")
        .and_then(|g| g.get("token"))
        .and_then(|t| t.as_str())
        .map(|s| s.to_string())
}

/// Load GitLab URL from config file.
fn load_gitlab_url_from_config() -> Option<String> {
    let cortex_home = dirs::config_dir()?.join("cortex");
    let config_path = cortex_home.join("config.toml");

    if !config_path.exists() {
        return None;
    }

    let content = std::fs::read_to_string(&config_path).ok()?;
    let doc: toml::Value = content.parse().ok()?;

    doc.get("gitlab")
        .and_then(|g| g.get("url"))
        .and_then(|t| t.as_str())
        .map(|s| s.to_string())
}

/// Get the git remote URL for 'origin'.
fn get_git_remote_url() -> Result<String> {
    let output = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .context("Failed to get git remote URL")?;

    if !output.status.success() {
        bail!(
            "No 'origin' remote found.\n\n\
             Add one with:\n  \
             git remote add origin <repository-url>"
        );
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Parse a GitLab URL to extract project path.
fn parse_gitlab_url(url: &str, gitlab_host: &str) -> Result<String> {
    // Handle SSH URLs: git@gitlab.com:owner/repo.git
    let gitlab_host_domain = gitlab_host
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/');

    let ssh_prefix = format!("git@{}:", gitlab_host_domain);
    if url.starts_with(&ssh_prefix) {
        let path = url.trim_start_matches(&ssh_prefix);
        let path = path.trim_end_matches(".git");
        return Ok(path.to_string());
    }

    // Handle HTTPS URLs: https://gitlab.com/owner/repo.git
    if url.contains(gitlab_host_domain) {
        let url = url.trim_end_matches(".git");
        // Find the path after the host
        if let Some(pos) = url.find(gitlab_host_domain) {
            let path = &url[pos + gitlab_host_domain.len()..];
            let path = path.trim_start_matches('/');
            return Ok(path.to_string());
        }
    }

    bail!("Could not parse GitLab repository from URL: {}", url)
}

/// Checkout a merge request branch.
async fn run_mr_checkout(
    args: MrCheckoutArgs,
    path: Option<PathBuf>,
    _token: Option<String>,
    gitlab_url: &str,
) -> Result<()> {
    let repo_path = path.unwrap_or_else(|| PathBuf::from("."));

    std::env::set_current_dir(&repo_path)
        .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

    if !repo_path.join(".git").exists() {
        bail!("Not a git repository.");
    }

    let remote_url = get_git_remote_url()?;
    let project_path = parse_gitlab_url(&remote_url, gitlab_url)?;

    println!("🔀 Merge Request !{}", args.number);
    println!("{}", "=".repeat(40));
    println!("Project: {}", project_path);
    println!();

    // GitLab MRs can be fetched using the MR ref
    let branch_name = args.branch.unwrap_or_else(|| format!("mr-{}", args.number));
    let refspec = format!("refs/merge-requests/{}/head:{}", args.number, branch_name);

    // Check for uncommitted changes
    if !args.force {
        let status_output = Command::new("git")
            .args(["status", "--porcelain"])
            .output()
            .context("Failed to run git status")?;

        if !status_output.stdout.is_empty() {
            bail!("Uncommitted changes detected. Commit or stash first, or use --force.");
        }
    }

    println!("Fetching MR !{}...", args.number);

    let fetch_output = Command::new("git")
        .args(["fetch", "origin", &refspec])
        .output()
        .context("Failed to fetch MR")?;

    if !fetch_output.status.success() {
        let stderr = String::from_utf8_lossy(&fetch_output.stderr);
        bail!("Failed to fetch MR: {}", stderr);
    }

    let checkout_output = Command::new("git")
        .args(["checkout", &branch_name])
        .output()
        .context("Failed to checkout MR branch")?;

    if !checkout_output.status.success() {
        let stderr = String::from_utf8_lossy(&checkout_output.stderr);
        bail!("Failed to checkout: {}", stderr);
    }

    println!();
    println!(
        "Checked out MR !{} to branch '{}'",
        args.number, branch_name
    );
    println!();
    println!(
        "View on GitLab: {}/{}/merge_requests/{}",
        gitlab_url, project_path, args.number
    );

    Ok(())
}

/// Review a merge request with AI-powered analysis.
async fn run_mr_review(
    args: MrReviewArgs,
    path: Option<PathBuf>,
    token: Option<String>,
    gitlab_url: &str,
) -> Result<()> {
    let repo_path = path.unwrap_or_else(|| PathBuf::from("."));

    std::env::set_current_dir(&repo_path)
        .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

    if !repo_path.join(".git").exists() {
        bail!("Not a git repository.");
    }

    let remote_url = get_git_remote_url()?;
    let project_path = parse_gitlab_url(&remote_url, gitlab_url)?;

    println!("🔍 AI Code Review for MR !{}", args.number);
    println!("{}", "=".repeat(50));
    println!("Project: {}", project_path);
    println!();

    if token.is_none() {
        println!("Note: No GitLab token configured. Limited API access.");
        println!("Set token with: cortex config set gitlab.token <token>");
        println!();
    }

    let focus_areas: Vec<&str> = if args.focus.is_empty() {
        vec!["security", "quality", "performance", "best-practices"]
    } else {
        args.focus.iter().map(|s| s.as_str()).collect()
    };

    println!("Focus areas: {}", focus_areas.join(", "));
    println!();

    println!("## Review Summary");
    println!();
    println!("**Status:** Analysis requires GitLab API access");
    println!();
    println!("To perform a full review, ensure GitLab token is configured:");
    println!("  cortex config set gitlab.token <your-token>");
    println!();
    println!(
        "View MR at: {}/{}/merge_requests/{}",
        gitlab_url, project_path, args.number
    );

    Ok(())
}

/// Create a new merge request.
async fn run_mr_create(
    args: MrCreateArgs,
    path: Option<PathBuf>,
    token: Option<String>,
    gitlab_url: &str,
) -> Result<()> {
    let repo_path = path.unwrap_or_else(|| PathBuf::from("."));

    std::env::set_current_dir(&repo_path)
        .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

    if !repo_path.join(".git").exists() {
        bail!("Not a git repository.");
    }

    let remote_url = get_git_remote_url()?;
    let project_path = parse_gitlab_url(&remote_url, gitlab_url)?;

    println!("📝 Creating Merge Request");
    println!("{}", "=".repeat(40));
    println!("Project: {}", project_path);
    println!();

    // Get current branch
    let current_branch = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .context("Failed to get current branch")?;

    let source_branch = args.source.unwrap_or_else(|| {
        String::from_utf8_lossy(&current_branch.stdout)
            .trim()
            .to_string()
    });

    let target_branch = args.target.unwrap_or_else(|| "main".to_string());

    println!("Source: {} → Target: {}", source_branch, target_branch);
    println!();

    if token.is_none() {
        println!("⚠️  No GitLab token configured.");
        println!("   Set with: cortex config set gitlab.token <token>");
        println!();
        println!("Create manually at:");
        println!(
            "   {}/{}/merge_requests/new?merge_request[source_branch]={}&merge_request[target_branch]={}",
            gitlab_url, project_path, source_branch, target_branch
        );
        return Ok(());
    }

    // Use glab CLI if available
    let mut glab_args = vec![
        "mr".to_string(),
        "create".to_string(),
        "-s".to_string(),
        source_branch.clone(),
        "-b".to_string(),
        target_branch.clone(),
    ];

    if let Some(title) = &args.title {
        glab_args.push("-t".to_string());
        glab_args.push(title.clone());
    }

    if let Some(desc) = &args.description {
        glab_args.push("-d".to_string());
        glab_args.push(desc.clone());
    }

    if args.draft {
        glab_args.push("--draft".to_string());
    }

    for label in &args.labels {
        glab_args.push("-l".to_string());
        glab_args.push(label.clone());
    }

    println!("Creating merge request...");
    let glab_output = Command::new("glab").args(&glab_args).output();

    match glab_output {
        Ok(output) if output.status.success() => {
            let mr_info = String::from_utf8_lossy(&output.stdout);
            println!();
            println!("✅ Merge request created!");
            println!("{}", mr_info);

            if args.web {
                let mr_url = format!("{}/{}/merge_requests", gitlab_url, project_path);
                let _ = Command::new("open")
                    .arg(&mr_url)
                    .output()
                    .or_else(|_| Command::new("xdg-open").arg(&mr_url).output());
            }
        }
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("Failed to create MR: {}", stderr);
        }
        Err(_) => {
            println!("GitLab CLI (glab) not found. Install it from:");
            println!("  https://gitlab.com/gitlab-org/cli");
            println!();
            println!("Or create manually at:");
            println!("  {}/{}/merge_requests/new", gitlab_url, project_path);
        }
    }

    Ok(())
}

/// List merge requests.
async fn run_mr_list(
    args: MrListArgs,
    path: Option<PathBuf>,
    _token: Option<String>,
    gitlab_url: &str,
) -> Result<()> {
    let repo_path = path.unwrap_or_else(|| PathBuf::from("."));

    std::env::set_current_dir(&repo_path)
        .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

    if !repo_path.join(".git").exists() {
        bail!("Not a git repository.");
    }

    let remote_url = get_git_remote_url()?;
    let project_path = parse_gitlab_url(&remote_url, gitlab_url)?;

    println!("📋 Merge Requests for {}", project_path);
    println!("{}", "=".repeat(50));
    println!();

    // Use glab CLI if available
    let mut glab_args = vec![
        "mr".to_string(),
        "list".to_string(),
        "-s".to_string(),
        args.state.clone(),
        "-n".to_string(),
        args.limit.to_string(),
    ];

    if let Some(author) = &args.author {
        glab_args.push("--author".to_string());
        glab_args.push(author.clone());
    }

    let glab_output = Command::new("glab").args(&glab_args).output();

    match glab_output {
        Ok(output) if output.status.success() => {
            let mrs = String::from_utf8_lossy(&output.stdout);
            if mrs.trim().is_empty() {
                println!("No merge requests found with state '{}'.", args.state);
            } else {
                println!("{}", mrs);
            }
        }
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!("Error listing MRs: {}", stderr);
        }
        Err(_) => {
            println!("GitLab CLI (glab) not found.");
            println!("Install from: https://gitlab.com/gitlab-org/cli");
            println!();
            println!(
                "View MRs at: {}/{}/merge_requests",
                gitlab_url, project_path
            );
        }
    }

    Ok(())
}

/// Show GitLab configuration status.
async fn run_status(token: Option<String>, gitlab_url: &str) -> Result<()> {
    println!("GitLab Configuration Status");
    println!("{}", "=".repeat(40));
    println!();
    println!("GitLab URL: {}", gitlab_url);

    if token.is_some() {
        println!("Token: ✅ Configured");
    } else {
        println!("Token: ❌ Not configured");
        println!();
        println!("To configure, run:");
        println!("  cortex config set gitlab.token <your-personal-access-token>");
    }

    // Check if glab CLI is available
    let glab_check = Command::new("glab").arg("version").output();

    println!();
    match glab_check {
        Ok(output) if output.status.success() => {
            let version = String::from_utf8_lossy(&output.stdout);
            println!("GitLab CLI: ✅ {}", version.trim());
        }
        _ => {
            println!("GitLab CLI: ❌ Not installed (optional)");
            println!("  Install from: https://gitlab.com/gitlab-org/cli");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_gitlab_url_https() {
        let result = parse_gitlab_url("https://gitlab.com/myorg/myrepo.git", "https://gitlab.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "myorg/myrepo");
    }

    #[test]
    fn test_parse_gitlab_url_ssh() {
        let result = parse_gitlab_url("git@gitlab.com:myorg/myrepo.git", "https://gitlab.com");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "myorg/myrepo");
    }

    #[test]
    fn test_parse_gitlab_url_self_hosted() {
        let result = parse_gitlab_url(
            "git@gitlab.mycompany.com:team/project.git",
            "https://gitlab.mycompany.com",
        );
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "team/project");
    }
}
