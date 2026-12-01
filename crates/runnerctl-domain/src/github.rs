//! Minimal async client for the GitHub REST API.

use reqwest::{Client, StatusCode};
use runnerctl_error::{Context, Error, Result};
use serde::Deserialize;

use crate::domain::RepositoryListItem;

/// Base URL of the GitHub REST API. GitHub Enterprise is out of scope.
const GITHUB_API_BASE: &str = "https://api.github.com";

/// The authenticated GitHub user, from `GET /user`. Only the fields needed
/// for token validation are kept.
#[derive(Debug, Clone, Deserialize)]
pub struct UserResponse {
    pub login: String,
}

/// HTTP client for the GitHub REST API.
pub struct GitHubClient {
    client: Client,
    base_url: String,
}

impl GitHubClient {
    /// Creates a client talking to `https://api.github.com`.
    pub fn new() -> Self {
        Self {
            client: Client::new(),
            base_url: GITHUB_API_BASE.to_string(),
        }
    }

    /// Validates a token and returns the authenticated user (`GET /user`).
    ///
    /// A 401 maps to [`Error::Cli`] with "invalid GitHub token" so the CLI
    /// can print a clean message; other failures carry context.
    pub async fn get_user(&self, token: &str) -> Result<UserResponse> {
        let base = &self.base_url;
        let response = self
            .client
            .get(format!("{base}/user"))
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "runnerctl")
            .send()
            .await
            .context("failed to send GET /user")?;
        if response.status() == StatusCode::UNAUTHORIZED {
            return Err(Error::Cli("invalid GitHub token".to_string()));
        }
        let response = response
            .error_for_status()
            .context("GET /user returned an HTTP error")?;
        response
            .json::<UserResponse>()
            .await
            .context("failed to parse GET /user response")
    }

    /// Lists the repositories visible to the token
    /// (`GET /user/repos?per_page=100&affiliation=owner,collaborator,organization_member`).
    pub async fn list_repos(&self, token: &str) -> Result<Vec<RepositoryListItem>> {
        let base = &self.base_url;
        let response = self
            .client
            .get(format!("{base}/user/repos"))
            .query(&[
                ("per_page", "100"),
                ("affiliation", "owner,collaborator,organization_member"),
            ])
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "runnerctl")
            .send()
            .await
            .context("failed to send GET /user/repos")?;
        if response.status() == StatusCode::UNAUTHORIZED {
            return Err(Error::Cli("invalid GitHub token".to_string()));
        }
        let response = response
            .error_for_status()
            .context("GET /user/repos returned an HTTP error")?;
        response
            .json::<Vec<RepositoryListItem>>()
            .await
            .context("failed to parse GET /user/repos response")
    }
}

impl Default for GitHubClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_constructs_with_github_base_url() {
        let client = GitHubClient::new();
        assert_eq!(client.base_url, GITHUB_API_BASE);
        let default = GitHubClient::default();
        assert_eq!(default.base_url, GITHUB_API_BASE);
    }

    #[test]
    fn user_response_deserializes_login() {
        let user: UserResponse = serde_json::from_str(r#"{"login": "octocat", "id": 1}"#).unwrap();
        assert_eq!(user.login, "octocat");
    }
}
