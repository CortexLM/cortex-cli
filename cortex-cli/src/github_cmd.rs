//! GitHub integration commands.
//!
//! Provides commands for GitHub Actions integration:
//! - `Cortex github install` - Install GitHub Actions workflow
//! - `Cortex github run` - Run GitHub agent in Actions context
//! - `Cortex github status` - Check installation status

use anyhow::{Context, Result, bail};
use clap::Parser;
use std::path::PathBuf;

/// GitHub integration CLI.
#[derive(Debug, Parser)]
pub struct GitHubCli {
    #[command(subcommand)]
    pub subcommand: GitHubSubcommand,
}

/// GitHub subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum GitHubSubcommand {
    /// Install GitHub Actions workflow for Cortex CI/CD automation.
    Install(InstallArgs),

    /// Run GitHub agent in Actions context.
    Run(RunArgs),

    /// Check GitHub Actions installation status.
    Status(StatusArgs),
}

/// Arguments for install command.
#[derive(Debug, Parser)]
pub struct InstallArgs {
    /// Path to the repository root (defaults to current directory).
    #[arg(short, long)]
    pub path: Option<PathBuf>,

    /// Force overwrite existing workflow file.
    #[arg(short, long)]
    pub force: bool,

    /// Include PR review automation.
    #[arg(long, default_value_t = true)]
    pub pr_review: bool,

    /// Include issue automation.
    #[arg(long, default_value_t = true)]
    pub issue_automation: bool,

    /// Custom workflow name.
    #[arg(long, default_value = "Cortex")]
    pub workflow_name: String,
}

/// Arguments for run command.
#[derive(Debug, Parser)]
pub struct RunArgs {
    /// GitHub event type (issue_comment, pull_request, issues, etc.).
    #[arg(long, short)]
    pub event: String,

    /// GitHub token for API access.
    #[arg(long, short)]
    pub token: Option<String>,

    /// Path to the event payload JSON file.
    #[arg(long)]
    pub event_path: Option<PathBuf>,

    /// GitHub repository (owner/repo format).
    #[arg(long)]
    pub repository: Option<String>,

    /// GitHub run ID.
    #[arg(long)]
    pub run_id: Option<String>,

    /// Dry run mode - don't execute, just show what would happen.
    #[arg(long)]
    pub dry_run: bool,
}

/// Arguments for status command.
#[derive(Debug, Parser)]
pub struct StatusArgs {
    /// Path to the repository root (defaults to current directory).
    #[arg(short, long)]
    pub path: Option<PathBuf>,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

impl GitHubCli {
    /// Run the GitHub command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            GitHubSubcommand::Install(args) => run_install(args).await,
            GitHubSubcommand::Run(args) => run_github_agent(args).await,
            GitHubSubcommand::Status(args) => run_status(args).await,
        }
    }
}

/// Install GitHub Actions workflow.
async fn run_install(args: InstallArgs) -> Result<()> {
    use cortex_engine::github::{WorkflowConfig, generate_workflow};
    use cortex_engine::security::sanitize_filename;

    // Sanitize workflow name to prevent path traversal attacks
    let sanitized_name = sanitize_filename(&args.workflow_name);
    if sanitized_name.is_empty() {
        bail!(
            "Invalid workflow name: '{}' contains only invalid characters",
            args.workflow_name
        );
    }

    let repo_path = args.path.unwrap_or_else(|| PathBuf::from("."));
    let workflows_dir = repo_path.join(".github").join("workflows");
    let workflow_file = workflows_dir.join(format!("{}.yml", sanitized_name));

    // Check if workflow already exists
    if workflow_file.exists() && !args.force {
        bail!(
            "Workflow file already exists: {}\nUse --force to overwrite.",
            workflow_file.display()
        );
    }

    // Generate workflow configuration
    let config = WorkflowConfig {
        name: sanitized_name.clone(),
        pr_review: args.pr_review,
        issue_automation: args.issue_automation,
    };

    let workflow_content = generate_workflow(&config);

    // Create directories if needed
    std::fs::create_dir_all(&workflows_dir)
        .with_context(|| format!("Failed to create directory: {}", workflows_dir.display()))?;

    // Write workflow file
    std::fs::write(&workflow_file, &workflow_content)
        .with_context(|| format!("Failed to write workflow file: {}", workflow_file.display()))?;

    println!("✅ GitHub Actions workflow installed!");
    println!("   Location: {}", workflow_file.display());
    println!();
    println!("Next steps:");
    println!("  1. Add cortex_API_KEY to your repository secrets");
    println!("     Settings → Secrets and variables → Actions → New repository secret");
    println!();
    println!("  2. Commit and push the workflow file:");
    println!("     git add .github/workflows/{}.yml", sanitized_name);
    println!("     git commit -m \"Add Cortex CI/CD automation\"");
    println!("     git push");
    println!();
    println!("Features enabled:");
    if args.pr_review {
        println!("  • PR review automation (triggered on pull_request events)");
    }
    if args.issue_automation {
        println!("  • Issue automation (triggered on issue_comment events)");
    }

    Ok(())
}

