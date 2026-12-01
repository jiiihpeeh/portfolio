use crate::models::{ProjectInput, SiteContent};

/// Turn a project name into a stable, URL-safe id.
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut dash = false;

    for ch in input.to_lowercase().chars() {
        let mapped = match ch {
            'ä' | 'å' | 'á' | 'à' | 'â' => Some('a'),
            'ö' | 'ø' | 'ó' | 'ò' | 'ô' => Some('o'),
            'é' | 'è' | 'ê' => Some('e'),
            'í' | 'ì' | 'î' => Some('i'),
            'ú' | 'ù' | 'û' => Some('u'),
            'ü' => Some('u'),
            'ñ' => Some('n'),
            'ß' => Some('s'),
            c if c.is_ascii_alphanumeric() => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        };

        match mapped {
            Some(c) if c.is_alphanumeric() => {
                out.push(c);
                dash = false;
            }
            _ if !out.is_empty() && !dash => {
                out.push('-');
                dash = true;
            }
            _ => {}
        }
    }

    while out.ends_with('-') {
        out.pop();
    }

    if out.is_empty() {
        "project".to_string()
    } else {
        out.chars()
            .take(64)
            .collect::<String>()
            .trim_end_matches('-')
            .to_string()
    }
}

fn is_http_url(value: &str) -> bool {
    let value = value.trim();
    (value.starts_with("https://") || value.starts_with("http://")) && value.len() > 8
}

pub fn validate_project(input: &ProjectInput) -> Result<(), String> {
    if input.name.trim().is_empty() {
        return Err("Project name is required.".into());
    }
    if input.name.chars().count() > 120 {
        return Err("Project name is too long (max 120).".into());
    }
    if !(1990..=2100).contains(&input.year) {
        return Err("Year must be between 1990 and 2100.".into());
    }
    if input.language.trim().is_empty() || input.language.chars().count() > 40 {
        return Err("Language is required (max 40 characters).".into());
    }
    if input.summary.en.chars().count() > 800 || input.summary.fi.chars().count() > 800 {
        return Err("Summary is too long (max 800 characters per language).".into());
    }
    if input.published && (input.summary.en.trim().is_empty() || input.summary.fi.trim().is_empty())
    {
        return Err("Published projects need a summary in both languages.".into());
    }
    if input.topics.len() > 12 {
        return Err("Use at most 12 topics.".into());
    }
    if input
        .topics
        .iter()
        .any(|t| t.trim().is_empty() || t.chars().count() > 40)
    {
        return Err("Topics must be non-empty and at most 40 characters.".into());
    }
    if !is_http_url(&input.url) {
        return Err("Repository URL must start with http:// or https://.".into());
    }
    if let Some(homepage) = input.homepage.as_deref() {
        let homepage = homepage.trim();
        if !homepage.is_empty() && !is_http_url(homepage) {
            return Err("Homepage must be a valid http(s) URL or empty.".into());
        }
    }
    if input.stars > 1_000_000 {
        return Err("Star count is unreasonably large.".into());
    }
    Ok(())
}

pub fn validate_site(site: &SiteContent) -> Result<(), String> {
    if site.display_name.trim().is_empty() || site.display_name.chars().count() > 80 {
        return Err("Display name is required (max 80 characters).".into());
    }
    if site.handle.trim().is_empty() || site.handle.chars().count() > 80 {
        return Err("Handle is required (max 80 characters).".into());
    }
    if !is_http_url(&site.github_url) {
        return Err("GitHub URL must start with http:// or https://.".into());
    }
    if !site.gitlab_url.trim().is_empty() && !is_http_url(&site.gitlab_url) {
        return Err("GitLab URL must be empty or a valid http(s) URL.".into());
    }
    if site.public_repos > 100_000 {
        return Err("Repository count is unreasonably large.".into());
    }
    if !(1990..=2100).contains(&site.since_year) {
        return Err("Start year must be between 1990 and 2100.".into());
    }

    let required = [
        ("Role", &site.role),
        ("Headline", &site.headline),
        ("Intro", &site.intro),
        ("About", &site.about),
        ("Availability", &site.availability),
        ("Now", &site.now),
        ("Contact", &site.contact),
        ("Meta title", &site.meta_title),
        ("Meta description", &site.meta_description),
    ];
    for (label, value) in required {
        if value.en.trim().is_empty() || value.fi.trim().is_empty() {
            return Err(format!("{label} must be filled in both languages."));
        }
    }

    if site.about.en.chars().count() > 8_000 || site.about.fi.chars().count() > 8_000 {
        return Err("About is too long (max 8000 characters per language).".into());
    }
    if site.intro.en.chars().count() > 1_200 || site.intro.fi.chars().count() > 1_200 {
        return Err("Intro is too long (max 1200 characters per language).".into());
    }
    if site.meta_title.en.chars().count() > 120 || site.meta_title.fi.chars().count() > 120 {
        return Err("Meta title is too long (max 120 characters).".into());
    }
    if site.meta_description.en.chars().count() > 320
        || site.meta_description.fi.chars().count() > 320
    {
        return Err("Meta description is too long (max 320 characters).".into());
    }
    if site.contact.en.chars().count() > 400 || site.contact.fi.chars().count() > 400 {
        return Err("Contact copy is too long (max 400 characters).".into());
    }

    Ok(())
}
