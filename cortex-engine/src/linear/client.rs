//! Linear API client.
//!
//! Provides a GraphQL client for interacting with the Linear API.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

use crate::api_client::create_default_client;

/// Linear GraphQL endpoint.
const LINEAR_GRAPHQL_ENDPOINT: &str = "https://api.linear.app/graphql";

/// Linear OAuth authorization endpoint.
pub const LINEAR_OAUTH_AUTHORIZE: &str = "https://linear.app/oauth/authorize";

/// Linear OAuth token endpoint.
pub const LINEAR_OAUTH_TOKEN: &str = "https://api.linear.app/oauth/token";

/// Rate limit: 2000 requests per hour (Linear's limit).
const RATE_LIMIT_REQUESTS: u32 = 2000;
const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(3600);

/// Linear API client.
pub struct LinearClient {
    client: reqwest::Client,
    token: String,
    rate_limiter: Mutex<RateLimiter>,
}

impl LinearClient {
    /// Create a new authenticated Linear client.
    pub fn new(token: &str) -> Result<Self> {
        let client = create_default_client().context("Failed to create HTTP client")?;

        Ok(Self {
            client,
            token: token.to_string(),
            rate_limiter: Mutex::new(RateLimiter::new(RATE_LIMIT_REQUESTS, RATE_LIMIT_WINDOW)),
        })
    }

    /// Execute a GraphQL query.
    async fn execute_query<T: for<'de> Deserialize<'de>>(
        &self,
        query: &str,
        variables: Option<serde_json::Value>,
    ) -> Result<T> {
        // Check rate limit
        self.rate_limiter.lock().await.check_rate_limit().await?;

        let mut body = serde_json::json!({
            "query": query,
        });

        if let Some(vars) = variables {
            body["variables"] = vars;
        }

        let response = self
            .client
            .post(LINEAR_GRAPHQL_ENDPOINT)
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
            .context("Failed to send GraphQL request")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            bail!("Linear API error ({}): {}", status, body);
        }

        let graphql_response: GraphQLResponse<T> = response
            .json()
            .await
            .context("Failed to parse GraphQL response")?;

        if let Some(errors) = graphql_response.errors {
            let error_messages: Vec<String> = errors.iter().map(|e| e.message.clone()).collect();
            bail!("GraphQL errors: {}", error_messages.join(", "));
        }

        graphql_response
            .data
            .ok_or_else(|| anyhow::anyhow!("No data in GraphQL response"))
    }

    /// Get all teams.
    pub async fn get_teams(&self) -> Result<Vec<Team>> {
        let query = r#"
            query {
                teams {
                    nodes {
                        id
                        name
                        key
                        description
                    }
                }
            }
        "#;

        let response: TeamsResponse = self.execute_query(query, None).await?;
        Ok(response.teams.nodes)
    }

    /// Get issues for a team.
    pub async fn get_issues(&self, team_id: &str) -> Result<Vec<Issue>> {
        let query = r#"
            query($teamId: String!) {
                team(id: $teamId) {
                    issues {
                        nodes {
                            id
                            identifier
                            title
                            description
                            priority
                            state {
                                id
                                name
                                type
                            }
                            assignee {
                                id
                                name
                                email
                            }
                            createdAt
                            updatedAt
                            url
                        }
                    }
                }
            }
        "#;

        let variables = serde_json::json!({
            "teamId": team_id,
        });

        let response: TeamIssuesResponse = self.execute_query(query, Some(variables)).await?;
        Ok(response.team.issues.nodes)
    }

    /// Get issue details by ID.
    pub async fn get_issue_details(&self, issue_id: &str) -> Result<IssueDetails> {
        let query = r#"
            query($issueId: String!) {
                issue(id: $issueId) {
                    id
                    identifier
                    title
                    description
                    priority
                    state {
                        id
                        name
                        type
                    }
                    assignee {
                        id
                        name
                        email
                    }
                    creator {
                        id
                        name
                        email
                    }
                    team {
                        id
                        name
                        key
                    }
                    labels {
                        nodes {
                            id
                            name
                            color
                        }
                    }
                    comments {
                        nodes {
                            id
                            body
                            createdAt
                            user {
                                id
                                name
                            }
                        }
                    }
                    createdAt
                    updatedAt
                    url
                }
            }
        "#;

        let variables = serde_json::json!({
            "issueId": issue_id,
        });

        let response: IssueDetailsResponse = self.execute_query(query, Some(variables)).await?;
        Ok(response.issue)
    }
}

