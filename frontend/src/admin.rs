use leptos::prelude::*;
use leptos::task::spawn_local;
use portfolio_shared::{Localized, Project, ProjectInput, ProjectKind, ProjectSource, RepoPreview};
use web_sys::SubmitEvent;

use crate::api;
use crate::i18n::{admin_text, use_lang, LangCtx};
use crate::state::{use_projects, use_site};
use crate::ui::{Brand, LangSwitch};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Projects,
    Site,
    Account,
}

#[derive(Clone)]
struct Notice {
    text: String,
    error: bool,
}

impl Notice {
    fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: false,
        }
    }

    fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: true,
        }
    }
}

#[derive(Clone, Copy)]
struct AdminCtx {
    lang: LangCtx,
    user: RwSignal<Option<String>>,
    projects: RwSignal<Vec<Project>>,
    site: RwSignal<portfolio_shared::SiteContent>,
    tab: RwSignal<Tab>,
    editing: RwSignal<Option<Draft>>,
    import_open: RwSignal<bool>,
    notice: RwSignal<Option<Notice>>,
    busy: RwSignal<bool>,
}

fn admin_ctx() -> AdminCtx {
    expect_context::<AdminCtx>()
}

#[derive(Clone)]
struct Draft {
    is_new: bool,
    id: String,
    name: String,
    year: String,
    language: String,
    summary_en: String,
    summary_fi: String,
    topics: String,
    url: String,
    homepage: String,
    stars: String,
    featured: bool,
    published: bool,
    kind: ProjectKind,
    source: ProjectSource,
}

impl Draft {
    fn empty() -> Self {
        let year = js_sys::Date::new_0().get_full_year().to_string();
        Self {
            is_new: true,
            id: String::new(),
            name: String::new(),
            year,
            language: "Rust".into(),
            summary_en: String::new(),
            summary_fi: String::new(),
            topics: String::new(),
            url: "https://github.com/jiiihpeeh/".into(),
            homepage: String::new(),
            stars: "0".into(),
            featured: false,
            published: true,
            kind: ProjectKind::Original,
            source: ProjectSource::GitHub,
        }
    }

    fn from_project(project: &Project) -> Self {
        Self {
            is_new: false,
            id: project.id.clone(),
            name: project.name.clone(),
            year: project.year.to_string(),
            language: project.language.clone(),
            summary_en: project.summary.en.clone(),
            summary_fi: project.summary.fi.clone(),
            topics: project.topics.join(", "),
            url: project.url.clone(),
            homepage: project.homepage.clone().unwrap_or_default(),
            stars: project.stars.to_string(),
            featured: project.featured,
            published: project.published,
            kind: project.kind,
            source: project.source,
        }
    }

    fn from_preview(preview: RepoPreview) -> Self {
        Self {
            is_new: true,
            id: String::new(),
            name: preview.name,
            year: preview.year.to_string(),
            language: if preview.language.trim().is_empty() {
                "Other".into()
            } else {
                preview.language
            },
            summary_en: preview.description,
            summary_fi: String::new(),
            topics: preview.topics.join(", "),
            url: preview.url,
            homepage: preview.homepage.unwrap_or_default(),
            stars: preview.stars.to_string(),
            featured: false,
            published: false,
            kind: preview.kind,
            source: preview.source,
        }
    }

    fn to_input(&self) -> Result<ProjectInput, &'static str> {
        let year = self.year.trim().parse::<u16>().map_err(|_| "year")?;
        let stars = self.stars.trim().parse::<u32>().map_err(|_| "stars")?;

        if self.name.trim().is_empty() || self.url.trim().is_empty() {
            return Err("required");
        }

        let homepage = self.homepage.trim();
        let topics = self
            .topics
            .split(',')
            .map(str::trim)
            .filter(|topic| !topic.is_empty())
            .map(str::to_string)
            .collect();

        Ok(ProjectInput {
            name: self.name.trim().to_string(),
            year,
            language: self.language.trim().to_string(),
            summary: Localized {
                en: self.summary_en.trim().to_string(),
                fi: self.summary_fi.trim().to_string(),
            },
            topics,
            url: self.url.trim().to_string(),
            homepage: (!homepage.is_empty()).then(|| homepage.to_string()),
            stars,
            featured: self.featured,
            published: self.published,
            kind: self.kind,
            source: self.source,
        })
    }
}

#[component]
pub fn AdminPage(initial_user: Option<String>) -> impl IntoView {
    let lang = use_lang();
    let projects = use_projects().0;
    let site = use_site().0;

    let ctx = AdminCtx {
        lang,
        user: RwSignal::new(initial_user),
        projects,
        site,
        tab: RwSignal::new(Tab::Projects),
        editing: RwSignal::new(None),
        import_open: RwSignal::new(false),
        notice: RwSignal::new(None),
        busy: RwSignal::new(false),
    };
    provide_context(ctx);

    view! {
        {move || {
            if ctx.user.get().is_some() {
                view! { <Dashboard/> }.into_any()
            } else {
                view! { <LoginGate/> }.into_any()
            }
        }}
    }
}

