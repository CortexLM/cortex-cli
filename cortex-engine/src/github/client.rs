//! GitHub API client.
//!
//! Provides a client for interacting with the GitHub API.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// GitHub API client.
pub struct GitHubClient {
    client: reqwest::Client,
    token: Option<String>,
    owner: String,
    repo: String,
    base_url: String,
}

impl GitHubClient {
    /// Create a new authenticated GitHub client.
    pub fn new(token: &str, repository: &str) -> Result<Self> {
        let (owner, repo) = parse_repository(repository)?;

        let client = reqwest::Client::builder()
            .user_agent("fabric-cli")
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self {
            client,
            token: Some(token.to_string()),
            owner,
            repo,
            base_url: "https://api.github.com".to_string(),
        })
    }

    /// Create an anonymous GitHub client (limited API access).
    pub fn anonymous(repository: &str) -> Result<Self> {
        let (owner, repo) = parse_repository(repository)?;

        let client = reqwest::Client::builder()
            .user_agent("fabric-cli")
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self {
            client,
            token: None,
            owner,
            repo,
            base_url: "https://api.github.com".to_string(),
        })
    }

    /// Get pull request information.
    pub async fn get_pull_request(&self, number: u64) -> Result<PullRequestInfo> {
        let url = format!(
            "{}/repos/{}/{}/pulls/{}",
            self.base_url, self.owner, self.repo, number
        );

        let mut request = self.client.get(&url);

        if let Some(ref token) = self.token {
            request = request.bearer_auth(token);
        }

        let response = request
            .send()
            .await
            .context("Failed to fetch pull request")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("GitHub API error ({}): {}", status, body);
        }

        let pr: GitHubPullRequest = response
            .json()
            .await
            .context("Failed to parse pull request response")?;

        Ok(PullRequestInfo {
            number: pr.number,
            title: pr.title,
            author: pr.user.login,
            state: pr.state,
            body: pr.body,
            head_branch: pr.head.ref_name,
            base_branch: pr.base.ref_name,
            head_sha: pr.head.sha,
            mergeable: pr.mergeable,
            draft: pr.draft.unwrap_or(false),
            labels: pr.labels.into_iter().map(|l| l.name).collect(),
        })
    }

    /// Create a comment on an issue or pull request.
    pub async fn create_comment(&self, issue_number: u64, body: &str) -> Result<u64> {
        let token = self
            .token
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Authentication required to create comments"))?;

        let url = format!(
            "{}/repos/{}/{}/issues/{}/comments",
            self.base_url, self.owner, self.repo, issue_number
        );

        let response = self
            .client
            .post(&url)
            .bearer_auth(token)
            .json(&serde_json::json!({ "body": body }))
            .send()
            .await
            .context("Failed to create comment")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("GitHub API error ({}): {}", status, body);
        }

        let comment: GitHubComment = response
            .json()
            .await
            .context("Failed to parse comment response")?;

        Ok(comment.id)
    }

    /// Add a reaction to a comment.
    pub async fn add_reaction(&self, comment_id: u64, reaction: &str) -> Result<()> {
        let token = self
            .token
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Authentication required to add reactions"))?;

        let url = format!(
            "{}/repos/{}/{}/issues/comments/{}/reactions",
            self.base_url, self.owner, self.repo, comment_id
        );

        let response = self
            .client
            .post(&url)
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .json(&serde_json::json!({ "content": reaction }))
            .send()
            .await
            .context("Failed to add reaction")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("GitHub API error ({}): {}", status, body);
        }

        Ok(())
    }

    /// Get issue information.
    pub async fn get_issue(&self, number: u64) -> Result<IssueInfo> {
        let url = format!(
            "{}/repos/{}/{}/issues/{}",
            self.base_url, self.owner, self.repo, number
        );

        let mut request = self.client.get(&url);

        if let Some(ref token) = self.token {
            request = request.bearer_auth(token);
        }

        let response = request.send().await.context("Failed to fetch issue")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("GitHub API error ({}): {}", status, body);
        }

        let issue: GitHubIssue = response
            .json()
            .await
            .context("Failed to parse issue response")?;

        Ok(IssueInfo {
            number: issue.number,
            title: issue.title,
            author: issue.user.login,
            state: issue.state,
            body: issue.body,
            labels: issue.labels.into_iter().map(|l| l.name).collect(),
            is_pull_request: issue.pull_request.is_some(),
        })
    }

    /// List files changed in a pull request.
    pub async fn list_pull_request_files(&self, number: u64) -> Result<Vec<PullRequestFile>> {
        let token = self
            .token
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Authentication required to list PR files"))?;

        let url = format!(
            "{}/repos/{}/{}/pulls/{}/files",
            self.base_url, self.owner, self.repo, number
        );

        let response = self
            .client
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .context("Failed to list PR files")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("GitHub API error ({}): {}", status, body);
        }

        let files: Vec<GitHubPullRequestFile> = response
            .json()
            .await
            .context("Failed to parse PR files response")?;

        Ok(files
            .into_iter()
            .map(|f| PullRequestFile {
                filename: f.filename,
                status: f.status,
                additions: f.additions,
                deletions: f.deletions,
                changes: f.changes,
                patch: f.patch,
            })
            .collect())
    }

    /// Create a review comment on a pull request.
    pub async fn create_review_comment(
        &self,
        pr_number: u64,
        body: &str,
        commit_sha: &str,
        path: &str,
        line: u32,
    ) -> Result<u64> {
        let token = self
            .token
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Authentication required to create review comments"))?;

        let url = format!(
            "{}/repos/{}/{}/pulls/{}/comments",
            self.base_url, self.owner, self.repo, pr_number
        );

        let response = self
            .client
            .post(&url)
            .bearer_auth(token)
            .json(&serde_json::json!({
                "body": body,
                "commit_id": commit_sha,
                "path": path,
                "line": line,
                "side": "RIGHT"
            }))
            .send()
            .await
            .context("Failed to create review comment")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("GitHub API error ({}): {}", status, body);
        }

        let comment: GitHubComment = response
            .json()
            .await
            .context("Failed to parse comment response")?;

        Ok(comment.id)
    }

    /// Submit a pull request review.
    pub async fn submit_review(
        &self,
        pr_number: u64,
        body: &str,
        event: ReviewEvent,
    ) -> Result<u64> {
        let token = self
            .token
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Authentication required to submit reviews"))?;

        let url = format!(
            "{}/repos/{}/{}/pulls/{}/reviews",
            self.base_url, self.owner, self.repo, pr_number
        );

        let event_str = match event {
            ReviewEvent::Approve => "APPROVE",
            ReviewEvent::RequestChanges => "REQUEST_CHANGES",
            ReviewEvent::Comment => "COMMENT",
        };

        let response = self
            .client
            .post(&url)
            .bearer_auth(token)
            .json(&serde_json::json!({
                "body": body,
                "event": event_str
            }))
            .send()
            .await
            .context("Failed to submit review")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("GitHub API error ({}): {}", status, body);
        }

        let review: GitHubReview = response
            .json()
            .await
            .context("Failed to parse review response")?;

        Ok(review.id)
    }
}

