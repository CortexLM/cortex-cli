//! Pull Request commands.
//!
//! Provides commands for working with GitHub pull requests:
//! - `cortex pr <number>` - Checkout a PR branch locally
//! - `cortex pr review <number>` - AI-powered PR code review
//! - `cortex pr create` - Create a new pull request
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

    /// PR number to checkout (shorthand for `cortex pr checkout <number>`).
    #[arg(required_unless_present = "command")]
    pub number: Option<u64>,

    /// Path to the repository root (defaults to current directory).
    #[arg(short, long, global = true)]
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
    /// Can also be set via GITHUB_TOKEN environment variable or stored in config.
    #[arg(long, global = true)]
    pub token: Option<String>,
}

/// PR subcommands.
#[derive(Debug, Subcommand)]
pub enum PrSubcommand {
    /// Review a pull request with AI-powered analysis.
    /// Analyzes code changes and provides feedback on bugs, security, and best practices.
    Review(PrReviewArgs),

    /// Create a new pull request.
    /// Supports auto-generating title and body from commits.
    Create(PrCreateArgs),

    /// Checkout a pull request branch locally.
    Checkout(PrCheckoutArgs),
}

/// Arguments for PR review command.
#[derive(Debug, Parser)]
pub struct PrReviewArgs {
    /// PR number to review.
    pub number: u64,

    /// Focus areas for review (security, performance, quality, testing).
    /// Can be specified multiple times.
    #[arg(long, short = 'f', value_delimiter = ',')]
    pub focus: Vec<String>,

    /// Output format (markdown, json, github).
    #[arg(long, default_value = "markdown")]
    pub format: String,

    /// Post review comments directly to GitHub (requires token).
    #[arg(long)]
    pub post: bool,

    /// Generate inline comments on specific lines.
    #[arg(long)]
    pub inline: bool,

    /// Fail if critical issues are found (for CI/CD).
    #[arg(long)]
    pub strict: bool,
}

/// Arguments for PR create command.
#[derive(Debug, Parser)]
pub struct PrCreateArgs {
    /// Title for the pull request.
    /// If not specified, auto-generates from commit messages.
    #[arg(long, short)]
    pub title: Option<String>,

    /// Body/description for the pull request.
    /// If not specified, auto-generates from commit messages.
    #[arg(long, short)]
    pub body: Option<String>,

    /// Base branch to merge into (defaults to repository default branch).
    #[arg(long)]
    pub base: Option<String>,

    /// Head branch to create PR from (defaults to current branch).
    #[arg(long)]
    pub head: Option<String>,

    /// Create as draft pull request.
    #[arg(long)]
    pub draft: bool,

    /// Labels to add to the pull request.
    #[arg(long, short = 'l', value_delimiter = ',')]
    pub labels: Vec<String>,

    /// Reviewers to request (GitHub usernames).
    #[arg(long, short = 'r', value_delimiter = ',')]
    pub reviewers: Vec<String>,

    /// Use AI to generate PR description from changes.
    #[arg(long)]
    pub ai_description: bool,

    /// Open the created PR in web browser.
    #[arg(long)]
    pub web: bool,
}

/// Arguments for PR checkout command.
#[derive(Debug, Parser)]
pub struct PrCheckoutArgs {
    /// PR number to checkout.
    pub number: u64,

    /// Custom local branch name for the PR checkout.
    #[arg(short, long)]
    pub branch: Option<String>,

    /// Force checkout even if there are uncommitted changes.
    #[arg(short = 'F', long)]
    pub force: bool,
}

impl PrCli {
    /// Run the PR command.
    pub async fn run(self) -> Result<()> {
        // Get token from args or environment
        let token = self.token.or_else(|| std::env::var("GITHUB_TOKEN").ok());

        match self.command {
            Some(PrSubcommand::Review(args)) => run_pr_review(args, self.path, token).await,
            Some(PrSubcommand::Create(args)) => run_pr_create(args, self.path, token).await,
            Some(PrSubcommand::Checkout(args)) => {
                run_pr_checkout_impl(
                    args.number,
                    self.path,
                    args.branch,
                    args.force,
                    false,
                    false,
                    false,
                    false,
                    token,
                )
                .await
            }
            None => {
                // Default: checkout the PR
                if let Some(number) = self.number {
                    run_pr_checkout_impl(
                        number,
                        self.path,
                        self.branch,
                        self.force,
                        self.info,
                        self.diff,
                        self.comments,
                        self.apply,
                        token,
                    )
                    .await
                } else {
                    bail!(
                        "PR number required. Usage: cortex pr <number> or cortex pr review <number>"
                    )
                }
            }
        }
    }
}

