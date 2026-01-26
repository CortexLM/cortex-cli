//! Pull Request checkout command.
//!
//! Provides commands for working with GitHub pull requests:
//! - `Cortex pr <number>` - Checkout a PR branch locally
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

/// Maximum reasonable PR number threshold.
/// GitHub PR numbers are sequential and unlikely to exceed this value.
/// This prevents wasting API calls on obviously invalid PR numbers.
const MAX_REASONABLE_PR_NUMBER: u64 = 10_000_000;

/// Validates that a PR number is within a reasonable range before making API calls.
/// This prevents wasting API rate limit quota on obviously invalid PR numbers.
fn validate_pr_number(pr_number: u64) -> Result<()> {
    if pr_number == 0 {
        bail!("Invalid PR number: PR numbers must be greater than 0.");
    }
    if pr_number > MAX_REASONABLE_PR_NUMBER {
        bail!(
            "Invalid PR number: {} exceeds the maximum reasonable PR number ({}).",
            pr_number,
            MAX_REASONABLE_PR_NUMBER
        );
    }
    Ok(())
}

/// Pull Request CLI.
#[derive(Debug, Parser)]
pub struct PrCli {
    /// PR number to checkout.
    pub number: u64,

    /// Path to the repository root (defaults to current directory).
    #[arg(short, long)]
    pub path: Option<PathBuf>,

    /// Force checkout even if there are uncommitted changes (WARNING: uncommitted changes will be lost).
    #[arg(short, long)]
    pub force: bool,

    /// Show PR details without checking out.
    #[arg(long)]
    pub info: bool,

    /// GitHub token for API access (for private repos).
    #[arg(long)]
    pub token: Option<String>,

    /// GitHub repository in "owner/repo" format. Required when using --info outside a git repository.
    #[arg(short, long)]
    pub repo: Option<String>,
}

impl PrCli {
    /// Run the PR command.
    pub async fn run(self) -> Result<()> {
        run_pr_checkout(self).await
    }
}

/// Parse a repository string in "owner/repo" format.
fn parse_repo_arg(repo_arg: &str) -> Result<(String, String)> {
    let parts: Vec<&str> = repo_arg.split('/').collect();
    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
        bail!(
            "Invalid repository format: '{}'. Expected 'owner/repo' format.",
            repo_arg
        );
    }
    Ok((parts[0].to_string(), parts[1].to_string()))
}

