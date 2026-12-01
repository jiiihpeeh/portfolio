use leptos::prelude::*;
use portfolio_shared::SiteContent;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Fi,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Self::Fi => "fi",
            Self::En => "en",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fi => "FI",
            Self::En => "EN",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Fi => Self::En,
            Self::En => Self::Fi,
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "fi" => Some(Self::Fi),
            "en" => Some(Self::En),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct LangCtx(pub RwSignal<Lang>);

pub fn use_lang() -> LangCtx {
    expect_context::<LangCtx>()
}

pub struct Ui {
    pub nav_work: &'static str,
    pub nav_about: &'static str,
    pub nav_stack: &'static str,
    pub nav_contact: &'static str,
    pub nav_primary: &'static str,
    pub nav_footer: &'static str,
    pub skip_to_content: &'static str,
    pub menu_open: &'static str,
    pub menu_close: &'static str,
    pub lang_switch: &'static str,

    pub hero_cta_work: &'static str,
    pub hero_cta_github: &'static str,
    pub hero_scroll: &'static str,

    pub stats_repos: &'static str,
    pub stats_languages: &'static str,
    pub stats_projects: &'static str,
    pub stats_since: &'static str,

    pub terminal_title: &'static str,
    pub terminal_whoami: &'static str,
    pub terminal_stack: &'static str,
    pub terminal_now: &'static str,
    pub terminal_status: &'static str,
    pub terminal_online: &'static str,

    pub marquee_label: &'static str,

    pub selected_eyebrow: &'static str,
    pub selected_title: &'static str,
    pub selected_desc: &'static str,
    pub selected_all: &'static str,

    pub archive_eyebrow: &'static str,
    pub archive_title: &'static str,
    pub archive_desc: &'static str,
    pub archive_filter_label: &'static str,
    pub archive_source_label: &'static str,
    pub archive_all: &'static str,
    pub archive_empty: &'static str,
    pub source_github: &'static str,
    pub source_gitlab: &'static str,

    pub project_repo: &'static str,
    pub project_live: &'static str,
    pub project_fork: &'static str,
    pub project_featured: &'static str,

    pub about_eyebrow: &'static str,
    pub about_title: &'static str,
    pub about_now: &'static str,
    pub about_availability: &'static str,
    pub about_since: &'static str,

    pub stack_eyebrow: &'static str,
    pub stack_title: &'static str,
    pub stack_desc: &'static str,
    pub stack_langs: &'static str,
    pub stack_systems: &'static str,
    pub stack_tools: &'static str,

    pub contact_eyebrow: &'static str,
    pub contact_github: &'static str,
    pub contact_gitlab: &'static str,
    pub contact_work: &'static str,

    pub footer_built: &'static str,
    pub footer_source: &'static str,
    pub footer_gitlab: &'static str,
    pub footer_admin: &'static str,
    pub footer_privacy: &'static str,

    pub notfound_title: &'static str,
    pub notfound_desc: &'static str,
    pub notfound_back: &'static str,

    pub projects_unit: &'static str,
}

