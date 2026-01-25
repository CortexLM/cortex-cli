//! GitHub integration commands.
//!
//! Provides commands for interacting with GitHub API
//! including repos, PRs, issues, and actions.

use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::info;

use crate::error::CommandError;
use crate::state::AppState;

/// GitHub repository info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubRepo {
    pub id: i64,
    pub name: String,
    pub full_name: String,
    pub description: Option<String>,
    pub default_branch: String,
    pub private: bool,
    pub html_url: String,
}

/// GitHub pull request info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubPr {
    pub number: i64,
    pub title: String,
    pub body: Option<String>,
    pub state: String,
    pub html_url: String,
    pub head_branch: String,
    pub base_branch: String,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    pub draft: bool,
    pub mergeable: Option<bool>,
}

/// GitHub issue info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubIssue {
    pub number: i64,
    pub title: String,
    pub body: Option<String>,
    pub state: String,
    pub html_url: String,
    pub author: String,
    pub labels: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// GitHub check status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubCheck {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub html_url: Option<String>,
}

/// Get GitHub token from environment.
fn get_github_token() -> Result<String, CommandError> {
    std::env::var("GITHUB_TOKEN")
        .or_else(|_| std::env::var("GH_TOKEN"))
        .map_err(|_| {
            CommandError::ValidationError(
                "GitHub token not found. Set GITHUB_TOKEN or GH_TOKEN environment variable."
                    .to_string(),
            )
        })
}

