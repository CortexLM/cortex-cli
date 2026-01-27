//! Pull Request checkout command.
//!
//! Provides commands for working with GitHub pull requests:
//! - `cortex pr <number>` - Checkout a PR branch locally
//!
//! SECURITY: All git command arguments are validated and passed as separate
//! arguments to prevent shell injection attacks.

use anyhow::{Context, Result, bail};
use clap::Parser;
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
    /// PR number to checkout. If not provided, attempts to detect the PR for the current branch.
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

    /// Show PR details without checking out.
    #[arg(long)]
    pub info: bool,

    /// Show PR diff without checking out.
    #[arg(long)]
    pub diff: bool,

    /// Show PR comments.
    #[arg(long)]
    pub comments: bool,

    /// Apply AI-suggested changes to working tree.
    #[arg(long)]
    pub apply: bool,

    /// GitHub token for API access (for private repos).
    #[arg(long)]
    pub token: Option<String>,
}

impl PrCli {
    /// Run the PR command.
    pub async fn run(self) -> Result<()> {
        run_pr_checkout(self).await
    }
}

/// Get the current git branch name.
fn get_current_branch() -> Result<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .context("Failed to get current branch")?;

    if !output.status.success() {
        bail!("Failed to get current branch");
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Try to find a PR for the current branch using gh CLI.
fn find_pr_for_current_branch() -> Result<Option<u64>> {
    // Try using gh CLI to find PR for current branch
    let output = Command::new("gh")
        .args(["pr", "view", "--json", "number"])
        .output();

    match output {
        Ok(out) if out.status.success() => {
            let json_str = String::from_utf8_lossy(&out.stdout);
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
                if let Some(num) = json.get("number").and_then(|n| n.as_u64()) {
                    return Ok(Some(num));
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

/// Checkout a pull request branch.
async fn run_pr_checkout(args: PrCli) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    let repo_path = args.path.unwrap_or_else(|| PathBuf::from("."));

    // Change to repo directory
    std::env::set_current_dir(&repo_path)
        .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

    // Check if we're in a git repo
    if !repo_path.join(".git").exists() {
        bail!("Not a git repository. Run this command from a git repository root.");
    }

    // Determine PR number - either from argument or by detecting current branch
    let pr_number = match args.number {
        Some(num) => {
            // Validate PR number is positive
            if num == 0 {
                bail!("Error: PR number must be a positive integer");
            }
            num
        }
        None => {
            // Try to detect PR for current branch
            let current_branch = get_current_branch()?;
            println!(
                "No PR number provided. Checking for PR on branch '{}'...",
                current_branch
            );

            match find_pr_for_current_branch()? {
                Some(num) => {
                    println!("Found PR #{} for current branch.\n", num);
                    num
                }
                None => {
                    bail!(
                        "Please provide a PR number.\n\n\
                        Usage: cortex pr <NUMBER>\n\n\
                        Examples:\n  \
                        cortex pr 123           # Checkout PR #123\n  \
                        cortex pr 123 --info    # Show PR info without checkout\n  \
                        cortex pr 123 --diff    # Show PR diff\n\n\
                        Tip: If you have GitHub CLI (gh) installed, running 'cortex pr' on a branch\n\
                        with an open PR will automatically detect and show that PR."
                    );
                }
            }
        }
    };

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

    // Display PR info
    println!("Title: {}", pr_info.title);
    println!("Author: @{}", pr_info.author);
    // Display state with draft indicator if applicable
    let state_display = if pr_info.draft {
        format!("{} (draft)", pr_info.state)
    } else {
        pr_info.state.clone()
    };
    println!("State: {}", state_display);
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

    // If --info flag, just show info and exit
    if args.info {
        println!("URL: https://github.com/{}/pull/{}", repository, pr_number);
        return Ok(());
    }

    // If --diff flag, show diff without checkout
    if args.diff {
        println!("Fetching PR diff...");
        println!();

        // Fetch the PR branch to show diff
        let branch_name = format!("pr-{}", pr_number);
        let refspec = format!("pull/{}/head:{}", pr_number, branch_name);

        let fetch_output = Command::new("git")
            .args(["fetch", "origin", &refspec])
            .output()
            .context("Failed to fetch PR")?;

        if !fetch_output.status.success() {
            let stderr = String::from_utf8_lossy(&fetch_output.stderr);
            bail!("Failed to fetch PR: {}", stderr);
        }

        let diff_output = Command::new("git")
            .args([
                "diff",
                &format!("{}...{}", pr_info.base_branch, branch_name),
            ])
            .output()
            .context("Failed to run git diff")?;

        if diff_output.status.success() {
            let diff_content = String::from_utf8_lossy(&diff_output.stdout);
            if diff_content.is_empty() {
                println!("No changes in this PR.");
            } else {
                println!("{}", diff_content);
            }
        } else {
            bail!(
                "Failed to get diff: {}",
                String::from_utf8_lossy(&diff_output.stderr)
            );
        }
        return Ok(());
    }

    // If --comments flag, show PR comments
    if args.comments {
        println!("Fetching PR comments...");
        println!();

        // Use gh CLI to get comments if available, otherwise show message
        let gh_output = Command::new("gh")
            .args([
                "pr",
                "view",
                &pr_number.to_string(),
                "--repo",
                &repository,
                "--comments",
            ])
            .output();

        match gh_output {
            Ok(output) if output.status.success() => {
                let comments = String::from_utf8_lossy(&output.stdout);
                if comments.trim().is_empty() {
                    println!("No comments on this PR.");
                } else {
                    println!("{}", comments);
                }
            }
            _ => {
                println!("Note: Install GitHub CLI (gh) for full comment viewing.");
                println!();
                println!("Alternative: View comments at:");
                println!("  https://github.com/{}/pull/{}", repository, pr_number);
            }
        }
        return Ok(());
    }

    // If --apply flag, apply AI suggestions
    if args.apply {
        println!("Fetching AI suggestions for PR #{}...", pr_number);
        println!();

        // Check for changed files to look for suggestions
        match client.list_pull_request_files(pr_number).await {
            Ok(files) => {
                if files.is_empty() {
                    println!("No files changed in this PR.");
                } else {
                    println!("Files changed in PR:");
                    for file in &files {
                        println!(
                            "  {} (+{} -{}) {}",
                            file.status, file.additions, file.deletions, file.filename
                        );
                    }
                    println!();
                    println!("Note: Automatic suggestion application is not yet implemented.");
                    println!("Please review suggestions manually at:");
                    println!(
                        "  https://github.com/{}/pull/{}/files",
                        repository, pr_number
                    );
                }
            }
            Err(e) => {
                eprintln!("Warning: Could not fetch file list: {}", e);
                println!();
                println!("View suggestions at:");
                println!("  https://github.com/{}/pull/{}", repository, pr_number);
            }
        }
        return Ok(());
    }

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
        bail!("No 'origin' remote found. Is this a git repository?");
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