fn report_error(ctx: AdminCtx, error: api::ApiError) {
    if error.is_auth() {
        ctx.user.set(None);
        ctx.editing.set(None);
        ctx.notice.set(Some(Notice::error(
            admin_text(ctx.lang.0.get_untracked()).error_auth,
        )));
    } else {
        ctx.notice.set(Some(Notice::error(error.message)));
    }
}

#[component]
fn LoginGate() -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());

    let username = RwSignal::new("admin".to_string());
    let password = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        error.set(None);

        let username_value = username.get_untracked();
        let password_value = password.get_untracked();

        spawn_local(async move {
            match api::login(&username_value, &password_value).await {
                Ok(user) => {
                    ctx.user.set(Some(user));
                    ctx.notice.set(None);

                    match (
                        api::fetch_admin_projects().await,
                        api::fetch_admin_site().await,
                    ) {
                        (Ok(projects), Ok(site)) => {
                            ctx.projects.set(projects);
                            ctx.site.set(site);
                        }
                        (Err(err), _) | (_, Err(err)) => report_error(ctx, err),
                    }
                }
                Err(err) => {
                    if err.is_auth() {
                        error.set(Some(
                            admin_text(ctx.lang.0.get_untracked()).login_error.into(),
                        ));
                    } else {
                        error.set(Some(err.message));
                    }
                }
            }
            pending.set(false);
        });
    };

    view! {
        <div class="admin-login-shell">
            <a class="skip-link" href="#admin-main">{move || crate::i18n::ui(ctx.lang.0.get()).skip_to_content}</a>
            <header class="admin-topbar">
                <div class="container admin-topbar-inner">
                    <Brand/>
                    <div class="admin-topbar-actions">
                        <LangSwitch/>
                        <a class="text-link" href="/">
                            {move || text().back_to_site}
                            <span aria-hidden="true">"↗"</span>
                        </a>
                    </div>
                </div>
            </header>

            <main class="admin-login-main" id="admin-main">
                <form class="admin-login-card" on:submit=submit>
                    <span class="eyebrow">"// CMS"</span>
                    <h1>{move || text().login_title}</h1>
                    <p class="admin-subtitle">{move || text().login_subtitle}</p>

                    <label class="field">
                        <span class="field-label">{move || text().username}</span>
                        <input
                            type="text"
                            name="username"
                            autocomplete="username"
                            prop:value=move || username.get()
                            on:input=move |event| username.set(event_target_value(&event))
                            required
                        />
                    </label>

                    <label class="field">
                        <span class="field-label">{move || text().password}</span>
                        <input
                            type="password"
                            name="password"
                            autocomplete="current-password"
                            prop:value=move || password.get()
                            on:input=move |event| password.set(event_target_value(&event))
                            required
                        />
                    </label>

                    {move || error.get().map(|message| view! {
                        <p class="form-error" role="alert">{message}</p>
                    })}

                    <button class="btn btn-primary admin-submit" type="submit" disabled=move || pending.get()>
                        {move || if pending.get() { text().signing_in } else { text().sign_in }}
                        <span class="btn-arrow" aria-hidden="true">"→"</span>
                    </button>
                </form>
            </main>
        </div>
    }
}

#[component]
fn Dashboard() -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());

    let logout = move |_| {
        spawn_local(async move {
            let _ = api::logout().await;
            ctx.user.set(None);
            ctx.projects.set(Vec::new());
            ctx.tab.set(Tab::Projects);
            ctx.editing.set(None);
            ctx.notice.set(None);
        });
    };

    view! {
        <div class="admin-shell">
            <a class="skip-link" href="#admin-main">{move || crate::i18n::ui(ctx.lang.0.get()).skip_to_content}</a>
            <header class="admin-header">
                <div class="container admin-header-inner">
                    <div class="admin-brand-group">
                        <Brand/>
                        <span class="admin-badge">{move || text().dashboard_title}</span>
                    </div>
                    <div class="admin-header-actions">
                        <span class="admin-user">
                            <span class="status-dot"></span>
                            {move || ctx.user.get().unwrap_or_default()}
                        </span>
                        <LangSwitch/>
                        <a class="btn btn-ghost btn-small" href="/">
                            {move || text().view_site}
                            <span aria-hidden="true">"↗"</span>
                        </a>
                        <button class="btn btn-ghost btn-small" type="button" on:click=logout>
                            {move || text().logout}
                        </button>
                    </div>
                </div>
            </header>

            <div class="admin-subbar">
                <div class="container admin-subbar-inner">
                    <nav class="admin-tabs" aria-label=move || text().dashboard_title>
                        <button
                            type="button"
                            class=move || if ctx.tab.get() == Tab::Projects { "admin-tab is-active" } else { "admin-tab" }
                            on:click=move |_| ctx.tab.set(Tab::Projects)
                        >
                            {move || text().tab_projects}
                            <span class="chip-count">{move || ctx.projects.get().len()}</span>
                        </button>
                        <button
                            type="button"
                            class=move || if ctx.tab.get() == Tab::Site { "admin-tab is-active" } else { "admin-tab" }
                            on:click=move |_| ctx.tab.set(Tab::Site)
                        >
                            {move || text().tab_site}
                        </button>
                        <button
                            type="button"
                            class=move || if ctx.tab.get() == Tab::Account { "admin-tab is-active" } else { "admin-tab" }
                            on:click=move |_| ctx.tab.set(Tab::Account)
                        >
                            {move || text().tab_account}
                        </button>
                    </nav>
                    <p class="admin-subtitle">{move || text().dashboard_subtitle}</p>
                </div>
            </div>

            <main class="container admin-main" id="admin-main">
                <h1 class="sr-only">{move || text().dashboard_title}</h1>
                <NoticeBanner/>
                {move || match ctx.tab.get() {
                    Tab::Projects => view! { <ProjectsPanel/> }.into_any(),
                    Tab::Site => view! { <SitePanel/> }.into_any(),
                    Tab::Account => view! { <AccountPanel/> }.into_any(),
                }}
            </main>

            <Show when=move || ctx.editing.get().is_some() fallback=|| ()>
                <ProjectEditor/>
            </Show>
            <Show when=move || ctx.import_open.get() fallback=|| ()>
                <ImportRepoDialog/>
            </Show>
        </div>
    }
}