/// Checkout a pull request branch.
async fn run_pr_checkout(args: PrCli) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    let pr_number = args.number;

    // Validate PR number locally before making any API calls
    validate_pr_number(pr_number)?;

    // Determine the repository - either from --repo flag or from git remote
    let repository = if let Some(ref repo_arg) = args.repo {
        // Use the provided --repo flag
        let (owner, repo) = parse_repo_arg(repo_arg)?;
        format!("{}/{}", owner, repo)
    } else {
        // Need to be in a git repository to determine owner/repo
        let repo_path = args.path.clone().unwrap_or_else(|| PathBuf::from("."));

        // Change to repo directory
        std::env::set_current_dir(&repo_path)
            .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;

        // Check if we're in a git repo
        if !repo_path.join(".git").exists() {
            if args.info {
                bail!(
                    "Not a git repository. Use --repo owner/repo to specify the repository when using --info outside a git repository."
                );
            }
            bail!("Not a git repository. Run this command from a git repository root.");
        }

        // Get the remote URL to determine owner/repo
        let remote_url = get_git_remote_url()?;
        let (owner, repo) = parse_github_url(&remote_url)
            .with_context(|| format!("Failed to parse GitHub URL: {}", remote_url))?;

        format!("{}/{}", owner, repo)
    };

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
    println!("State: {}", pr_info.state);
    println!(
        "Base: {} ← Head: {}",
        pr_info.base_branch, pr_info.head_branch
    );
    if let Some(ref body) = pr_info.body
        && !body.is_empty()
    {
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
    println!();

    // If --info flag, just show info and exit
    if args.info {
        println!("URL: https://github.com/{}/pull/{}", repository, pr_number);
        return Ok(());
    }

    // For checkout operations, we need to be in a git repository
    // This check is needed when --repo was provided but --info was not
    if args.repo.is_some() {
        let repo_path = args.path.clone().unwrap_or_else(|| PathBuf::from("."));
        std::env::set_current_dir(&repo_path)
            .with_context(|| format!("Failed to change to directory: {}", repo_path.display()))?;
        if !repo_path.join(".git").exists() {
            bail!("Not a git repository. Checkout operations require a git repository.");
        }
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
    // SECURITY: Branch name and refspec are constructed from validated numeric PR number
    let branch_name = format!("pr-{}", pr_number);
    let refspec = format!("pull/{}/head:{}", pr_number, branch_name);

    // Validate constructed names to ensure no injection is possible
    validate_branch_name(&branch_name)?;
    validate_refspec(&refspec)?;

    println!("📥 Fetching PR #{}...", pr_number);

    // SECURITY: Arguments are passed as separate array elements, not interpolated into a string
    let fetch_output = Command::new("git")
        .args(["fetch", "origin", &refspec])
        .output()
        .context("Failed to fetch PR")?;

    if !fetch_output.status.success() {
        let stderr = String::from_utf8_lossy(&fetch_output.stderr);
        bail!("Failed to fetch PR: {}", stderr);
    }

    // Checkout the branch
    println!("📂 Checking out branch '{}'...", branch_name);

    let checkout_args = if args.force {
        vec!["checkout", "-f", &branch_name]
    } else {
        vec!["checkout", &branch_name]
    };

    let checkout_output = Command::new("git")
        .args(&checkout_args)
        .output()
        .context("Failed to checkout PR branch")?;

    if !checkout_output.status.success() {
        let stderr = String::from_utf8_lossy(&checkout_output.stderr);

        // If branch already exists, try to reset it
        if stderr.contains("already exists") {
            println!("   Branch exists, updating...");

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
        "✅ Checked out PR #{} to branch '{}' from '{}:{}'",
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
        let (owner, repo) = parse_github_url("git@github.com:Cortex-ai/Cortex.git").unwrap();
        assert_eq!(owner, "Cortex-ai");
        assert_eq!(repo, "Cortex");
    }

    #[test]
    fn test_parse_github_url_https() {
        let (owner, repo) = parse_github_url("https://github.com/Cortex-ai/Cortex.git").unwrap();
        assert_eq!(owner, "Cortex-ai");
        assert_eq!(repo, "Cortex");
    }

    #[test]
    fn test_parse_github_url_https_no_git() {
        let (owner, repo) = parse_github_url("https://github.com/Cortex-ai/Cortex").unwrap();
        assert_eq!(owner, "Cortex-ai");
        assert_eq!(repo, "Cortex");
    }

    #[test]
    fn test_validate_pr_number_valid() {
        assert!(validate_pr_number(1).is_ok());
        assert!(validate_pr_number(100).is_ok());
        assert!(validate_pr_number(12345).is_ok());
        assert!(validate_pr_number(MAX_REASONABLE_PR_NUMBER).is_ok());
    }

    #[test]
    fn test_validate_pr_number_zero() {
        let result = validate_pr_number(0);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("must be greater than 0")
        );
    }

    #[test]
    fn test_validate_pr_number_too_large() {
        let result = validate_pr_number(999_999_999_999);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("exceeds the maximum")
        );
    }

    #[test]
    fn test_validate_pr_number_boundary() {
        // Just above the limit should fail
        let result = validate_pr_number(MAX_REASONABLE_PR_NUMBER + 1);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_repo_arg_valid() {
        let (owner, repo) = parse_repo_arg("CortexLM/cortex-cli").unwrap();
        assert_eq!(owner, "CortexLM");
        assert_eq!(repo, "cortex-cli");
    }

    #[test]
    fn test_parse_repo_arg_invalid_no_slash() {
        let result = parse_repo_arg("invalid");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_repo_arg_invalid_empty_owner() {
        let result = parse_repo_arg("/repo");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_repo_arg_invalid_empty_repo() {
        let result = parse_repo_arg("owner/");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_repo_arg_invalid_too_many_slashes() {
        let result = parse_repo_arg("owner/repo/extra");
        assert!(result.is_err());
    }
}