/// Run GitHub agent in Actions context.
async fn run_github_agent(args: RunArgs) -> Result<()> {
    use cortex_engine::github::{GitHubEvent, parse_event};

    let token = args.token.ok_or_else(|| {
        anyhow::anyhow!("GitHub token required. Set GITHUB_TOKEN env var or use --token")
    })?;

    let repository = args.repository.ok_or_else(|| {
        anyhow::anyhow!(
            "GitHub repository required. Set GITHUB_REPOSITORY env var or use --repository"
        )
    })?;

    // Parse the event payload
    let event_path = args.event_path.ok_or_else(|| {
        anyhow::anyhow!(
            "Event payload path required. Set GITHUB_EVENT_PATH env var or use --event-path"
        )
    })?;

    let event_content = std::fs::read_to_string(&event_path)
        .with_context(|| format!("Failed to read event file: {}", event_path.display()))?;

    let event = parse_event(&args.event, &event_content)
        .with_context(|| format!("Failed to parse {} event", args.event))?;

    println!("🤖 Cortex GitHub Agent");
    println!("{}", "=".repeat(40));
    println!("Repository: {}", repository);
    println!("Event type: {}", args.event);
    if let Some(ref run_id) = args.run_id {
        println!("Run ID: {}", run_id);
    }
    println!();

    if args.dry_run {
        println!("🔍 Dry run mode - not executing");
        println!();
        print_event_summary(&event);
        return Ok(());
    }

    // Execute the appropriate agent based on event type
    match event {
        GitHubEvent::IssueComment(comment) => {
            handle_issue_comment(&token, &repository, &comment).await?;
        }
        GitHubEvent::PullRequest(pr) => {
            handle_pull_request(&token, &repository, &pr).await?;
        }
        GitHubEvent::PullRequestReview(review) => {
            handle_pull_request_review(&token, &repository, &review).await?;
        }
        GitHubEvent::Issues(issue) => {
            handle_issue(&token, &repository, &issue).await?;
        }
        GitHubEvent::Unknown(event_type) => {
            println!("⚠️  Unknown event type: {}", event_type);
            println!(
                "   Supported events: issue_comment, pull_request, pull_request_review, issues"
            );
        }
    }

    Ok(())
}

/// Print event summary for dry run mode.
fn print_event_summary(event: &cortex_engine::github::GitHubEvent) {
    use cortex_engine::github::GitHubEvent;

    match event {
        GitHubEvent::IssueComment(comment) => {
            println!("Event: Issue Comment");
            println!("  Action: {}", comment.action);
            println!("  Issue #: {}", comment.issue_number);
            println!("  Author: {}", comment.author);
            println!(
                "  Body preview: {}...",
                comment.body.chars().take(100).collect::<String>()
            );
        }
        GitHubEvent::PullRequest(pr) => {
            println!("Event: Pull Request");
            println!("  Action: {}", pr.action);
            println!("  PR #: {}", pr.number);
            println!("  Title: {}", pr.title);
            println!("  Author: {}", pr.author);
            println!("  Base: {} ← Head: {}", pr.base_branch, pr.head_branch);
        }
        GitHubEvent::PullRequestReview(review) => {
            println!("Event: Pull Request Review");
            println!("  Action: {}", review.action);
            println!("  PR #: {}", review.pr_number);
            println!("  Reviewer: {}", review.reviewer);
            println!("  State: {}", review.state);
        }
        GitHubEvent::Issues(issue) => {
            println!("Event: Issue");
            println!("  Action: {}", issue.action);
            println!("  Issue #: {}", issue.number);
            println!("  Title: {}", issue.title);
            println!("  Author: {}", issue.author);
        }
        GitHubEvent::Unknown(event_type) => {
            println!("Event: Unknown ({})", event_type);
        }
    }
}