#[component]
fn NoticeBanner() -> impl IntoView {
    let ctx = admin_ctx();

    view! {
        {move || ctx.notice.get().map(|notice| {
            let class = if notice.error {
                "admin-notice is-error"
            } else {
                "admin-notice"
            };
            view! {
                <div class=class role="status">
                    <span>{notice.text}</span>
                    <button
                        type="button"
                        class="notice-close"
                        aria-label=move || crate::i18n::admin_text(ctx.lang.0.get()).dismiss
                        on:click=move |_| ctx.notice.set(None)
                    >
                        <span aria-hidden="true">"×"</span>
                    </button>
                </div>
            }
        })}
    }
}

#[component]
fn ProjectsPanel() -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());
    let query = RwSignal::new(String::new());

    let new_project = move |_| ctx.editing.set(Some(Draft::empty()));

    let filtered = move || {
        let needle = query.get().trim().to_lowercase();
        ctx.projects
            .get()
            .into_iter()
            .filter(|project| {
                needle.is_empty()
                    || project.name.to_lowercase().contains(&needle)
                    || project.id.contains(&needle)
                    || project.language.to_lowercase().contains(&needle)
            })
            .collect::<Vec<_>>()
    };

    view! {
        <section class="admin-panel">
            <div class="admin-toolbar">
                <div class="admin-toolbar-title">
                    <span class="eyebrow">{move || text().tab_projects}</span>
                    <strong>{move || format!("{} {}", ctx.projects.get().len(), crate::i18n::ui(ctx.lang.0.get()).projects_unit)}</strong>
                </div>
                <div class="admin-toolbar-actions">
                    <input
                        class="admin-search"
                        type="search"
                        placeholder=move || text().search_placeholder
                        prop:value=move || query.get()
                        on:input=move |event| query.set(event_target_value(&event))
                    />
                    <button class="btn btn-ghost btn-small" type="button" on:click=move |_| ctx.import_open.set(true)>
                        {move || text().import_repo}
                        <span aria-hidden="true">"↧"</span>
                    </button>
                    <button class="btn btn-primary btn-small" type="button" on:click=new_project>
                        {move || text().new_project}
                        <span aria-hidden="true">"+"</span>
                    </button>
                </div>
            </div>

            <Show
                when=move || !ctx.projects.get().is_empty()
                fallback=move || view! {
                    <div class="admin-empty">
                        <p>{move || text().projects_empty}</p>
                        <button class="btn btn-primary" type="button" on:click=new_project>
                            {move || text().new_project}
                        </button>
                    </div>
                }
            >
                <div class="admin-list">
                    {move || filtered().into_iter().map(|project| {
                        let index = ctx.projects.get_untracked().iter().position(|item| item.id == project.id).unwrap_or(0);
                        view! { <ProjectRow project=project index=index/> }
                    }).collect_view()}
                </div>
            </Show>
        </section>
    }
}