const FI_UI: Ui = Ui {
    nav_work: "Työt",
    nav_about: "Minusta",
    nav_stack: "Työkalupakki",
    nav_contact: "Yhteys",
    nav_primary: "Päävalikko",
    nav_footer: "Alavalikko",
    skip_to_content: "Siirry sisältöön",
    menu_open: "Avaa valikko",
    menu_close: "Sulje valikko",
    lang_switch: "Vaihda kieli",

    hero_cta_work: "Katso työt",
    hero_cta_github: "GitHub",
    hero_scroll: "Vieritä alas",

    stats_repos: "Julkista repoa",
    stats_languages: "Kieltä",
    stats_projects: "Projektia",
    stats_since: "Vuodesta",

    terminal_title: "~/jiiihpeeh — zsh",
    terminal_whoami: "whoami",
    terminal_stack: "stack --list",
    terminal_now: "cat /now",
    terminal_status: "status",
    terminal_online: "linjoilla — rakentaa jotain",

    marquee_label: "Työkalut, joilla ajattelen",

    selected_eyebrow: "01 — Valitut työt",
    selected_title: "Juttuja, joita olen rakentanut.",
    selected_desc: "Muutama projekti, joka näyttää miten ajattelen: pienet pinnat, terävät sisukset ja halu saada asiat valmiiksi.",
    selected_all: "Kaikki työt",

    archive_eyebrow: "02 — Arkisto",
    archive_title: "Kaikki muu.",
    archive_desc: "Koko avoimen lähdekoodin hylly – suodattimet mukana.",
    archive_filter_label: "Suodata kielen mukaan",
    archive_source_label: "Suodata alustan mukaan",
    archive_all: "Kaikki",
    archive_empty: "Yksikään projekti ei vastaa suodatinta.",
    source_github: "GitHub",
    source_gitlab: "GitLab",

    project_repo: "Repositorio",
    project_live: "Live",
    project_fork: "Fork",
    project_featured: "Nostettu",

    about_eyebrow: "03 — Minusta",
    about_title: "Rakennettu julkisesti.",
    about_now: "Nyt",
    about_availability: "Tilanne",
    about_since: "Avointa lähdekoodia vuodesta",

    stack_eyebrow: "04 — Työkalupakki",
    stack_title: "Kielet ja työkalut.",
    stack_desc: "Pino vaihtuu ongelman mukaan. Näihin palaan yhä uudelleen.",
    stack_langs: "Kielet",
    stack_systems: "Järjestelmät ja kehykset",
    stack_tools: "Työkalut ja alustat",

    contact_eyebrow: "05 — Yhteys",
    contact_github: "Löydät minut GitHubista",
    contact_gitlab: "GitLabissa",
    contact_work: "Katso työt",

    footer_built: "Rakennettu Rustilla, Leptoksella ja Axumilla.",
    footer_source: "Lähdekoodi GitHubissa",
    footer_gitlab: "GitLabissa",
    footer_admin: "CMS",
    footer_privacy: "Ei seurantaa. Vain välttämättömät evästeet.",

    notfound_title: "Tämä sivu katosi matkalla.",
    notfound_desc: "Linkki voi olla vanha tai sivua ei koskaan ollutkaan.",
    notfound_back: "Takaisin portfolioon",

    projects_unit: "projektia",
};

const EN_UI: Ui = Ui {
    nav_work: "Work",
    nav_about: "About",
    nav_stack: "Toolbox",
    nav_contact: "Contact",
    nav_primary: "Primary",
    nav_footer: "Footer",
    skip_to_content: "Skip to content",
    menu_open: "Open menu",
    menu_close: "Close menu",
    lang_switch: "Switch language",

    hero_cta_work: "See the work",
    hero_cta_github: "GitHub",
    hero_scroll: "Scroll to explore",

    stats_repos: "Public repos",
    stats_languages: "Languages",
    stats_projects: "Projects",
    stats_since: "Since",

    terminal_title: "~/jiiihpeeh — zsh",
    terminal_whoami: "whoami",
    terminal_stack: "stack --list",
    terminal_now: "cat /now",
    terminal_status: "status",
    terminal_online: "online — building something",

    marquee_label: "Tools I think in",

    selected_eyebrow: "01 — Selected work",
    selected_title: "Things I've built.",
    selected_desc: "A few projects that show how I think: small surfaces, sharp internals, and a bias toward shipping.",
    selected_all: "All work",

    archive_eyebrow: "02 — Archive",
    archive_title: "Everything else.",
    archive_desc: "The full open-source shelf — filters included.",
    archive_filter_label: "Filter by language",
    archive_source_label: "Filter by platform",
    archive_all: "All",
    archive_empty: "No projects match that filter.",
    source_github: "GitHub",
    source_gitlab: "GitLab",

    project_repo: "Repository",
    project_live: "Live",
    project_fork: "Fork",
    project_featured: "Featured",

    about_eyebrow: "03 — About",
    about_title: "Built in public.",
    about_now: "Now",
    about_availability: "Availability",
    about_since: "Open source since",

    stack_eyebrow: "04 — Toolbox",
    stack_title: "Languages and tools.",
    stack_desc: "The stack changes with the problem. These are the ones I keep reaching for.",
    stack_langs: "Languages",
    stack_systems: "Systems & frameworks",
    stack_tools: "Tools & platforms",

    contact_eyebrow: "05 — Contact",
    contact_github: "Find me on GitHub",
    contact_gitlab: "On GitLab",
    contact_work: "See the work",

    footer_built: "Built with Rust, Leptos and Axum.",
    footer_source: "Source on GitHub",
    footer_gitlab: "On GitLab",
    footer_admin: "CMS",
    footer_privacy: "No tracking. Essential cookies only.",

    notfound_title: "This page wandered off.",
    notfound_desc: "The link may be old, or the page never existed.",
    notfound_back: "Back to the portfolio",

    projects_unit: "projects",
};

pub fn ui(lang: Lang) -> &'static Ui {
    match lang {
        Lang::Fi => &FI_UI,
        Lang::En => &EN_UI,
    }
}