/// Rate limiter for API requests.
struct RateLimiter {
    max_requests: u32,
    window: Duration,
    requests: Vec<Instant>,
}

impl RateLimiter {
    fn new(max_requests: u32, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            requests: Vec::new(),
        }
    }

    async fn check_rate_limit(&mut self) -> Result<()> {
        let now = Instant::now();

        // Remove requests outside the window
        self.requests
            .retain(|&time| now.duration_since(time) < self.window);

        // Check if we've hit the limit
        if self.requests.len() >= self.max_requests as usize {
            let oldest = self.requests[0];
            let wait_time = self.window.saturating_sub(now.duration_since(oldest));

            if !wait_time.is_zero() {
                tokio::time::sleep(wait_time).await;
                // Clear old requests after waiting
                self.requests.clear();
            }
        }

        // Record this request
        self.requests.push(now);
        Ok(())
    }
}

// GraphQL response types

#[derive(Debug, Deserialize)]
struct GraphQLResponse<T> {
    data: Option<T>,
    errors: Option<Vec<GraphQLError>>,
}

#[derive(Debug, Deserialize)]
struct GraphQLError {
    message: String,
}

#[derive(Debug, Deserialize)]
struct TeamsResponse {
    teams: TeamsConnection,
}

#[derive(Debug, Deserialize)]
struct TeamsConnection {
    nodes: Vec<Team>,
}

#[derive(Debug, Deserialize)]
struct TeamIssuesResponse {
    team: TeamWithIssues,
}

#[derive(Debug, Deserialize)]
struct TeamWithIssues {
    issues: IssuesConnection,
}

#[derive(Debug, Deserialize)]
struct IssuesConnection {
    nodes: Vec<Issue>,
}

#[derive(Debug, Deserialize)]
struct IssueDetailsResponse {
    issue: IssueDetails,
}

// Public API types

/// Linear team information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub key: String,
    pub description: Option<String>,
}

/// Linear issue information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: u32,
    pub state: IssueState,
    pub assignee: Option<User>,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
    pub url: String,
}

/// Detailed issue information with comments and labels.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueDetails {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: u32,
    pub state: IssueState,
    pub assignee: Option<User>,
    pub creator: User,
    pub team: TeamInfo,
    pub labels: LabelsConnection,
    pub comments: CommentsConnection,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
    pub url: String,
}

/// Issue state information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueState {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub state_type: String,
}

/// User information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
}

/// Team information (minimal).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamInfo {
    pub id: String,
    pub name: String,
    pub key: String,
}

/// Label information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
    pub color: String,
}

/// Labels connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelsConnection {
    pub nodes: Vec<Label>,
}

/// Comment information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub body: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    pub user: User,
}

/// Comments connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentsConnection {
    pub nodes: Vec<Comment>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_creation() {
        let limiter = RateLimiter::new(100, Duration::from_secs(60));
        assert_eq!(limiter.max_requests, 100);
        assert_eq!(limiter.window, Duration::from_secs(60));
        assert!(limiter.requests.is_empty());
    }

    #[test]
    fn test_linear_endpoints() {
        assert_eq!(LINEAR_GRAPHQL_ENDPOINT, "https://api.linear.app/graphql");
        assert_eq!(LINEAR_OAUTH_AUTHORIZE, "https://linear.app/oauth/authorize");
        assert_eq!(LINEAR_OAUTH_TOKEN, "https://api.linear.app/oauth/token");
    }
}