#[component]
fn ProjectRow(project: Project, index: usize) -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());

    let project_for_edit = project.clone();
    let project_for_delete = project.clone();
    let project_for_publish = project.clone();
    let project_for_feature = project.clone();

    let published = project.published;
    let featured = project.featured;
    let id = project.id.clone();
    let name = project.name.clone();
    let language = project.language.clone();
    let year = project.year;
    let source = project.source;
    let source_class = if source == ProjectSource::GitLab {
        "source-tag is-gitlab"
    } else {
        "source-tag"
    };

    let edit = move |_| {
        ctx.editing
            .set(Some(Draft::from_project(&project_for_edit)))
    };
    let delete = move |_| delete_project(ctx, project_for_delete.id.clone());
    let toggle_publish =
        move |_| toggle_project(ctx, project_for_publish.clone(), Toggle::Published);
    let toggle_feature =
        move |_| toggle_project(ctx, project_for_feature.clone(), Toggle::Featured);

    view! {
        <article class="admin-row">
            <div class="admin-order">
                <button
                    type="button"
                    class="icon-button"
                    aria-label=move || text().move_up
                    disabled=index == 0
                    on:click=move |_| move_project(ctx, index, -1)
                >
                    <span aria-hidden="true">"↑"</span>
                </button>
                <button
                    type="button"
                    class="icon-button"
                    aria-label=move || text().move_down
                    on:click=move |_| move_project(ctx, index, 1)
                >
                    <span aria-hidden="true">"↓"</span>
                </button>
            </div>

            <div class="admin-row-main">
                <div class="admin-row-title">
                    <strong>{name.clone()}</strong>
                    <span class="mono admin-row-id">{id.clone()}</span>
                </div>
                <div class="admin-row-meta">
                    <span>{language.clone()}</span>
                    <span class="meta-sep">"·"</span>
                    <span>{year}</span>
                    <span class=source_class>{source.label()}</span>
                </div>
            </div>

            <div class="admin-row-toggles">
                <button
                    type="button"
                    class=if published { "status-pill is-published" } else { "status-pill is-draft" }
                    on:click=toggle_publish
                >
                    {move || if published { text().published } else { text().draft }}
                </button>
                <button
                    type="button"
                    class=if featured { "star-button is-active" } else { "star-button" }
                    aria-label=move || text().featured
                    aria-pressed=if featured { "true" } else { "false" }
                    on:click=toggle_feature
                >
                    <span aria-hidden="true">{if featured { "★" } else { "☆" }}</span>
                </button>
            </div>

            <div class="admin-row-actions">
                <button type="button" class="btn btn-ghost btn-tiny" on:click=edit>
                    {move || text().edit}
                </button>
                <button type="button" class="btn btn-danger btn-tiny" on:click=delete>
                    {move || text().delete}
                </button>
            </div>
        </article>
    }
}

#[derive(Clone, Copy)]
enum Toggle {
    Published,
    Featured,
}

fn toggle_project(ctx: AdminCtx, project: Project, toggle: Toggle) {
    let id = project.id.clone();
    let mut input = ProjectInput::from(&project);

    match toggle {
        Toggle::Published => input.published = !input.published,
        Toggle::Featured => input.featured = !input.featured,
    }

    spawn_local(async move {
        match api::update_project(&id, &input).await {
            Ok(saved) => {
                ctx.projects.update(|projects| {
                    if let Some(existing) = projects.iter_mut().find(|item| item.id == saved.id) {
                        *existing = saved;
                    }
                });
            }
            Err(error) => report_error(ctx, error),
        }
    });
}

fn move_project(ctx: AdminCtx, index: usize, delta: isize) {
    let mut projects = ctx.projects.get_untracked();
    let target = index as isize + delta;
    if target < 0 || target >= projects.len() as isize {
        return;
    }

    projects.swap(index, target as usize);
    let ids = projects
        .iter()
        .map(|project| project.id.clone())
        .collect::<Vec<_>>();
    ctx.projects.set(projects);

    spawn_local(async move {
        if let Err(error) = api::reorder_projects(&ids).await {
            report_error(ctx, error);
        }
    });
}

fn delete_project(ctx: AdminCtx, id: String) {
    let Some(window) = web_sys::window() else {
        return;
    };
    if !window
        .confirm_with_message(admin_text(ctx.lang.0.get_untracked()).confirm_delete)
        .unwrap_or(false)
    {
        return;
    }

    spawn_local(async move {
        match api::delete_project(&id).await {
            Ok(()) => {
                ctx.projects
                    .update(|projects| projects.retain(|item| item.id != id));
                ctx.notice.set(Some(Notice::ok(
                    admin_text(ctx.lang.0.get_untracked()).deleted,
                )));
            }
            Err(error) => report_error(ctx, error),
        }
    });
}

