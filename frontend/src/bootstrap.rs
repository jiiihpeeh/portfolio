use serde::{Deserialize, Serialize};

use portfolio_shared::{seed, Project, SiteContent};

use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    Home,
    Admin,
    NotFound,
}

/// Data embedded into the SSR document and reused to hydrate the page.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bootstrap {
    pub page: Page,
    pub lang: Lang,
    pub site: SiteContent,
    pub projects: Vec<Project>,
    pub admin_user: Option<String>,
}

impl Bootstrap {
    pub fn fallback() -> Self {
        Self {
            page: Page::Home,
            lang: Lang::Fi,
            site: seed::site_content(),
            projects: seed::published_projects(),
            admin_user: None,
        }
    }
}