/// Parse repository string (owner/repo) into components.
fn parse_repository(repository: &str) -> Result<(String, String)> {
    let parts: Vec<&str> = repository.split('/').collect();
    if parts.len() != 2 {
        bail!(
            "Invalid repository format. Expected 'owner/repo', got '{}'",
            repository
        );
    }
    Ok((parts[0].to_string(), parts[1].to_string()))
}

/// Pull request information.
#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// Issue information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueInfo {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub state: String,
    pub body: Option<String>,
    pub labels: Vec<String>,
    pub is_pull_request: bool,
}

/// File changed in a pull request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullRequestFile {
    pub filename: String,
    pub status: String,
    pub additions: u32,
    pub deletions: u32,
    pub changes: u32,
    pub patch: Option<String>,
}

/// Review event type.
#[derive(Debug, Clone, Copy)]
pub enum ReviewEvent {
    Approve,
    RequestChanges,
    Comment,
}

// GitHub API response types

#[derive(Debug, Deserialize)]
struct GitHubPullRequest {
    number: u64,
    title: String,
    state: String,
    body: Option<String>,
    user: GitHubUser,
    head: GitHubRef,
    base: GitHubRef,
    mergeable: Option<bool>,
    draft: Option<bool>,
    labels: Vec<GitHubLabel>,
}

#[derive(Debug, Deserialize)]
struct GitHubIssue {
    number: u64,
    title: String,
    state: String,
    body: Option<String>,
    user: GitHubUser,
    labels: Vec<GitHubLabel>,
    pull_request: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct GitHubUser {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRef {
    #[serde(rename = "ref")]
    ref_name: String,
    sha: String,
}

#[derive(Debug, Deserialize)]
struct GitHubLabel {
    name: String,
}

#[derive(Debug, Deserialize)]
struct GitHubComment {
    id: u64,
}

#[derive(Debug, Deserialize)]
struct GitHubReview {
    id: u64,
}

#[derive(Debug, Deserialize)]
struct GitHubPullRequestFile {
    filename: String,
    status: String,
    additions: u32,
    deletions: u32,
    changes: u32,
    patch: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_repository() {
        let (owner, repo) = parse_repository("fabric-ai/fabric").unwrap();
        assert_eq!(owner, "fabric-ai");
        assert_eq!(repo, "Cortex");
    }

    #[test]
    fn test_parse_repository_invalid() {
        assert!(parse_repository("invalid").is_err());
        assert!(parse_repository("too/many/parts").is_err());
    }
}