#[component]
fn ImportRepoDialog() -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());

    let source = RwSignal::new(ProjectSource::GitHub);
    let repo = RwSignal::new(String::new());
    let preview = RwSignal::new(None::<RepoPreview>);
    let loading = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let close = move |_| ctx.import_open.set(false);

    let fetch = move |event: SubmitEvent| {
        event.prevent_default();
        if loading.get_untracked() {
            return;
        }

        let value = repo.get_untracked().trim().to_string();
        if value.is_empty() {
            error.set(Some(
                admin_text(ctx.lang.0.get_untracked()).error_fields.into(),
            ));
            return;
        }

        loading.set(true);
        preview.set(None);
        error.set(None);
        let source = source.get_untracked();

        spawn_local(async move {
            match api::fetch_repo_preview(source, value).await {
                Ok(fetched) => preview.set(Some(fetched)),
                Err(fetch_error) => error.set(Some(fetch_error.message)),
            }
            loading.set(false);
        });
    };

    let use_preview = move |_| {
        if let Some(fetched) = preview.get_untracked() {
            ctx.editing.set(Some(Draft::from_preview(fetched)));
            ctx.import_open.set(false);
        }
    };

    view! {
        <div class="admin-modal-backdrop">
            <form class="admin-modal admin-modal--import" role="dialog" aria-modal="true" aria-labelledby="import-title" on:submit=fetch>
                <header class="admin-modal-head">
                    <div>
                        <span class="eyebrow">"// CMS"</span>
                        <h2 id="import-title">{move || text().import_title}</h2>
                    </div>
                    <button type="button" class="icon-button" aria-label=move || text().close on:click=close>
                        <span aria-hidden="true">"×"</span>
                    </button>
                </header>

                <div class="admin-modal-body">
                    <p class="admin-subtitle">{move || text().import_subtitle}</p>

                    <div class="form-grid two import-fields">
                        <label class="field">
                            <span class="field-label">{move || text().import_source}</span>
                            <select
                                prop:value=move || source.get().as_str()
                                on:change=move |event| {
                                    let value = event_target_value(&event);
                                    source.set(if value == "gitlab" { ProjectSource::GitLab } else { ProjectSource::GitHub });
                                    preview.set(None);
                                    error.set(None);
                                }
                            >
                                <option value="github">{move || text().source_github}</option>
                                <option value="gitlab">{move || text().source_gitlab}</option>
                            </select>
                        </label>
                        <label class="field">
                            <span class="field-label">{move || text().import_path}</span>
                            <input
                                type="text"
                                name="repo"
                                required
                                placeholder=move || text().import_placeholder
                                prop:value=move || repo.get()
                                on:input=move |event| {
                                    repo.set(event_target_value(&event));
                                    preview.set(None);
                                    error.set(None);
                                }
                            />
                        </label>
                    </div>

                    <div class="import-actions">
                        <button class="btn btn-primary btn-small" type="submit" disabled=move || loading.get()>
                            {move || if loading.get() { text().import_fetching } else { text().import_fetch }}
                            <span aria-hidden="true">"↓"</span>
                        </button>
                        <p class="import-hint">{move || text().import_hint}</p>
                    </div>

                    {move || error.get().map(|message| view! {
                        <p class="form-error" role="alert">{message}</p>
                    })}

                    {move || preview.get().map(|fetched| {
                        let source_class = if fetched.source == ProjectSource::GitLab {
                            "source-tag is-gitlab"
                        } else {
                            "source-tag"
                        };
                        let archived = fetched.archived;
                        let topics = fetched.topics.iter().cloned().map(|topic| view! {
                            <span class="topic">"#" {topic}</span>
                        }).collect_view();

                        view! {
                            <div class="repo-preview">
                                <div class="repo-preview-top">
                                    <span class=source_class>{fetched.source.label()}</span>
                                    {archived.then(|| view! {
                                        <span class="badge badge-fork">{move || text().import_archived}</span>
                                    })}
                                </div>
                                <h3>{fetched.name}</h3>
                                <span class="mono repo-preview-path">{fetched.repo}</span>
                                <p class="repo-preview-desc">
                                    {if fetched.description.trim().is_empty() { "—".to_string() } else { fetched.description }}
                                </p>
                                <div class="topic-row">{topics}</div>
                                <div class="repo-preview-meta">
                                    <span>{fetched.language}</span>
                                    <span class="meta-sep">"·"</span>
                                    <span>"★ " {fetched.stars}</span>
                                    <span class="meta-sep">"·"</span>
                                    <span>{fetched.year}</span>
                                </div>
                            </div>
                        }
                    })}
                </div>

                <footer class="admin-modal-foot">
                    <div></div>
                    <div class="admin-modal-actions">
                        <button type="button" class="btn btn-ghost btn-small" on:click=close>
                            {move || text().cancel}
                        </button>
                        {move || preview.get().map(|_| view! {
                            <button type="button" class="btn btn-primary btn-small" on:click=use_preview>
                                {move || text().import_use}
                                <span aria-hidden="true">"→"</span>
                            </button>
                        })}
                    </div>
                </footer>
            </form>
        </div>
    }
}

