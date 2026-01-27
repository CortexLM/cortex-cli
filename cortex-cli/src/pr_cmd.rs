//! Pull Request commands.
//!
//! Provides commands for working with GitHub pull requests:
//! - `cortex pr <number>` - Checkout a PR branch locally
//! - `cortex pr list` - List pull requests in the repository
//!
//! SECURITY: All git command arguments are validated and passed as separate
//! arguments to prevent shell injection attacks.

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::Command;

/// Validates a branch name to ensure it doesn't contain shell metacharacters.
/// Branch names should only contain alphanumeric characters, hyphens, underscores,
/// forward slashes, and dots.
fn validate_branch_name(name: &str) -> Result<()> {
    // Git branch names have restrictions - we enforce a strict subset
    // to prevent any potential injection through crafted branch names
    let is_valid = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '/' || c == '.')
        && !name.is_empty()
        && !name.starts_with('-')
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.ends_with('/')
        && !name.ends_with(".lock");

    if !is_valid {
        bail!(
            "Invalid branch name: '{}'. Branch names must contain only alphanumeric characters, hyphens, underscores, forward slashes, and dots.",
            name
        );
    }
    Ok(())
}

/// Validates a git refspec for fetch operations.
fn validate_refspec(refspec: &str) -> Result<()> {
    // Refspecs should only contain alphanumeric characters, hyphens, underscores,
    // forward slashes, colons, and dots
    let is_valid = refspec.chars().all(|c| {
        c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '/' || c == ':' || c == '.'
    }) && !refspec.is_empty();

    if !is_valid {
        bail!(
            "Invalid refspec: '{}'. Contains invalid characters.",
            refspec
        );
    }
    Ok(())
}

/// Pull Request CLI.
#[derive(Debug, Parser)]
pub struct PrCli {
    #[command(subcommand)]
    pub command: Option<PrSubcommand>,

    /// PR number to checkout (shorthand for `pr checkout <number>`).
    pub number: Option<u64>,

    /// Path to the repository root (defaults to current directory).
    #[arg(short, long)]
    pub path: Option<PathBuf>,

    /// Custom local branch name for the PR checkout.
    /// If not specified, defaults to "pr-{number}".
    #[arg(short, long)]
    pub branch: Option<String>,

    /// Force checkout even if there are uncommitted changes.
    /// WARNING: This may result in data loss! Uncommitted changes in your working
    /// directory may be overwritten. Consider using 'git stash' first to save your work.
    #[arg(short = 'F', long)]
    pub force: bool,

    /// GitHub token for API access (for private repos).
    #[arg(long)]
    pub token: Option<String>,
}

/// PR subcommands.
#[derive(Debug, Subcommand)]
pub enum PrSubcommand {
    /// List pull requests in the current repository.
    #[command(visible_alias = "ls")]
    List(PrListArgs),

    /// Checkout a pull request branch.
    Checkout(PrCheckoutArgs),
}

/// Arguments for listing PRs.
#[derive(Debug, Parser)]
pub struct PrListArgs {
    /// Filter PRs by state: open, closed, or all.
    #[arg(long, short = 's', default_value = "open")]
    pub state: String,

    /// Filter PRs by author username.
    #[arg(long, short = 'a')]
    pub author: Option<String>,

    /// Filter PRs by label.
    #[arg(long, short = 'l')]
    pub label: Option<String>,

    /// Sort PRs by: created, updated, popularity, long-running.
    #[arg(long, default_value = "created")]
    pub sort: String,

    /// Maximum number of PRs to show.
    #[arg(long, short = 'n', default_value = "30")]
    pub limit: u32,

    /// Output in JSON format.
    #[arg(long)]
    pub json: bool,

    /// Path to the repository root (defaults to current directory).
    #[arg(short, long)]
    pub path: Option<PathBuf>,

    /// GitHub token for API access (for private repos).
    #[arg(long)]
    pub token: Option<String>,
}

/// Arguments for checking out a PR.
#[derive(Debug, Parser)]
pub struct PrCheckoutArgs {
    /// PR number to checkout.
    pub number: u64,

    /// Path to the repository root.
    #[arg(short, long)]
    pub path: Option<PathBuf>,

    /// Custom local branch name.
    #[arg(short, long)]
    pub branch: Option<String>,