pub struct AdminText {
    pub login_title: &'static str,
    pub login_subtitle: &'static str,
    pub username: &'static str,
    pub password: &'static str,
    pub sign_in: &'static str,
    pub signing_in: &'static str,
    pub login_error: &'static str,
    pub back_to_site: &'static str,

    pub dashboard_title: &'static str,
    pub dashboard_subtitle: &'static str,
    pub tab_projects: &'static str,
    pub tab_site: &'static str,
    pub tab_account: &'static str,
    pub logout: &'static str,
    pub view_site: &'static str,

    pub new_project: &'static str,
    pub edit_project: &'static str,
    pub import_repo: &'static str,
    pub import_title: &'static str,
    pub import_subtitle: &'static str,
    pub import_source: &'static str,
    pub import_path: &'static str,
    pub import_placeholder: &'static str,
    pub import_fetch: &'static str,
    pub import_fetching: &'static str,
    pub import_use: &'static str,
    pub import_hint: &'static str,
    pub import_archived: &'static str,
    pub edit: &'static str,
    pub delete: &'static str,
    pub save: &'static str,
    pub saving: &'static str,
    pub cancel: &'static str,
    pub close: &'static str,

    pub published: &'static str,
    pub draft: &'static str,
    pub featured: &'static str,
    pub order: &'static str,
    pub actions: &'static str,
    pub search_placeholder: &'static str,
    pub all_languages: &'static str,
    pub projects_empty: &'static str,
    pub confirm_delete: &'static str,

    pub saved: &'static str,
    pub created: &'static str,
    pub deleted: &'static str,

    pub error_generic: &'static str,
    pub error_auth: &'static str,
    pub error_network: &'static str,
    pub error_fields: &'static str,

    pub section_details: &'static str,
    pub section_content: &'static str,
    pub section_visibility: &'static str,

    pub field_name: &'static str,
    pub field_year: &'static str,
    pub field_language: &'static str,
    pub field_url: &'static str,
    pub field_homepage: &'static str,
    pub field_stars: &'static str,
    pub field_topics: &'static str,
    pub field_topics_hint: &'static str,
    pub field_kind: &'static str,
    pub field_source: &'static str,
    pub source_github: &'static str,
    pub source_gitlab: &'static str,
    pub field_summary_en: &'static str,
    pub field_summary_fi: &'static str,
    pub kind_original: &'static str,
    pub kind_fork: &'static str,

    pub site_title: &'static str,
    pub site_subtitle: &'static str,
    pub identity_section: &'static str,
    pub hero_section: &'static str,
    pub about_section: &'static str,
    pub meta_section: &'static str,
    pub field_display_name: &'static str,
    pub field_handle: &'static str,
    pub field_github: &'static str,
    pub field_gitlab: &'static str,
    pub field_repos: &'static str,
    pub field_since: &'static str,
    pub field_role: &'static str,
    pub field_headline: &'static str,
    pub field_intro: &'static str,
    pub field_about: &'static str,
    pub field_availability: &'static str,
    pub field_now: &'static str,
    pub field_contact: &'static str,
    pub field_meta_title: &'static str,
    pub field_meta_description: &'static str,

    pub account_title: &'static str,
    pub account_subtitle: &'static str,
    pub current_password: &'static str,
    pub new_password: &'static str,
    pub confirm_password: &'static str,
    pub update_password: &'static str,
    pub password_mismatch: &'static str,
    pub password_updated: &'static str,
    pub password_rule: &'static str,
    pub dismiss: &'static str,

    pub move_up: &'static str,
    pub move_down: &'static str,
    pub edit_item: &'static str,
    pub delete_item: &'static str,
}