#[component]
fn ProjectEditor() -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());

    let draft = RwSignal::new(ctx.editing.get_untracked().unwrap_or_else(Draft::empty));
    let local_error = RwSignal::new(None::<String>);

    let close = move |_| {
        ctx.editing.set(None);
        ctx.busy.set(false);
    };

    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        if ctx.busy.get_untracked() {
            return;
        }

        let input = match draft.get_untracked().to_input() {
            Ok(input) => input,
            Err(_) => {
                local_error.set(Some(
                    admin_text(ctx.lang.0.get_untracked()).error_fields.into(),
                ));
                return;
            }
        };

        let editing_id = draft.get_untracked().id;
        let is_new = draft.get_untracked().is_new;

        ctx.busy.set(true);
        spawn_local(async move {
            let result = if is_new {
                api::create_project(&input).await
            } else {
                api::update_project(&editing_id, &input).await
            };

            match result {
                Ok(saved) => {
                    ctx.projects.update(|projects| {
                        if let Some(existing) = projects.iter_mut().find(|item| item.id == saved.id)
                        {
                            *existing = saved;
                        } else {
                            projects.push(saved);
                        }
                    });
                    let message = if is_new {
                        admin_text(ctx.lang.0.get_untracked()).created
                    } else {
                        admin_text(ctx.lang.0.get_untracked()).saved
                    };
                    ctx.notice.set(Some(Notice::ok(message)));
                    ctx.editing.set(None);
                }
                Err(error) => report_error(ctx, error),
            }
            ctx.busy.set(false);
        });
    };

    let remove = move |_| {
        delete_project(ctx, draft.get_untracked().id);
        ctx.editing.set(None);
    };

    let delete_action = (!draft.get_untracked().is_new).then_some(remove);

    view! {
        <div class="admin-modal-backdrop">
            <form class="admin-modal" role="dialog" aria-modal="true" on:submit=submit>
                <header class="admin-modal-head">
                    <div>
                        <span class="eyebrow">"// CMS"</span>
                        <h2>
                            {move || if draft.get().is_new { text().new_project } else { text().edit_project }}
                        </h2>
                    </div>
                    <button type="button" class="icon-button" aria-label=move || text().close on:click=close>
                        <span aria-hidden="true">"×"</span>
                    </button>
                </header>

                <div class="admin-modal-body">
                    <div class="form-section">
                        <span class="form-section-title">{move || text().section_details}</span>
                        <div class="form-grid two">
                            <label class="field">
                                <span class="field-label">{move || text().field_name}</span>
                                <input
                                    type="text"
                                    prop:value=move || draft.get().name
                                    on:input=move |event| draft.update(|d| d.name = event_target_value(&event))
                                    required
                                />
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_language}</span>
                                <input
                                    type="text"
                                    list="language-options"
                                    prop:value=move || draft.get().language
                                    on:input=move |event| draft.update(|d| d.language = event_target_value(&event))
                                />
                                <datalist id="language-options">
                                    <option value="Rust"></option>
                                    <option value="Go"></option>
                                    <option value="Nim"></option>
                                    <option value="TypeScript"></option>
                                    <option value="JavaScript"></option>
                                    <option value="Java"></option>
                                    <option value="TeX"></option>
                                    <option value="CSS"></option>
                                    <option value="Other"></option>
                                </datalist>
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_year}</span>
                                <input
                                    type="number"
                                    min="1990"
                                    max="2100"
                                    prop:value=move || draft.get().year
                                    on:input=move |event| draft.update(|d| d.year = event_target_value(&event))
                                />
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_stars}</span>
                                <input
                                    type="number"
                                    min="0"
                                    prop:value=move || draft.get().stars
                                    on:input=move |event| draft.update(|d| d.stars = event_target_value(&event))
                                />
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_url}</span>
                                <input
                                    type="url"
                                    prop:value=move || draft.get().url
                                    on:input=move |event| draft.update(|d| d.url = event_target_value(&event))
                                    required
                                />
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_homepage}</span>
                                <input
                                    type="url"
                                    placeholder="https://"
                                    prop:value=move || draft.get().homepage
                                    on:input=move |event| draft.update(|d| d.homepage = event_target_value(&event))
                                />
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_topics}</span>
                                <input
                                    type="text"
                                    placeholder=move || text().field_topics_hint
                                    prop:value=move || draft.get().topics
                                    on:input=move |event| draft.update(|d| d.topics = event_target_value(&event))
                                />
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_kind}</span>
                                <select
                                    prop:value=move || draft.get().kind.as_str()
                                    on:change=move |event| {
                                        let value = event_target_value(&event);
                                        draft.update(|d| d.kind = if value == "fork" { ProjectKind::Fork } else { ProjectKind::Original });
                                    }
                                >
                                    <option value="original">{move || text().kind_original}</option>
                                    <option value="fork">{move || text().kind_fork}</option>
                                </select>
                            </label>
                            <label class="field">
                                <span class="field-label">{move || text().field_source}</span>
                                <select
                                    prop:value=move || draft.get().source.as_str()
                                    on:change=move |event| {
                                        let value = event_target_value(&event);
                                        draft.update(|d| d.source = if value == "gitlab" { ProjectSource::GitLab } else { ProjectSource::GitHub });
                                    }
                                >
                                    <option value="github">{move || text().source_github}</option>
                                    <option value="gitlab">{move || text().source_gitlab}</option>
                                </select>
                            </label>
                        </div>
                    </div>

                    <div class="form-section">
                        <span class="form-section-title">{move || text().section_content}</span>
                        <label class="field">
                            <span class="field-label">{move || text().field_summary_en}</span>
                            <textarea
                                rows="3"
                                prop:value=move || draft.get().summary_en
                                on:input=move |event| draft.update(|d| d.summary_en = event_target_value(&event))
                            ></textarea>
                        </label>
                        <label class="field">
                            <span class="field-label">{move || text().field_summary_fi}</span>
                            <textarea
                                rows="3"
                                prop:value=move || draft.get().summary_fi
                                on:input=move |event| draft.update(|d| d.summary_fi = event_target_value(&event))
                            ></textarea>
                        </label>
                    </div>

                    <div class="form-section">
                        <span class="form-section-title">{move || text().section_visibility}</span>
                        <div class="form-checks">
                            <label class="check">
                                <input
                                    type="checkbox"
                                    prop:checked=move || draft.get().published
                                    on:change=move |event| draft.update(|d| d.published = event_target_checked(&event))
                                />
                                <span>{move || text().published}</span>
                            </label>
                            <label class="check">
                                <input
                                    type="checkbox"
                                    prop:checked=move || draft.get().featured
                                    on:change=move |event| draft.update(|d| d.featured = event_target_checked(&event))
                                />
                                <span>{move || text().featured}</span>
                            </label>
                        </div>
                    </div>

                    {move || local_error.get().map(|message| view! {
                        <p class="form-error" role="alert">{message}</p>
                    })}
                </div>

                <footer class="admin-modal-foot">
                    <div>
                        {(delete_action.is_some()).then(|| {
                            let action = delete_action;
                            view! {
                                <button type="button" class="btn btn-danger btn-small" on:click=move |event| {
                                    if let Some(action) = action {
                                        action(event);
                                    }
                                }>
                                    {move || text().delete}
                                </button>
                            }
                        })}
                    </div>
                    <div class="admin-modal-actions">
                        <button type="button" class="btn btn-ghost btn-small" on:click=close>
                            {move || text().cancel}
                        </button>
                        <button type="submit" class="btn btn-primary btn-small" disabled=move || ctx.busy.get()>
                            {move || if ctx.busy.get() { text().saving } else { text().save }}
                        </button>
                    </div>
                </footer>
            </form>
        </div>
    }
}