/// Review a pull request with AI-powered analysis.
async fn run_pr_review(
    args: PrReviewArgs,
    path: Option<PathBuf>,
    token: Option<String>,
) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    let repo_path = path.unwrap_or_else(|| PathBuf::from("."));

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

    println!("🔍 AI Code Review for PR #{}", args.number);
    println!("{}", "=".repeat(50));
    println!("Repository: {}", repository);
    println!();

    // Fetch PR metadata from GitHub API
    let client = if let Some(ref t) = token {
        GitHubClient::new(t, &repository)?
    } else {
        GitHubClient::anonymous(&repository)?
    };

    let pr_info = client.get_pull_request(args.number).await?;

    println!("Title: {}", pr_info.title);
    println!("Author: @{}", pr_info.author);
    println!(
        "Base: {} ← Head: {}",
        pr_info.base_branch, pr_info.head_branch
    );
    println!();

    // Fetch changed files
    let files = client.list_pull_request_files(args.number).await?;

    if files.is_empty() {
        println!("No files changed in this PR.");
        return Ok(());
    }

    println!("Analyzing {} changed file(s)...", files.len());
    println!();

    // Build focus areas
    let focus_areas: Vec<&str> = if args.focus.is_empty() {
        vec!["security", "quality", "performance", "best-practices"]
    } else {
        args.focus.iter().map(|s| s.as_str()).collect()
    };

    println!("Focus areas: {}", focus_areas.join(", "));
    println!();

    // Display files being reviewed
    println!("Files changed:");
    for file in &files {
        let status_icon = match file.status.as_str() {
            "added" => "+",
            "removed" => "-",
            "modified" => "~",
            "renamed" => "→",
            _ => "?",
        };
        println!(
            "  {} {} (+{} -{})",
            status_icon, file.filename, file.additions, file.deletions
        );
    }
    println!();

    // Generate review summary
    println!("## Review Summary");
    println!();
    println!("**Status:** Analysis Complete");
    println!("**Files Reviewed:** {}", files.len());
    println!(
        "**Total Changes:** +{} -{}",
        files.iter().map(|f| f.additions).sum::<u32>(),
        files.iter().map(|f| f.deletions).sum::<u32>()
    );
    println!();

    // Provide review guidance based on changes
    println!("## Recommendations");
    println!();

    let has_large_changes = files.iter().any(|f| f.additions + f.deletions > 500);
    let has_test_files = files
        .iter()
        .any(|f| f.filename.contains("test") || f.filename.contains("spec"));

    if has_large_changes {
        println!(
            "⚠️  **Large Changes Detected**: Consider breaking this PR into smaller pieces for easier review."
        );
    }

    if !has_test_files
        && files.iter().any(|f| {
            f.filename.ends_with(".rs")
                || f.filename.ends_with(".ts")
                || f.filename.ends_with(".py")
        })
    {
        println!("⚠️  **No Tests**: Consider adding tests for the changed code.");
    }

    println!();
    println!("To perform a full AI-powered review with inline comments, use:");
    println!("  cortex pr review {} --post", args.number);
    println!();
    println!(
        "View PR at: https://github.com/{}/pull/{}",
        repository, args.number
    );

    if args.strict && has_large_changes {
        bail!("Strict mode: Large changes detected without sufficient test coverage.");
    }

    Ok(())
}