const FI_ADMIN: AdminText = AdminText {
    login_title: "Kirjaudu sisällönhallintaan",
    login_subtitle:
        "Yksi tekijä, yksi portfolio. Istunto on httpOnly ja vanhenee seitsemässä päivässä.",
    username: "Käyttäjänimi",
    password: "Salasana",
    sign_in: "Kirjaudu",
    signing_in: "Kirjaudutaan…",
    login_error: "Väärä käyttäjänimi tai salasana.",
    back_to_site: "Takaisin sivustolle",

    dashboard_title: "Sisällönhallinta",
    dashboard_subtitle: "Projektit, sivuston tekstit ja tili.",
    tab_projects: "Projektit",
    tab_site: "Sivuston tekstit",
    tab_account: "Tili",
    logout: "Kirjaudu ulos",
    view_site: "Näytä sivusto",

    new_project: "Uusi projekti",
    edit_project: "Muokkaa projektia",
    import_repo: "Hae reposta",
    import_title: "Hae tiedot repositoriosta",
    import_subtitle:
        "Hae julkinen repo ja esitäytä projekti. Tarkista molemmat kielet ennen julkaisua.",
    import_source: "Lähde",
    import_path: "Repositorion polku",
    import_placeholder: "omistaja/repo tai liitä URL",
    import_fetch: "Hae tiedot",
    import_fetching: "Haetaan…",
    import_use: "Luo luonnos",
    import_hint: "Luonnos tallennetaan julkaisemattomana. Lisää suomennos ennen julkaisua.",
    import_archived: "Arkistoitu",
    edit: "Muokkaa",
    delete: "Poista",
    save: "Tallenna",
    saving: "Tallennetaan…",
    cancel: "Peruuta",
    close: "Sulje",

    published: "Julkaistu",
    draft: "Luonnos",
    featured: "Nostettu",
    order: "Järjestys",
    actions: "Toiminnot",
    search_placeholder: "Hae projekteja…",
    all_languages: "Kaikki kielet",
    projects_empty: "Ei vielä projekteja. Luo ensimmäinen.",
    confirm_delete: "Poistetaanko projekti? Tätä ei voi perua.",

    saved: "Tallennettu.",
    created: "Projekti luotu.",
    deleted: "Projekti poistettu.",

    error_generic: "Jokin meni pieleen.",
    error_auth: "Istunto vanheni. Kirjaudu uudelleen.",
    error_network: "Verkkovirhe.",
    error_fields: "Tarkista kentät.",

    section_details: "Perustiedot",
    section_content: "Sisältö",
    section_visibility: "Näkyvyys",

    field_name: "Nimi",
    field_year: "Vuosi",
    field_language: "Kieli",
    field_url: "Repo-URL",
    field_homepage: "Kotisivu",
    field_stars: "Tähdet",
    field_topics: "Aiheet",
    field_topics_hint: "Erottele pilkulla",
    field_kind: "Tyyppi",
    field_source: "Alusta",
    source_github: "GitHub",
    source_gitlab: "GitLab",
    field_summary_en: "Yhteenveto (EN)",
    field_summary_fi: "Yhteenveto (FI)",
    kind_original: "Oma projekti",
    kind_fork: "Fork",

    site_title: "Sivuston tekstit",
    site_subtitle: "Julkinen sisältö. Käyttöliittymän otsikot ja painikkeet ovat koodissa.",
    identity_section: "Perustiedot",
    hero_section: "Hero",
    about_section: "Minusta",
    meta_section: "Hakukoneet",
    field_display_name: "Näyttönimi",
    field_handle: "Käyttäjätunnus",
    field_github: "GitHub-URL",
    field_gitlab: "GitLab-URL",
    field_repos: "Julkisia repoja",
    field_since: "Aloitusvuosi",
    field_role: "Rooli",
    field_headline: "Otsikko",
    field_intro: "Johdanto",
    field_about: "Minusta-teksti",
    field_availability: "Tilanne",
    field_now: "Nyt",
    field_contact: "Yhteydenotto",
    field_meta_title: "Meta-otsikko",
    field_meta_description: "Meta-kuvaus",

    account_title: "Tili",
    account_subtitle: "Vaihda sisällönhallinnan salasana.",
    current_password: "Nykyinen salasana",
    new_password: "Uusi salasana",
    confirm_password: "Vahvista uusi salasana",
    update_password: "Päivitä salasana",
    password_mismatch: "Salasanat eivät täsmää.",
    password_updated: "Salasana päivitetty.",
    password_rule: "Vähintään 12 merkkiä.",
    dismiss: "Sulje ilmoitus",

    move_up: "Siirrä ylös",
    move_down: "Siirrä alas",
    edit_item: "Muokkaa",
    delete_item: "Poista",
};