    /// Force checkout.
    #[arg(short = 'F', long)]
    pub force: bool,

    /// GitHub token for API access.
    #[arg(long)]
    pub token: Option<String>,
}

impl PrCli {
    /// Run the PR command.
    pub async fn run(self) -> Result<()> {
        match self.command {
            Some(PrSubcommand::List(args)) => run_pr_list(args).await,
            Some(PrSubcommand::Checkout(args)) => run_pr_checkout_direct(args).await,
            None => {
                // Handle legacy usage: `cortex pr <number>`
                if let Some(number) = self.number {
                    let args = PrCheckoutArgs {
                        number,
                        path: self.path,
                        branch: self.branch,
                        force: self.force,
                        token: self.token,
                    };
                    run_pr_checkout_direct(args).await
                } else {
                    bail!(
                        "Usage: cortex pr <number> or cortex pr list\n\nRun 'cortex pr --help' for more information."
                    )
                }
            }
        }
    }
}

/// List pull requests in the repository.
async fn run_pr_list(args: PrListArgs) -> Result<()> {
    use cortex_engine::github::GitHubClient;
    use serde::Serialize;

    #[derive(Serialize)]
    struct PrSummary {
        number: u64,
        title: String,
        author: String,
        state: String,
        draft: bool,
        created_at: String,
        updated_at: String,
        labels: Vec<String>,
    }

    let repo_path = args.path.unwrap_or_else(|| PathBuf::from("."));

    // Change to repo directory
    std::env::set_current_dir(&repo_path)
        .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

    // Check if we're in a git repo
    if !repo_path.join(".git").exists() {
        bail!("Not a git repository. Run this command from a git repository root.");
    }

    // Get the remote URL to determine owner/repo
    let remote_url = get_git_remote_url()?;
    let (owner, repo) = parse_github_url(&remote_url)
        .with_context(|| format!("Failed to parse GitHub URL: {}", remote_url))?;

    let repository = format!("{}/{}", owner, repo);

    // Create GitHub client
    let client = if let Some(ref token) = args.token {
        GitHubClient::new(token, &repository)?
    } else {
        GitHubClient::anonymous(&repository)?
    };

    // List PRs
    let prs = client
        .list_pull_requests(Some(&args.state), args.limit)
        .await?;

    // Filter by author if specified
    let prs: Vec<_> = if let Some(ref author) = args.author {
        prs.into_iter()
            .filter(|pr| pr.author.to_lowercase() == author.to_lowercase())
            .collect()
    } else {
        prs
    };

    // Filter by label if specified
    let prs: Vec<_> = if let Some(ref label) = args.label {
        prs.into_iter()
            .filter(|pr| {
                pr.labels
                    .iter()
                    .any(|l| l.to_lowercase() == label.to_lowercase())
            })
            .collect()
    } else {
        prs
    };

    if args.json {
        let summaries: Vec<PrSummary> = prs
            .iter()
            .map(|pr| PrSummary {
                number: pr.number,
                title: pr.title.clone(),
                author: pr.author.clone(),
                state: pr.state.clone(),
                draft: pr.draft,
                created_at: pr.created_at.clone(),
                updated_at: pr.updated_at.clone(),
                labels: pr.labels.clone(),
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&summaries)?);
    } else {
        println!("Pull Requests for {}", repository);
        println!("{}", "=".repeat(60));
        println!();

        if prs.is_empty() {
            println!("No {} pull requests found.", args.state);
        } else {
            for pr in &prs {
                let draft_indicator = if pr.draft { " [draft]" } else { "" };
                let state_color = match pr.state.as_str() {
                    "open" => "\x1b[32m",   // Green
                    "closed" => "\x1b[31m", // Red
                    "merged" => "\x1b[35m", // Magenta
                    _ => "\x1b[0m",
                };
                println!(
                    "#{:<5} {}{:<8}{}\x1b[0m @{:<15}{}",
                    pr.number,
                    state_color,
                    pr.state,
                    draft_indicator,
                    pr.author,
                    &pr.title[..pr.title.len().min(50)]
                );
            }
            println!();
            println!("Total: {} PRs", prs.len());
        }
    }

    Ok(())
}