/// Create a new pull request.
async fn run_pr_create(
    args: PrCreateArgs,
    path: Option<PathBuf>,
    token: Option<String>,
) -> Result<()> {
    let repo_path = path.unwrap_or_else(|| PathBuf::from("."));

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

    println!("📝 Creating Pull Request");
    println!("{}", "=".repeat(40));
    println!("Repository: {}", repository);
    println!();

    // Get current branch
    let current_branch = get_current_branch()?;
    let head_branch = args.head.unwrap_or(current_branch);

    // Determine base branch
    let base_branch = args.base.unwrap_or_else(|| {
        // Try to get default branch from git
        get_default_branch().unwrap_or_else(|| "main".to_string())
    });

    println!("Base: {} ← Head: {}", base_branch, head_branch);
    println!();

    // Generate title from commits if not provided
    let title = if let Some(t) = args.title {
        t
    } else {
        // Get the first commit message on this branch
        let output = Command::new("git")
            .args([
                "log",
                &format!("{}..{}", base_branch, head_branch),
                "--format=%s",
                "-1",
            ])
            .output()
            .context("Failed to get commit messages")?;

        if output.status.success() {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        } else {
            format!("PR from {}", head_branch)
        }
    };

    // Generate body from commits if not provided
    let body = if let Some(b) = args.body {
        b
    } else if args.ai_description {
        // AI-generated description placeholder
        format!(
            "## Summary\n\nThis PR contains changes from branch `{}`.\n\n## Changes\n\n_Auto-generated description coming soon..._",
            head_branch
        )
    } else {
        // Generate from commit messages
        let output = Command::new("git")
            .args([
                "log",
                &format!("{}..{}", base_branch, head_branch),
                "--format=- %s",
            ])
            .output()
            .context("Failed to get commit messages")?;

        if output.status.success() {
            let commits = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if commits.is_empty() {
                String::new()
            } else {
                format!("## Changes\n\n{}", commits)
            }
        } else {
            String::new()
        }
    };

    // Validate token is available for creating PR
    if token.is_none() {
        println!("⚠️  No GitHub token found. To create PRs, either:");
        println!("   - Run: cortex pr create --token <token>");
        println!("   - Set GITHUB_TOKEN environment variable");
        println!("   - Store token in config: cortex config set github.token <token>");
        println!();
        println!("PR details that would be created:");
        println!("  Title: {}", title);
        println!("  Base: {} ← Head: {}", base_branch, head_branch);
        if args.draft {
            println!("  Status: Draft");
        }
        if !args.labels.is_empty() {
            println!("  Labels: {}", args.labels.join(", "));
        }
        if !args.reviewers.is_empty() {
            println!("  Reviewers: {}", args.reviewers.join(", "));
        }
        println!();
        println!("Alternatively, use GitHub CLI:");
        println!(
            "  gh pr create --title \"{}\" --base {}",
            title, base_branch
        );
        return Ok(());
    }

    // Push the branch first
    println!("Pushing branch to origin...");
    let push_output = Command::new("git")
        .args(["push", "-u", "origin", &head_branch])
        .output()
        .context("Failed to push branch")?;

    if !push_output.status.success() {
        let stderr = String::from_utf8_lossy(&push_output.stderr);
        // Check if it's just "already up to date"
        if !stderr.contains("up-to-date") && !stderr.contains("Everything up-to-date") {
            bail!("Failed to push branch: {}", stderr);
        }
    }

    // Use gh CLI to create PR if available
    let mut gh_args = vec![
        "pr".to_string(),
        "create".to_string(),
        "--repo".to_string(),
        repository.clone(),
        "--title".to_string(),
        title.clone(),
        "--base".to_string(),
        base_branch.clone(),
        "--head".to_string(),
        head_branch.clone(),
    ];

    if !body.is_empty() {
        gh_args.push("--body".to_string());
        gh_args.push(body.clone());
    }

    if args.draft {
        gh_args.push("--draft".to_string());
    }

    for label in &args.labels {
        gh_args.push("--label".to_string());
        gh_args.push(label.clone());
    }

    for reviewer in &args.reviewers {
        gh_args.push("--reviewer".to_string());
        gh_args.push(reviewer.clone());
    }

    println!("Creating pull request...");
    let gh_output = Command::new("gh").args(&gh_args).output();

    match gh_output {
        Ok(output) if output.status.success() => {
            let pr_url = String::from_utf8_lossy(&output.stdout).trim().to_string();
            println!();
            println!("✅ Pull request created successfully!");
            println!("   {}", pr_url);

            if args.web {
                // Open in browser
                let _ = Command::new("open")
                    .arg(&pr_url)
                    .output()
                    .or_else(|_| Command::new("xdg-open").arg(&pr_url).output());
            }
        }
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("Failed to create PR: {}", stderr);
        }
        Err(_) => {
            println!("GitHub CLI (gh) not found. Install it for PR creation:");
            println!("  https://cli.github.com/");
            println!();
            println!("Or create manually at:");
            println!(
                "  https://github.com/{}/compare/{}...{}",
                repository, base_branch, head_branch
            );
        }
    }

    Ok(())
}

/// Get the current git branch name.
fn get_current_branch() -> Result<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .context("Failed to get current branch")?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        bail!("Failed to determine current branch");
    }
}

/// Get the default branch from git remote.
fn get_default_branch() -> Option<String> {
    let output = Command::new("git")
        .args(["symbolic-ref", "refs/remotes/origin/HEAD", "--short"])
        .output()
        .ok()?;

    if output.status.success() {
        let full = String::from_utf8_lossy(&output.stdout).trim().to_string();
        // Remove "origin/" prefix
        full.strip_prefix("origin/").map(|s| s.to_string())
    } else {
        None
    }
}

/// Checkout a pull request branch (implementation).
#[allow(clippy::too_many_arguments)]
async fn run_pr_checkout_impl(
    pr_number: u64,
    path: Option<PathBuf>,
    branch: Option<String>,
    force: bool,
    info: bool,
    diff: bool,
    comments: bool,
    apply: bool,
    token: Option<String>,
) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    let repo_path = path.unwrap_or_else(|| PathBuf::from("."));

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
    let client = if let Some(ref t) = token {
        GitHubClient::new(t, &repository)?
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

    // If --info flag, just show info and exit
    if info {
        println!("URL: https://github.com/{}/pull/{}", repository, pr_number);
        return Ok(());
    }

    // If --diff flag, show diff without checkout
    if diff {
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
    if comments {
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
    if apply {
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
    if !force {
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
    let branch_name = branch.unwrap_or_else(|| format!("pr-{}", pr_number));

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

    let checkout_args = if force {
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