/// List repositories the user has access to.
#[tauri::command]
pub async fn list_github_repos(
    _state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<GitHubRepo>, CommandError> {
    let limit = limit.unwrap_or(30);
    info!(limit = limit, "Listing GitHub repos");

    let token = get_github_token()?;

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()
        .map_err(|e| CommandError::EngineError(format!("Failed to create GitHub client: {}", e)))?;

    let repos = octocrab
        .current()
        .list_repos_for_authenticated_user()
        .per_page(limit as u8)
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to list repos: {}", e)))?;

    let result: Vec<GitHubRepo> = repos
        .items
        .into_iter()
        .map(|r| GitHubRepo {
            id: r.id.0 as i64,
            name: r.name,
            full_name: r.full_name.unwrap_or_default(),
            description: r.description,
            default_branch: r.default_branch.unwrap_or_else(|| "main".to_string()),
            private: r.private.unwrap_or(false),
            html_url: r.html_url.map(|u| u.to_string()).unwrap_or_default(),
        })
        .collect();

    info!(count = result.len(), "Repos listed");
    Ok(result)
}

/// List pull requests for a repository.
#[tauri::command]
pub async fn list_github_prs(
    _state: State<'_, AppState>,
    owner: String,
    repo: String,
    state: Option<String>,
) -> Result<Vec<GitHubPr>, CommandError> {
    info!(owner = %owner, repo = %repo, "Listing GitHub PRs");

    let token = get_github_token()?;

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()
        .map_err(|e| CommandError::EngineError(format!("Failed to create GitHub client: {}", e)))?;

    let pr_state = match state.as_deref() {
        Some("open") => octocrab::params::State::Open,
        Some("closed") => octocrab::params::State::Closed,
        _ => octocrab::params::State::All,
    };

    let prs = octocrab
        .pulls(&owner, &repo)
        .list()
        .state(pr_state)
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to list PRs: {}", e)))?;

    let result: Vec<GitHubPr> = prs
        .items
        .into_iter()
        .map(|pr| GitHubPr {
            number: pr.number as i64,
            title: pr.title.unwrap_or_default(),
            body: pr.body,
            state: format!(
                "{:?}",
                pr.state.unwrap_or(octocrab::models::IssueState::Open)
            )
            .to_lowercase(),
            html_url: pr.html_url.map(|u| u.to_string()).unwrap_or_default(),
            head_branch: pr.head.ref_field,
            base_branch: pr.base.ref_field,
            author: pr.user.map(|u| u.login).unwrap_or_default(),
            created_at: pr.created_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
            updated_at: pr.updated_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
            draft: pr.draft.unwrap_or(false),
            mergeable: pr.mergeable,
        })
        .collect();

    info!(count = result.len(), "PRs listed");
    Ok(result)
}

/// List issues for a repository.
#[tauri::command]
pub async fn list_github_issues(
    _state: State<'_, AppState>,
    owner: String,
    repo: String,
    state: Option<String>,
) -> Result<Vec<GitHubIssue>, CommandError> {
    info!(owner = %owner, repo = %repo, "Listing GitHub issues");

    let token = get_github_token()?;

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()
        .map_err(|e| CommandError::EngineError(format!("Failed to create GitHub client: {}", e)))?;

    let issue_state = match state.as_deref() {
        Some("open") => octocrab::params::State::Open,
        Some("closed") => octocrab::params::State::Closed,
        _ => octocrab::params::State::All,
    };

    let issues = octocrab
        .issues(&owner, &repo)
        .list()
        .state(issue_state)
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to list issues: {}", e)))?;

    let result: Vec<GitHubIssue> = issues
        .items
        .into_iter()
        .filter(|i| i.pull_request.is_none())
        .map(|i| GitHubIssue {
            number: i.number as i64,
            title: i.title,
            body: i.body,
            state: format!("{:?}", i.state).to_lowercase(),
            html_url: i.html_url.to_string(),
            author: i.user.login,
            labels: i.labels.into_iter().map(|l| l.name).collect(),
            created_at: i.created_at.to_rfc3339(),
            updated_at: i.updated_at.to_rfc3339(),
        })
        .collect();

    info!(count = result.len(), "Issues listed");
    Ok(result)
}

/// Create a new pull request.
#[tauri::command]
pub async fn create_github_pr(
    _state: State<'_, AppState>,
    owner: String,
    repo: String,
    title: String,
    body: Option<String>,
    head_branch: String,
    base_branch: String,
    draft: Option<bool>,
) -> Result<GitHubPr, CommandError> {
    info!(
        owner = %owner,
        repo = %repo,
        title = %title,
        head = %head_branch,
        base = %base_branch,
        "Creating GitHub PR"
    );

    let token = get_github_token()?;

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()
        .map_err(|e| CommandError::EngineError(format!("Failed to create GitHub client: {}", e)))?;

    let pr = octocrab
        .pulls(&owner, &repo)
        .create(&title, &head_branch, &base_branch)
        .body(body.unwrap_or_default())
        .draft(draft.unwrap_or(false))
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to create PR: {}", e)))?;

    info!(number = pr.number, "PR created");

    Ok(GitHubPr {
        number: pr.number as i64,
        title: pr.title.unwrap_or_default(),
        body: pr.body,
        state: format!(
            "{:?}",
            pr.state.unwrap_or(octocrab::models::IssueState::Open)
        )
        .to_lowercase(),
        html_url: pr.html_url.map(|u| u.to_string()).unwrap_or_default(),
        head_branch: pr.head.ref_field,
        base_branch: pr.base.ref_field,
        author: pr.user.map(|u| u.login).unwrap_or_default(),
        created_at: pr.created_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
        updated_at: pr.updated_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
        draft: pr.draft.unwrap_or(false),
        mergeable: pr.mergeable,
    })
}

/// Get check runs for a PR.
#[tauri::command]
pub async fn get_pr_checks(
    _state: State<'_, AppState>,
    owner: String,
    repo: String,
    pr_number: i64,
) -> Result<Vec<GitHubCheck>, CommandError> {
    info!(owner = %owner, repo = %repo, pr = pr_number, "Getting PR checks");

    let token = get_github_token()?;

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()
        .map_err(|e| CommandError::EngineError(format!("Failed to create GitHub client: {}", e)))?;

    let pr = octocrab
        .pulls(&owner, &repo)
        .get(pr_number as u64)
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to get PR: {}", e)))?;

    let head_sha = pr.head.sha;

    let checks: octocrab::models::checks::ListCheckRuns = octocrab
        .checks(&owner, &repo)
        .list_check_runs_for_git_ref(octocrab::params::repos::Commitish(head_sha.clone()))
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to get checks: {}", e)))?;

    let result: Vec<GitHubCheck> = checks
        .check_runs
        .into_iter()
        .map(|c| GitHubCheck {
            name: c.name,
            status: "completed".to_string(), // octocrab doesn't expose status directly
            conclusion: c
                .conclusion
                .map(|conc| format!("{:?}", conc).to_lowercase()),
            html_url: c.html_url.map(|u| u.to_string()),
        })
        .collect();

    info!(count = result.len(), "Checks retrieved");
    Ok(result)
}

/// Merge a pull request.
#[tauri::command]
pub async fn merge_github_pr(
    _state: State<'_, AppState>,
    owner: String,
    repo: String,
    pr_number: i64,
    commit_title: Option<String>,
    commit_message: Option<String>,
    merge_method: Option<String>,
) -> Result<bool, CommandError> {
    info!(owner = %owner, repo = %repo, pr = pr_number, "Merging PR");

    let token = get_github_token()?;

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()
        .map_err(|e| CommandError::EngineError(format!("Failed to create GitHub client: {}", e)))?;

    let method = match merge_method.as_deref() {
        Some("squash") => octocrab::params::pulls::MergeMethod::Squash,
        Some("rebase") => octocrab::params::pulls::MergeMethod::Rebase,
        _ => octocrab::params::pulls::MergeMethod::Merge,
    };

    let pulls = octocrab.pulls(&owner, &repo);
    let mut merge = pulls.merge(pr_number as u64);

    if let Some(ref title) = commit_title {
        merge = merge.title(title);
    }
    if let Some(ref msg) = commit_message {
        merge = merge.message(msg);
    }
    merge = merge.method(method);

    let result = merge
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to merge PR: {}", e)))?;

    info!(merged = result.merged, "PR merge completed");
    Ok(result.merged)
}

/// Update a pull request.
#[tauri::command]
pub async fn update_github_pr(
    _state: State<'_, AppState>,
    owner: String,
    repo: String,
    pr_number: i64,
    title: Option<String>,
    body: Option<String>,
) -> Result<GitHubPr, CommandError> {
    info!(owner = %owner, repo = %repo, pr = pr_number, "Updating PR");

    let token = get_github_token()?;

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()
        .map_err(|e| CommandError::EngineError(format!("Failed to create GitHub client: {}", e)))?;

    let pulls = octocrab.pulls(&owner, &repo);
    let mut update = pulls.update(pr_number as u64);

    if let Some(ref t) = title {
        update = update.title(t);
    }
    if let Some(ref b) = body {
        update = update.body(b);
    }

    let pr = update
        .send()
        .await
        .map_err(|e| CommandError::EngineError(format!("Failed to update PR: {}", e)))?;

    info!(number = pr.number, "PR updated");

    Ok(GitHubPr {
        number: pr.number as i64,
        title: pr.title.unwrap_or_default(),
        body: pr.body,
        state: format!(
            "{:?}",
            pr.state.unwrap_or(octocrab::models::IssueState::Open)
        )
        .to_lowercase(),
        html_url: pr.html_url.map(|u| u.to_string()).unwrap_or_default(),
        head_branch: pr.head.ref_field,
        base_branch: pr.base.ref_field,
        author: pr.user.map(|u| u.login).unwrap_or_default(),
        created_at: pr.created_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
        updated_at: pr.updated_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
        draft: pr.draft.unwrap_or(false),
        mergeable: pr.mergeable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_github_repo() {
        let repo = GitHubRepo {
            id: 123,
            name: "test-repo".to_string(),
            full_name: "user/test-repo".to_string(),
            description: Some("A test repo".to_string()),
            default_branch: "main".to_string(),
            private: false,
            html_url: "https://github.com/user/test-repo".to_string(),
        };
        let json = serde_json::to_string(&repo).unwrap();
        assert!(json.contains("test-repo"));
    }

    #[test]
    fn should_serialize_github_pr() {
        let pr = GitHubPr {
            number: 42,
            title: "Fix bug".to_string(),
            body: Some("This fixes the bug".to_string()),
            state: "open".to_string(),
            html_url: "https://github.com/user/repo/pull/42".to_string(),
            head_branch: "fix-bug".to_string(),
            base_branch: "main".to_string(),
            author: "octocat".to_string(),
            created_at: "2024-01-01T00:00:00Z".to_string(),
            updated_at: "2024-01-02T00:00:00Z".to_string(),
            draft: false,
            mergeable: Some(true),
        };
        let json = serde_json::to_string(&pr).unwrap();
        assert!(json.contains("Fix bug"));
        assert!(json.contains("42"));
    }
}