/// Checkout a pull request branch directly.
async fn run_pr_checkout_direct(args: PrCheckoutArgs) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    let repo_path = args.path.unwrap_or_else(|| PathBuf::from("."));
    let pr_number = args.number;

    // Validate PR number is positive
    if pr_number == 0 {
        bail!("Error: PR number must be a positive integer");
    }

    // Change to repo directory
    std::env::set_current_dir(&repo_path)
        .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

    // Check if we're in a git repo
    if !repo_path.join(".git").exists() {
        bail!("Not a git repository. Run this command from a git repository root.");
    }

    // Get the remote URL to determine owner/repo
    let remote_url = get_git_remote_url()?;
    let (owner, repo) = parse_github_url(&remote_url)
        .with_context(|| format!("Failed to parse GitHub URL: {}", remote_url))?;

    let repository = format!("{}/{}", owner, repo);

    println!("🔀 Pull Request #{}", pr_number);
    println!("{}", "=".repeat(40));
    println!("Repository: {}", repository);
    println!();

    // Fetch PR metadata from GitHub API
    let client = if let Some(ref token) = args.token {
        GitHubClient::new(token, &repository)?
    } else {
        GitHubClient::anonymous(&repository)?
    };

    let pr_info = client.get_pull_request(pr_number).await?;

    // Issue #2325: Display PR info with timestamp to indicate when metadata was fetched
    // If the PR status changes during long operations (like diff analysis), the user
    // knows when the displayed status was retrieved.
    let metadata_timestamp = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    println!("Title: {}", pr_info.title);
    println!("Author: @{}", pr_info.author);
    // Display state with draft indicator if applicable
    let state_display = if pr_info.draft {
        format!("{} (draft)", pr_info.state)
    } else {
        pr_info.state.clone()
    };
    println!("State: {} (as of {})", state_display, metadata_timestamp);
    println!(
        "Base: {} ← Head: {}",
        pr_info.base_branch, pr_info.head_branch
    );
    if let Some(ref body) = pr_info.body {
        if !body.is_empty() {
            println!();
            println!("Description:");
            // Truncate long descriptions
            let preview: String = body.chars().take(500).collect();
            if body.len() > 500 {
                println!("  {}...", preview);
            } else {
                println!("  {}", preview);
            }
        }
    }
    println!();

    // Check for uncommitted changes
    if !args.force {
        let status_output = Command::new("git")
            .args(["status", "--porcelain"])
            .output()
            .context("Failed to run git status")?;

        if !status_output.stdout.is_empty() {
            bail!(
                "Uncommitted changes detected. Commit or stash changes first, or use --force to override."
            );
        }
    }

    // Fetch the PR
    // Use custom branch name if provided, otherwise default to "pr-{number}"
    let branch_name = args
        .branch
        .clone()
        .unwrap_or_else(|| format!("pr-{}", pr_number));

    // SECURITY: Validate the branch name to prevent injection
    validate_branch_name(&branch_name)?;

    let refspec = format!("pull/{}/head:{}", pr_number, branch_name);

    // Validate refspec to ensure no injection is possible
    validate_refspec(&refspec)?;

    println!("Fetching PR #{}...", pr_number);
    print!("  ⏳ Downloading PR data from origin...");
    std::io::Write::flush(&mut std::io::stdout()).ok();

    // SECURITY: Arguments are passed as separate array elements, not interpolated into a string
    let fetch_output = Command::new("git")
        .args(["fetch", "origin", &refspec])
        .output()
        .context("Failed to fetch PR")?;

    println!(" done");

    if !fetch_output.status.success() {
        let stderr = String::from_utf8_lossy(&fetch_output.stderr);
        bail!("Failed to fetch PR: {}", stderr);
    }

    // Checkout the branch
    print!("  ⏳ Checking out branch '{}'...", branch_name);
    std::io::Write::flush(&mut std::io::stdout()).ok();

    let checkout_args = if args.force {
        vec!["checkout", "-f", &branch_name]
    } else {
        vec!["checkout", &branch_name]
    };

    let checkout_output = Command::new("git")
        .args(&checkout_args)
        .output()
        .context("Failed to checkout PR branch")?;

    if checkout_output.status.success() {
        println!(" done");
    }

    if !checkout_output.status.success() {
        let stderr = String::from_utf8_lossy(&checkout_output.stderr);

        // If branch already exists, try to reset it
        if stderr.contains("already exists") {
            println!(" branch exists, updating...");

            // Delete and re-fetch
            let _ = Command::new("git")
                .args(["branch", "-D", &branch_name])
                .output();

            let fetch_output = Command::new("git")
                .args(["fetch", "origin", &refspec])
                .output()
                .context("Failed to re-fetch PR")?;

            if !fetch_output.status.success() {
                let stderr = String::from_utf8_lossy(&fetch_output.stderr);
                bail!("Failed to fetch PR: {}", stderr);
            }

            let checkout_output = Command::new("git")
                .args(["checkout", &branch_name])
                .output()
                .context("Failed to checkout PR branch")?;

            if !checkout_output.status.success() {
                let stderr = String::from_utf8_lossy(&checkout_output.stderr);
                bail!("Failed to checkout PR branch: {}", stderr);
            }
        } else {
            bail!("Failed to checkout PR branch: {}", stderr);
        }
    }

    println!();
    println!(
        "Checked out PR #{} to branch '{}' from '{}:{}'",
        pr_number, branch_name, pr_info.author, pr_info.head_branch
    );
    println!();
    println!("Commands:");
    // SECURITY: Validate base_branch before displaying in commands
    // This prevents any potential display-based injection
    if validate_branch_name(&pr_info.base_branch).is_ok() {
        println!(
            "  • View diff:     git diff {}...{}",
            pr_info.base_branch, branch_name
        );
        println!("  • Return:        git checkout {}", pr_info.base_branch);
    } else {
        println!("  • View diff:     git diff <base>...{}", branch_name);
        println!("  • Return:        git checkout <base>");
    }
    println!(
        "  • View on web:   https://github.com/{}/pull/{}",
        repository, pr_number
    );

    Ok(())
}