#[component]
fn SitePanel() -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());

    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        if ctx.busy.get_untracked() {
            return;
        }

        let site = ctx.site.get_untracked();
        ctx.busy.set(true);
        spawn_local(async move {
            match api::update_site(&site).await {
                Ok(saved) => {
                    ctx.site.set(saved);
                    ctx.notice.set(Some(Notice::ok(
                        admin_text(ctx.lang.0.get_untracked()).saved,
                    )));
                }
                Err(error) => report_error(ctx, error),
            }
            ctx.busy.set(false);
        });
    };

    view! {
        <form class="admin-panel site-form" on:submit=submit>
            <div class="admin-toolbar">
                <div class="admin-toolbar-title">
                    <span class="eyebrow">{move || text().tab_site}</span>
                    <strong>{move || text().site_title}</strong>
                </div>
                <button class="btn btn-primary btn-small" type="submit" disabled=move || ctx.busy.get()>
                    {move || if ctx.busy.get() { text().saving } else { text().save }}
                </button>
            </div>

            <p class="admin-panel-hint">{move || text().site_subtitle}</p>

            <div class="form-section">
                <span class="form-section-title">{move || text().identity_section}</span>
                <div class="form-grid two">
                    <label class="field">
                        <span class="field-label">{move || text().field_display_name}</span>
                        <input type="text" prop:value=move || ctx.site.get().display_name
                            on:input=move |event| ctx.site.update(|s| s.display_name = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || text().field_handle}</span>
                        <input type="text" prop:value=move || ctx.site.get().handle
                            on:input=move |event| ctx.site.update(|s| s.handle = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || text().field_github}</span>
                        <input type="url" prop:value=move || ctx.site.get().github_url
                            on:input=move |event| ctx.site.update(|s| s.github_url = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || text().field_gitlab}</span>
                        <input type="url" prop:value=move || ctx.site.get().gitlab_url
                            on:input=move |event| ctx.site.update(|s| s.gitlab_url = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || text().field_repos}</span>
                        <input type="number" min="0" prop:value=move || ctx.site.get().public_repos.to_string()
                            on:input=move |event| ctx.site.update(|s| s.public_repos = event_target_value(&event).parse().unwrap_or(0))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || text().field_since}</span>
                        <input type="number" min="1990" max="2100" prop:value=move || ctx.site.get().since_year.to_string()
                            on:input=move |event| ctx.site.update(|s| s.since_year = event_target_value(&event).parse().unwrap_or(s.since_year))/>
                    </label>
                </div>
            </div>

            <div class="form-section">
                <span class="form-section-title">{move || text().hero_section}</span>
                <div class="form-grid two">
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_role)}</span>
                        <input type="text" prop:value=move || ctx.site.get().role.en
                            on:input=move |event| ctx.site.update(|s| s.role.en = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_role)}</span>
                        <input type="text" prop:value=move || ctx.site.get().role.fi
                            on:input=move |event| ctx.site.update(|s| s.role.fi = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_headline)}</span>
                        <textarea rows="2" prop:value=move || ctx.site.get().headline.en
                            on:input=move |event| ctx.site.update(|s| s.headline.en = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_headline)}</span>
                        <textarea rows="2" prop:value=move || ctx.site.get().headline.fi
                            on:input=move |event| ctx.site.update(|s| s.headline.fi = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_intro)}</span>
                        <textarea rows="4" prop:value=move || ctx.site.get().intro.en
                            on:input=move |event| ctx.site.update(|s| s.intro.en = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_intro)}</span>
                        <textarea rows="4" prop:value=move || ctx.site.get().intro.fi
                            on:input=move |event| ctx.site.update(|s| s.intro.fi = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_availability)}</span>
                        <input type="text" prop:value=move || ctx.site.get().availability.en
                            on:input=move |event| ctx.site.update(|s| s.availability.en = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_availability)}</span>
                        <input type="text" prop:value=move || ctx.site.get().availability.fi
                            on:input=move |event| ctx.site.update(|s| s.availability.fi = event_target_value(&event))/>
                    </label>
                </div>
            </div>

            <div class="form-section">
                <span class="form-section-title">{move || text().about_section}</span>
                <div class="form-grid two">
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_about)}</span>
                        <textarea rows="8" prop:value=move || ctx.site.get().about.en
                            on:input=move |event| ctx.site.update(|s| s.about.en = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_about)}</span>
                        <textarea rows="8" prop:value=move || ctx.site.get().about.fi
                            on:input=move |event| ctx.site.update(|s| s.about.fi = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_now)}</span>
                        <textarea rows="2" prop:value=move || ctx.site.get().now.en
                            on:input=move |event| ctx.site.update(|s| s.now.en = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_now)}</span>
                        <textarea rows="2" prop:value=move || ctx.site.get().now.fi
                            on:input=move |event| ctx.site.update(|s| s.now.fi = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_contact)}</span>
                        <textarea rows="2" prop:value=move || ctx.site.get().contact.en
                            on:input=move |event| ctx.site.update(|s| s.contact.en = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_contact)}</span>
                        <textarea rows="2" prop:value=move || ctx.site.get().contact.fi
                            on:input=move |event| ctx.site.update(|s| s.contact.fi = event_target_value(&event))></textarea>
                    </label>
                </div>
            </div>

            <div class="form-section">
                <span class="form-section-title">{move || text().meta_section}</span>
                <div class="form-grid two">
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_meta_title)}</span>
                        <input type="text" prop:value=move || ctx.site.get().meta_title.en
                            on:input=move |event| ctx.site.update(|s| s.meta_title.en = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_meta_title)}</span>
                        <input type="text" prop:value=move || ctx.site.get().meta_title.fi
                            on:input=move |event| ctx.site.update(|s| s.meta_title.fi = event_target_value(&event))/>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (EN)", text().field_meta_description)}</span>
                        <textarea rows="3" prop:value=move || ctx.site.get().meta_description.en
                            on:input=move |event| ctx.site.update(|s| s.meta_description.en = event_target_value(&event))></textarea>
                    </label>
                    <label class="field">
                        <span class="field-label">{move || format!("{} (FI)", text().field_meta_description)}</span>
                        <textarea rows="3" prop:value=move || ctx.site.get().meta_description.fi
                            on:input=move |event| ctx.site.update(|s| s.meta_description.fi = event_target_value(&event))></textarea>
                    </label>
                </div>
            </div>
        </form>
    }
}

