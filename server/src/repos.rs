use std::collections::HashMap;
use std::time::Duration;

use anyhow::Context;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use portfolio_shared::{ProjectKind, ProjectSource, RepoPreview};
use reqwest::{Client, StatusCode};
use serde::Deserialize;

use crate::error::AppError;

const GITHUB_API: &str = "https://api.github.com";
const GITLAB_API: &str = "https://gitlab.com/api/v4";

#[derive(Clone)]
pub struct RepoClient {
    client: Client,
    github_token: Option<String>,
    gitlab_token: Option<String>,
}

impl RepoClient {
    pub fn new(github_token: Option<String>, gitlab_token: Option<String>) -> anyhow::Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("jiiihpeeh-portfolio-cms/1.0")
            .build()
            .context("building repo HTTP client")?;

        Ok(Self {
            client,
            github_token,
            gitlab_token,
        })
    }

    pub async fn preview(
        &self,
        source: ProjectSource,
        repo: &str,
    ) -> Result<RepoPreview, AppError> {
        let repo = normalize_repo(source, repo).map_err(AppError::BadRequest)?;

        match source {
            ProjectSource::GitHub => self.github(&repo).await,
            ProjectSource::GitLab => self.gitlab(&repo).await,
        }
    }

    async fn github(&self, repo: &str) -> Result<RepoPreview, AppError> {
        let url = format!("{GITHUB_API}/repos/{repo}");
        let mut request = self
            .client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");

        if let Some(token) = &self.github_token {
            request = request.bearer_auth(token);
        }

        let response = request.send().await.map_err(|error| {
            tracing::warn!(provider = "GitHub", %error, "repo fetch request failed");
            AppError::BadRequest("Could not reach GitHub. Try again.".into())
        })?;
        let status = response.status();

        if !status.is_success() {
            return Err(upstream_error("GitHub", status));
        }

        let repository: GitHubRepo = response.json().await.map_err(|error| {
            tracing::warn!(provider = "GitHub", %error, "repo fetch decode failed");
            AppError::BadRequest("GitHub returned an unexpected response.".into())
        })?;

        let topics = sanitize_topics(repository.topics);
        let description = truncate_chars(repository.description.unwrap_or_default(), 800);
        let language = sanitize_language(repository.language);
        let homepage = sanitize_homepage(repository.homepage);

        Ok(RepoPreview {
            source: ProjectSource::GitHub,
            repo: repository.full_name.unwrap_or_else(|| repo.to_string()),
            name: truncate_chars(repository.name, 120),
            description,
            language,
            stars: repository.stargazers_count.min(1_000_000),
            topics,
            homepage,
            url: format!("https://github.com/{repo}"),
            year: year_from_date(&repository.created_at),
            kind: if repository.fork {
                ProjectKind::Fork
            } else {
                ProjectKind::Original
            },
            archived: repository.archived,
            default_branch: repository.default_branch,
        })
    }

    async fn gitlab(&self, repo: &str) -> Result<RepoPreview, AppError> {
        let encoded = utf8_percent_encode(repo, NON_ALPHANUMERIC).to_string();
        let url = format!("{GITLAB_API}/projects/{encoded}");
        let mut request = self.client.get(&url).header("Accept", "application/json");

        if let Some(token) = &self.gitlab_token {
            request = request.header("PRIVATE-TOKEN", token);
        }

        let response = request.send().await.map_err(|error| {
            tracing::warn!(provider = "GitLab", %error, "repo fetch request failed");
            AppError::BadRequest("Could not reach GitLab. Try again.".into())
        })?;
        let status = response.status();

        if !status.is_success() {
            return Err(upstream_error("GitLab", status));
        }

        let repository: GitLabRepo = response.json().await.map_err(|error| {
            tracing::warn!(provider = "GitLab", %error, "repo fetch decode failed");
            AppError::BadRequest("GitLab returned an unexpected response.".into())
        })?;

        let language = self
            .gitlab_language(&encoded)
            .await
            .unwrap_or_else(|| "Other".to_string());

        Ok(RepoPreview {
            source: ProjectSource::GitLab,
            repo: repository
                .path_with_namespace
                .unwrap_or_else(|| repo.to_string()),
            name: truncate_chars(repository.name, 120),
            description: truncate_chars(repository.description.unwrap_or_default(), 800),
            language,
            stars: repository.star_count.min(1_000_000),
            topics: sanitize_topics(repository.topics.unwrap_or_default()),
            homepage: None,
            url: format!("https://gitlab.com/{repo}"),
            year: year_from_date(&repository.created_at),
            kind: if repository.forked_from_project.is_some() {
                ProjectKind::Fork
            } else {
                ProjectKind::Original
            },
            archived: repository.archived.unwrap_or(false),
            default_branch: repository.default_branch,
        })
    }

    async fn gitlab_language(&self, encoded: &str) -> Option<String> {
        let url = format!("{GITLAB_API}/projects/{encoded}/languages");
        let mut request = self.client.get(&url).header("Accept", "application/json");

        if let Some(token) = &self.gitlab_token {
            request = request.header("PRIVATE-TOKEN", token);
        }

        let response = request.send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }

        let languages: HashMap<String, f64> = response.json().await.ok()?;
        languages
            .into_iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(language, _)| sanitize_language(Some(language)))
    }
}