/// Handle issue comment events.
async fn handle_issue_comment(
    token: &str,
    repository: &str,
    comment: &cortex_engine::github::IssueCommentEvent,
) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    println!("📝 Processing issue comment on #{}", comment.issue_number);
    println!("   Author: {}", comment.author);
    println!("   Action: {}", comment.action);

    // Only process new comments (not edits or deletions)
    if comment.action != "created" {
        println!("   Skipping: action is '{}'", comment.action);
        return Ok(());
    }

    // Check if comment mentions Cortex or starts with /Cortex
    let is_cortex_mention = comment.body.contains("@Cortex")
        || comment.body.starts_with("/Cortex")
        || comment.body.to_lowercase().contains("Cortex help");

    if !is_cortex_mention {
        println!("   Skipping: no Cortex mention detected");
        return Ok(());
    }

    println!("   🤖 Cortex command detected!");

    // Initialize GitHub client
    let client = GitHubClient::new(token, repository)?;

    // Parse the command from the comment
    let command = parse_cortex_command(&comment.body);

    // Add reaction to show we're processing
    client.add_reaction(comment.comment_id, "eyes").await?;

    // Process the command
    let response = match command.as_str() {
        "help" => get_help_message(),
        "review" => {
            if comment.is_pull_request {
                "Starting code review... (not yet implemented)".to_string()
            } else {
                "This command is only available on pull requests.".to_string()
            }
        }
        "fix" => "Analyzing and suggesting fixes... (not yet implemented)".to_string(),
        _ => format!(
            "Unknown command: `{}`\n\nUse `/Cortex help` to see available commands.",
            command
        ),
    };

    // Post response comment
    client
        .create_comment(comment.issue_number, &response)
        .await?;

    // Add success reaction
    client.add_reaction(comment.comment_id, "rocket").await?;

    println!("   ✅ Response posted");

    Ok(())
}

/// Handle pull request events.
async fn handle_pull_request(
    token: &str,
    repository: &str,
    pr: &cortex_engine::github::PullRequestEvent,
) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    println!("🔀 Processing pull request #{}", pr.number);
    println!("   Title: {}", pr.title);
    println!("   Action: {}", pr.action);
    println!("   Author: {}", pr.author);

    // Only process opened or synchronized PRs
    if !matches!(pr.action.as_str(), "opened" | "synchronize" | "reopened") {
        println!("   Skipping: action is '{}'", pr.action);
        return Ok(());
    }

    let client = GitHubClient::new(token, repository)?;

    // Auto-review on PR open (if enabled)
    if pr.action == "opened" {
        println!("   📋 New PR opened - preparing welcome message");

        let welcome_message = format!(
            "👋 Thanks for opening this PR, @{}!\n\n\
            I'm Cortex, your AI coding assistant. I can help with:\n\
            - `/Cortex review` - Get a code review\n\
            - `/Cortex help` - See all available commands\n\n\
            I'll analyze this PR automatically when ready.",
            pr.author
        );

        client.create_comment(pr.number, &welcome_message).await?;
    }

    // For synchronize events (new commits pushed)
    if pr.action == "synchronize" {
        println!("   🔄 New commits pushed to PR");
        // Could trigger re-review here
    }

    Ok(())
}

/// Handle pull request review events.
async fn handle_pull_request_review(
    _token: &str,
    _repository: &str,
    review: &cortex_engine::github::PullRequestReviewEvent,
) -> Result<()> {
    println!("📝 Processing PR review on #{}", review.pr_number);
    println!("   Reviewer: {}", review.reviewer);
    println!("   State: {}", review.state);
    println!("   Action: {}", review.action);

    // Could respond to review requests here
    println!("   ℹ️  PR review events not yet implemented");

    Ok(())
}

/// Handle issue events.
async fn handle_issue(
    token: &str,
    repository: &str,
    issue: &cortex_engine::github::IssueEvent,
) -> Result<()> {
    use cortex_engine::github::GitHubClient;

    println!("📋 Processing issue #{}", issue.number);
    println!("   Title: {}", issue.title);
    println!("   Action: {}", issue.action);

    // Only greet on new issues
    if issue.action != "opened" {
        println!("   Skipping: action is '{}'", issue.action);
        return Ok(());
    }

    let client = GitHubClient::new(token, repository)?;

    // Check if issue mentions Cortex
    let is_cortex_related = issue.title.to_lowercase().contains("Cortex")
        || issue.body.to_lowercase().contains("Cortex")
        || issue
            .labels
            .iter()
            .any(|l| l.to_lowercase().contains("Cortex"));

    if is_cortex_related {
        let greeting = format!(
            "👋 Thanks for opening this issue, @{}!\n\n\
            I'm Cortex, your AI coding assistant. I'll analyze this issue and provide suggestions.\n\n\
            In the meantime, you can use `/Cortex help` to see what I can do.",
            issue.author
        );

        client.create_comment(issue.number, &greeting).await?;
    }

    Ok(())
}

/// Parse a Cortex command from comment text.
fn parse_cortex_command(text: &str) -> String {
    // Look for /Cortex <command> pattern
    if let Some(pos) = text.find("/Cortex") {
        let after_Cortex = &text[pos + 7..];
        let command = after_Cortex.split_whitespace().next().unwrap_or("help");
        return command.to_string();
    }

    // Look for @Cortex <command> pattern
    if let Some(pos) = text.find("@Cortex") {
        let after_Cortex = &text[pos + 7..];
        let command = after_Cortex.split_whitespace().next().unwrap_or("help");
        return command.to_string();
    }

    "help".to_string()
}

