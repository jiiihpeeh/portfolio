use serde::{Deserialize, Serialize};

/// A string that exists in both site languages.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Localized {
    pub en: String,
    pub fi: String,
}

impl Localized {
    pub fn new(en: impl Into<String>, fi: impl Into<String>) -> Self {
        Self {
            en: en.into(),
            fi: fi.into(),
        }
    }

    /// Pick the string for a language code (`"fi"` or `"en"`).
    pub fn get(&self, lang: &str) -> &str {
        if lang == "fi" {
            &self.fi
        } else {
            &self.en
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectKind {
    #[default]
    Original,
    Fork,
}

impl ProjectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Fork => "fork",
        }
    }

    pub fn from_db(value: &str) -> Self {
        if value.eq_ignore_ascii_case("fork") {
            Self::Fork
        } else {
            Self::Original
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectSource {
    #[default]
    GitHub,
    GitLab,
}

impl ProjectSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::GitLab => "gitlab",
        }
    }

    pub fn from_db(value: &str) -> Self {
        if value.eq_ignore_ascii_case("gitlab") {
            Self::GitLab
        } else {
            Self::GitHub
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
        }
    }
}

/// A portfolio item, as stored and returned by the API.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub year: u16,
    pub language: String,
    pub summary: Localized,
    pub topics: Vec<String>,
    pub url: String,
    pub homepage: Option<String>,
    pub stars: u32,
    pub featured: bool,
    pub published: bool,
    pub kind: ProjectKind,
    pub source: ProjectSource,
    pub sort: i32,
}

/// Fields an editor can change. `None` for `homepage` means no external site.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectInput {
    pub name: String,
    pub year: u16,
    pub language: String,
    pub summary: Localized,
    pub topics: Vec<String>,
    pub url: String,
    pub homepage: Option<String>,
    pub stars: u32,
    pub featured: bool,
    pub published: bool,
    pub kind: ProjectKind,
    pub source: ProjectSource,
}

impl ProjectInput {
    pub fn into_project(self, id: impl Into<String>, sort: i32) -> Project {
        Project {
            id: id.into(),
            name: self.name,
            year: self.year,
            language: self.language,
            summary: self.summary,
            topics: self.topics,
            url: self.url,
            homepage: self.homepage,
            stars: self.stars,
            featured: self.featured,
            published: self.published,
            kind: self.kind,
            source: self.source,
            sort,
        }
    }
}

impl From<&Project> for ProjectInput {
    fn from(project: &Project) -> Self {
        Self {
            name: project.name.clone(),
            year: project.year,
            language: project.language.clone(),
            summary: project.summary.clone(),
            topics: project.topics.clone(),
            url: project.url.clone(),
            homepage: project.homepage.clone(),
            stars: project.stars,
            featured: project.featured,
            published: project.published,
            kind: project.kind,
            source: project.source,
        }
    }
}

/// Editorial copy for the public site. Every visitor-facing paragraph lives here.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SiteContent {
    pub display_name: String,
    pub handle: String,
    pub github_url: String,
    #[serde(default = "default_gitlab_url")]
    pub gitlab_url: String,
    pub public_repos: u32,
    pub since_year: u16,

    pub role: Localized,
    pub headline: Localized,
    pub intro: Localized,
    pub about: Localized,

    pub availability: Localized,
    pub now: Localized,
    pub contact: Localized,

    pub meta_title: Localized,
    pub meta_description: Localized,
}

/// Fallback for databases created before GitLab support was added.
fn default_gitlab_url() -> String {
    "https://gitlab.com/jiiihpeeh".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionInfo {
    pub username: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderRequest {
    pub ids: Vec<String>,
}

/// A repository lookup entered in the CMS. `repo` is `owner/name` for GitHub
/// or a possibly nested `group/subgroup/name` path for GitLab.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RepoPreviewRequest {
    pub source: ProjectSource,
    pub repo: String,
}

/// Normalized repository metadata returned to the CMS importer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoPreview {
    pub source: ProjectSource,
    pub repo: String,
    pub name: String,
    pub description: String,
    pub language: String,
    pub stars: u32,
    pub topics: Vec<String>,
    pub homepage: Option<String>,
    pub url: String,
    pub year: u16,
    pub kind: ProjectKind,
    pub archived: bool,
    pub default_branch: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_site_content_defaults_gitlab_url() {
        let mut value = serde_json::to_value(crate::seed::site_content()).expect("serialize");
        value.as_object_mut().expect("object").remove("gitlab_url");

        let parsed: SiteContent = serde_json::from_value(value).expect("deserialize");
        assert_eq!(parsed.gitlab_url, "https://gitlab.com/jiiihpeeh");
    }

    #[test]
    fn source_round_trips_from_db() {
        assert_eq!(ProjectSource::from_db("gitlab"), ProjectSource::GitLab);
        assert_eq!(ProjectSource::from_db("GitHub"), ProjectSource::GitHub);
        assert_eq!(ProjectSource::from_db("anything"), ProjectSource::GitHub);
    }
}