#[component]
fn AccountPanel() -> impl IntoView {
    let ctx = admin_ctx();
    let lang = use_lang();
    let text = move || admin_text(lang.0.get());

    let current = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());
    let confirm = RwSignal::new(String::new());
    let local_error = RwSignal::new(None::<String>);

    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        local_error.set(None);

        if new_password.get_untracked() != confirm.get_untracked() {
            local_error.set(Some(
                admin_text(ctx.lang.0.get_untracked())
                    .password_mismatch
                    .into(),
            ));
            return;
        }
        if new_password.get_untracked().chars().count() < 12 {
            local_error.set(Some(
                admin_text(ctx.lang.0.get_untracked()).password_rule.into(),
            ));
            return;
        }

        let current_value = current.get_untracked();
        let new_value = new_password.get_untracked();
        ctx.busy.set(true);

        spawn_local(async move {
            match api::change_password(&current_value, &new_value).await {
                Ok(user) => {
                    ctx.user.set(Some(user));
                    current.set(String::new());
                    new_password.set(String::new());
                    confirm.set(String::new());
                    ctx.notice.set(Some(Notice::ok(
                        admin_text(ctx.lang.0.get_untracked()).password_updated,
                    )));
                }
                Err(error) => report_error(ctx, error),
            }
            ctx.busy.set(false);
        });
    };

    view! {
        <form class="admin-panel account-form" on:submit=submit>
            <div class="admin-toolbar">
                <div class="admin-toolbar-title">
                    <span class="eyebrow">{move || text().tab_account}</span>
                    <strong>{move || text().account_title}</strong>
                </div>
            </div>
            <p class="admin-panel-hint">{move || text().account_subtitle}</p>

            <div class="account-card">
                <label class="field">
                    <span class="field-label">{move || text().current_password}</span>
                    <input
                        type="password"
                        name="current_password"
                        autocomplete="current-password"
                        prop:value=move || current.get()
                        on:input=move |event| current.set(event_target_value(&event))
                        required
                    />
                </label>
                <label class="field">
                    <span class="field-label">{move || text().new_password}</span>
                    <input
                        type="password"
                        name="new_password"
                        autocomplete="new-password"
                        prop:value=move || new_password.get()
                        on:input=move |event| new_password.set(event_target_value(&event))
                        required
                    />
                    <span class="field-hint">{move || text().password_rule}</span>
                </label>
                <label class="field">
                    <span class="field-label">{move || text().confirm_password}</span>
                    <input
                        type="password"
                        name="confirm_password"
                        autocomplete="new-password"
                        prop:value=move || confirm.get()
                        on:input=move |event| confirm.set(event_target_value(&event))
                        required
                    />
                </label>
                {move || local_error.get().map(|message| view! {
                    <p class="form-error" role="alert">{message}</p>
                })}
                <button class="btn btn-primary" type="submit" disabled=move || ctx.busy.get()>
                    {move || if ctx.busy.get() { text().saving } else { text().update_password }}
                </button>
            </div>
        </form>
    }
}