/// Get help message for Cortex commands.
fn get_help_message() -> String {
    r#"## 🤖 Cortex Commands

| Command | Description |
|---------|-------------|
| `/Cortex help` | Show this help message |
| `/Cortex review` | Request a code review (PRs only) |
| `/Cortex fix` | Suggest fixes for issues |
| `/Cortex explain` | Explain the code changes |
| `/Cortex test` | Suggest tests for changes |

### Tips
- Mention `@Cortex` anywhere in your comment to get my attention
- I automatically review new pull requests when configured
- Use labels like `Cortex:review` to trigger specific actions

[Learn more](https://docs.cortex.ai/github)"#
        .to_string()
}

/// Check GitHub Actions installation status.
async fn run_status(args: StatusArgs) -> Result<()> {
    let repo_path = args.path.unwrap_or_else(|| PathBuf::from("."));

    let mut status = InstallationStatus::default();

    // Check for workflow files
    let workflows_dir = repo_path.join(".github").join("workflows");
    if workflows_dir.exists() {
        for entry in std::fs::read_dir(&workflows_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "yml" || e == "yaml") {
                let content = std::fs::read_to_string(&path)?;
                if content.contains("Cortex") {
                    status.workflow_installed = true;
                    status.workflow_path = Some(path.clone());

                    // Check workflow features
                    if content.contains("issue_comment") {
                        status.features.push("issue_comment".to_string());
                    }
                    if content.contains("pull_request") {
                        status.features.push("pull_request".to_string());
                    }
                    if content.contains("issues") {
                        status.features.push("issues".to_string());
                    }
                    break;
                }
            }
        }
    }

    // Check for .github directory
    status.github_dir_exists = repo_path.join(".github").exists();

    // Check if we're in a git repo
    status.is_git_repo = repo_path.join(".git").exists();

    if args.json {
        let json = serde_json::to_string_pretty(&status)?;
        println!("{}", json);
        return Ok(());
    }

    println!("GitHub Actions Status");
    println!("{}", "=".repeat(40));
    println!();

    if !status.is_git_repo {
        println!("⚠️  Not a git repository");
        println!("   Run this command from a git repository root.");
        return Ok(());
    }

    if !status.github_dir_exists {
        println!("❌ .github directory not found");
        println!("   Run `Cortex github install` to set up GitHub Actions.");
        return Ok(());
    }

    if status.workflow_installed {
        println!("✅ Cortex workflow installed");
        if let Some(ref path) = status.workflow_path {
            println!("   Path: {}", path.display());
        }
        println!();
        println!("Features enabled:");
        for feature in &status.features {
            println!("  • {}", feature);
        }
    } else {
        println!("❌ Cortex workflow not found");
        println!("   Run `Cortex github install` to set up GitHub Actions.");
    }

    Ok(())
}

/// Installation status information.
#[derive(Debug, Default, serde::Serialize)]
struct InstallationStatus {
    is_git_repo: bool,
    github_dir_exists: bool,
    workflow_installed: bool,
    workflow_path: Option<PathBuf>,
    features: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_engine::security::sanitize_filename;

    #[test]
    fn test_parse_cortex_command() {
        assert_eq!(parse_cortex_command("/Cortex help"), "help");
        assert_eq!(parse_cortex_command("/Cortex review"), "review");
        assert_eq!(parse_cortex_command("@Cortex fix"), "fix");
        assert_eq!(parse_cortex_command("Please @Cortex help me"), "help");
        assert_eq!(parse_cortex_command("No command here"), "help");
    }

    #[test]
    fn test_get_help_message() {
        let help = get_help_message();
        assert!(help.contains("/Cortex help"));
        assert!(help.contains("/Cortex review"));
    }

    #[test]
    fn test_workflow_name_sanitization() {
        // Path traversal attempts should be sanitized
        assert_eq!(sanitize_filename("../../../malicious"), "malicious");
        assert_eq!(sanitize_filename("..\\..\\malicious"), "malicious");
        assert_eq!(sanitize_filename("foo/bar"), "foobar");
        assert_eq!(sanitize_filename("foo\\bar"), "foobar");

        // Normal names should pass through
        assert_eq!(sanitize_filename("Cortex"), "Cortex");
        assert_eq!(sanitize_filename("my-workflow"), "my-workflow");
        assert_eq!(sanitize_filename("workflow_test"), "workflow_test");

        // Leading dots should be removed
        assert_eq!(sanitize_filename(".hidden"), "hidden");
        assert_eq!(sanitize_filename("...dots"), "dots");
    }
}