/// Get the git remote URL for 'origin'.
fn get_git_remote_url() -> Result<String> {
    let output = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .context("Failed to get git remote URL")?;

    if !output.status.success() {
        // Provide clearer error message (Issue #1970)
        bail!(
            "No 'origin' remote found.\n\n\
             This is a git repository, but it doesn't have an 'origin' remote configured.\n\
             Add one with:\n  \
             git remote add origin <repository-url>\n\n\
             Example:\n  \
             git remote add origin https://github.com/username/repo.git"
        );
    }

    let url = String::from_utf8_lossy(&output.stdout).trim().to_string();

    Ok(url)
}

/// Parse a GitHub URL to extract owner and repo.
fn parse_github_url(url: &str) -> Result<(String, String)> {
    // Handle SSH URLs: git@github.com:owner/repo.git
    if url.starts_with("git@github.com:") {
        let path = url.trim_start_matches("git@github.com:");
        let path = path.trim_end_matches(".git");
        let parts: Vec<&str> = path.split('/').collect();
        if parts.len() >= 2 {
            return Ok((parts[0].to_string(), parts[1].to_string()));
        }
    }

    // Handle HTTPS URLs: https://github.com/owner/repo.git
    if url.contains("github.com") {
        let url = url.trim_end_matches(".git");
        let parts: Vec<&str> = url.split('/').collect();
        if parts.len() >= 2 {
            let repo = parts[parts.len() - 1];
            let owner = parts[parts.len() - 2];
            return Ok((owner.to_string(), repo.to_string()));
        }
    }

    bail!("Could not parse GitHub repository from URL: {}", url)
}

/// Pull request information.
#[derive(Debug)]
pub struct PullRequestInfo {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub state: String,
    pub body: Option<String>,
    pub head_branch: String,
    pub base_branch: String,
    pub head_sha: String,
    pub mergeable: Option<bool>,
    pub draft: bool,
    pub labels: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_github_url_ssh() {
        let (owner, repo) = parse_github_url("git@github.com:cortex-ai/cortex.git").unwrap();
        assert_eq!(owner, "cortex-ai");
        assert_eq!(repo, "cortex");
    }

    #[test]
    fn test_parse_github_url_https() {
        let (owner, repo) = parse_github_url("https://github.com/cortex-ai/cortex.git").unwrap();
        assert_eq!(owner, "cortex-ai");
        assert_eq!(repo, "cortex");
    }

    #[test]
    fn test_parse_github_url_https_no_git() {
        let (owner, repo) = parse_github_url("https://github.com/cortex-ai/cortex").unwrap();
        assert_eq!(owner, "cortex-ai");
        assert_eq!(repo, "cortex");
    }
}