fn upstream_error(provider: &str, status: StatusCode) -> AppError {
    let message = match status {
        StatusCode::NOT_FOUND => format!("{provider} repository not found or private."),
        StatusCode::UNAUTHORIZED => format!("{provider} token is invalid."),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => format!(
            "{provider} rate limit or access denied. Configure a {provider} token for more headroom."
        ),
        _ => format!("{provider} returned HTTP {status}."),
    };
    AppError::BadRequest(message)
}

fn sanitize_topics(topics: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for topic in topics {
        let topic = truncate_chars(topic.trim().trim_start_matches('#').to_string(), 40);
        if !topic.is_empty() && !out.contains(&topic) {
            out.push(topic);
        }
        if out.len() == 12 {
            break;
        }
    }
    out
}

fn sanitize_language(language: Option<String>) -> String {
    language
        .map(|language| truncate_chars(language.trim().to_string(), 40))
        .filter(|language| !language.is_empty())
        .unwrap_or_else(|| "Other".to_string())
}

fn sanitize_homepage(homepage: Option<String>) -> Option<String> {
    homepage
        .map(|homepage| homepage.trim().to_string())
        .filter(|homepage| {
            (homepage.starts_with("https://") || homepage.starts_with("http://"))
                && homepage.len() > 8
        })
}

fn truncate_chars(mut value: String, max: usize) -> String {
    if value.chars().count() > max {
        value = value.chars().take(max).collect();
    }
    value.trim().to_string()
}

fn year_from_date(date: &str) -> u16 {
    date.get(0..4)
        .and_then(|year| year.parse().ok())
        .filter(|year| (1990..=2100).contains(year))
        .unwrap_or(2020)
}

/// Only allow repository paths on the two fixed hosts. This is deliberately
/// strict so the importer cannot be used as an SSRF primitive.
pub fn normalize_repo(source: ProjectSource, input: &str) -> Result<String, String> {
    let input = input.trim().trim_end_matches('/');
    if input.is_empty() {
        return Err("Repository path is required.".into());
    }

    let (input, expected_source) = if let Some(rest) = input.strip_prefix("https://github.com/") {
        (rest, ProjectSource::GitHub)
    } else if let Some(rest) = input.strip_prefix("http://github.com/") {
        (rest, ProjectSource::GitHub)
    } else if let Some(rest) = input.strip_prefix("https://gitlab.com/") {
        (rest, ProjectSource::GitLab)
    } else if let Some(rest) = input.strip_prefix("http://gitlab.com/") {
        (rest, ProjectSource::GitLab)
    } else {
        (input, source)
    };

    if input.contains("://") {
        return Err("Paste a repository path or a GitHub/GitLab URL.".into());
    }

    if source != expected_source {
        return Err("The URL host does not match the selected source.".into());
    }

    let input = input.trim_end_matches(".git");
    let parts: Vec<&str> = input.split('/').collect();

    if parts.is_empty() || parts.len() > 10 {
        return Err("Invalid repository path.".into());
    }
    if source == ProjectSource::GitHub && parts.len() != 2 {
        return Err("GitHub repositories must be entered as owner/repo.".into());
    }

    for part in &parts {
        if part.is_empty()
            || part == &"."
            || part == &".."
            || part.starts_with('.')
            || part.len() > 100
            || !part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        {
            return Err("Repository paths may only contain letters, numbers, ., _ and -.".into());
        }
    }

    Ok(parts.join("/"))
}

#[derive(Debug, Deserialize)]
struct GitHubRepo {
    name: String,
    description: Option<String>,
    language: Option<String>,
    stargazers_count: u32,
    #[serde(default)]
    topics: Vec<String>,
    homepage: Option<String>,
    full_name: Option<String>,
    created_at: String,
    archived: bool,
    fork: bool,
    default_branch: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitLabRepo {
    name: String,
    description: Option<String>,
    star_count: u32,
    topics: Option<Vec<String>>,
    created_at: String,
    archived: Option<bool>,
    forked_from_project: Option<serde_json::Value>,
    path_with_namespace: Option<String>,
    default_branch: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_github_paths_and_urls() {
        assert_eq!(
            normalize_repo(ProjectSource::GitHub, "owner/repo").unwrap(),
            "owner/repo"
        );
        assert_eq!(
            normalize_repo(ProjectSource::GitHub, "https://github.com/owner/repo.git/").unwrap(),
            "owner/repo"
        );
    }

    #[test]
    fn rejects_unknown_hosts_and_unsafe_paths() {
        for value in [
            "https://evil.example/owner/repo",
            "../owner/repo",
            "owner/repo/extra",
            "owner//repo",
            "owner/repo?x=1",
            "owner/repo#readme",
            "/owner/repo",
        ] {
            assert!(
                normalize_repo(ProjectSource::GitHub, value).is_err(),
                "accepted {value}"
            );
        }
    }

    #[test]
    fn accepts_nested_gitlab_groups() {
        assert_eq!(
            normalize_repo(ProjectSource::GitLab, "group/subgroup/repo").unwrap(),
            "group/subgroup/repo"
        );
        assert!(normalize_repo(ProjectSource::GitLab, "group/repo/../../etc").is_err());
    }

    #[test]
    fn sanitizes_topics_and_dates() {
        assert_eq!(year_from_date("2026-11-03T17:29:45.801Z"), 2026);
        assert_eq!(year_from_date("bad"), 2020);
        assert_eq!(
            sanitize_topics(vec!["#Rust".into(), "rust".into(), "a".repeat(60)]),
            vec!["Rust".to_string(), "rust".to_string(), "a".repeat(40)]
        );
    }
}