const EN_ADMIN: AdminText = AdminText {
    login_title: "Sign in to the CMS",
    login_subtitle: "One editor, one portfolio. Sessions are httpOnly and expire in seven days.",
    username: "Username",
    password: "Password",
    sign_in: "Sign in",
    signing_in: "Signing in…",
    login_error: "Wrong username or password.",
    back_to_site: "Back to the site",

    dashboard_title: "Content manager",
    dashboard_subtitle: "Projects, site copy and account.",
    tab_projects: "Projects",
    tab_site: "Site copy",
    tab_account: "Account",
    logout: "Log out",
    view_site: "View site",

    new_project: "New project",
    edit_project: "Edit project",
    import_repo: "Import repo",
    import_title: "Import from repository",
    import_subtitle:
        "Fetch a public repo and prefill a project. Review both languages before publishing.",
    import_source: "Source",
    import_path: "Repository path",
    import_placeholder: "owner/repo or paste a URL",
    import_fetch: "Fetch metadata",
    import_fetching: "Fetching…",
    import_use: "Create draft",
    import_hint: "Saved as an unpublished draft. Add the Finnish translation before publishing.",
    import_archived: "Archived",
    edit: "Edit",
    delete: "Delete",
    save: "Save",
    saving: "Saving…",
    cancel: "Cancel",
    close: "Close",

    published: "Published",
    draft: "Draft",
    featured: "Featured",
    order: "Order",
    actions: "Actions",
    search_placeholder: "Search projects…",
    all_languages: "All languages",
    projects_empty: "No projects yet. Create the first one.",
    confirm_delete: "Delete this project? This cannot be undone.",

    saved: "Saved.",
    created: "Project created.",
    deleted: "Project deleted.",

    error_generic: "Something went wrong.",
    error_auth: "Your session expired. Sign in again.",
    error_network: "Network error.",
    error_fields: "Check the fields.",

    section_details: "Details",
    section_content: "Content",
    section_visibility: "Visibility",

    field_name: "Name",
    field_year: "Year",
    field_language: "Language",
    field_url: "Repo URL",
    field_homepage: "Homepage",
    field_stars: "Stars",
    field_topics: "Topics",
    field_topics_hint: "Comma separated",
    field_kind: "Kind",
    field_source: "Source",
    source_github: "GitHub",
    source_gitlab: "GitLab",
    field_summary_en: "Summary (EN)",
    field_summary_fi: "Summary (FI)",
    kind_original: "Original",
    kind_fork: "Fork",

    site_title: "Site copy",
    site_subtitle: "Public editorial content. UI labels and buttons live in code.",
    identity_section: "Identity",
    hero_section: "Hero",
    about_section: "About",
    meta_section: "Search engines",
    field_display_name: "Display name",
    field_handle: "Handle",
    field_github: "GitHub URL",
    field_gitlab: "GitLab URL",
    field_repos: "Public repos",
    field_since: "Building since",
    field_role: "Role",
    field_headline: "Headline",
    field_intro: "Intro",
    field_about: "About copy",
    field_availability: "Availability",
    field_now: "Now",
    field_contact: "Contact",
    field_meta_title: "Meta title",
    field_meta_description: "Meta description",

    account_title: "Account",
    account_subtitle: "Change the CMS password.",
    current_password: "Current password",
    new_password: "New password",
    confirm_password: "Confirm new password",
    update_password: "Update password",
    password_mismatch: "The passwords do not match.",
    password_updated: "Password updated.",
    password_rule: "At least 12 characters.",
    dismiss: "Dismiss notice",

    move_up: "Move up",
    move_down: "Move down",
    edit_item: "Edit",
    delete_item: "Delete",
};

pub fn admin_text(lang: Lang) -> &'static AdminText {
    match lang {
        Lang::Fi => &FI_ADMIN,
        Lang::En => &EN_ADMIN,
    }
}

pub fn persist_lang(lang: Lang) {
    let Some(window) = web_sys::window() else {
        return;
    };

    if let Some(document) = window.document() {
        if let Ok(html_document) = document.dyn_into::<web_sys::HtmlDocument>() {
            let _ = html_document.set_cookie(&format!(
                "lang={}; Path=/; SameSite=Lax; Max-Age=31536000",
                lang.code()
            ));
        }
    }

    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.set_item("lang", lang.code());
    }
}

pub fn sync_url(lang: Lang) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let path = location.pathname().unwrap_or_else(|_| "/".into());
    let hash = location.hash().unwrap_or_default();
    let url = format!("{path}?lang={}{hash}", lang.code());

    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&url));
    }
}

pub fn apply_document(lang: Lang, site: &SiteContent) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };

    if let Some(root) = document.document_element() {
        let _ = root.set_attribute("lang", lang.code());
    }

    document.set_title(site.meta_title.get(lang.code()));
    let description = site.meta_description.get(lang.code());

    set_meta(&document, "meta[name=\"description\"]", description);
    set_meta(
        &document,
        "meta[property=\"og:title\"]",
        site.meta_title.get(lang.code()),
    );
    set_meta(&document, "meta[property=\"og:description\"]", description);
    set_meta(
        &document,
        "meta[property=\"og:locale\"]",
        if lang == Lang::Fi { "fi_FI" } else { "en_US" },
    );
}

fn set_meta(document: &web_sys::Document, selector: &str, content: &str) {
    if let Ok(Some(element)) = document.query_selector(selector) {
        let _ = element.set_attribute("content", content);
    }
}
