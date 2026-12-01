use leptos::prelude::*;
use portfolio_shared::{Project, ProjectKind, ProjectSource};

use crate::i18n::{ui, use_lang};
use crate::state::{use_projects, use_site};
use crate::ui::{language_color, Brand, LangSwitch};

const LANGUAGE_ORDER: &[&str] = &[
    "Rust",
    "Go",
    "Nim",
    "TypeScript",
    "JavaScript",
    "Java",
    "TeX",
    "CSS",
    "Other",
];

fn collect_languages(projects: &[Project]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();

    for language in LANGUAGE_ORDER {
        if projects
            .iter()
            .any(|project| project.language.as_str() == *language)
        {
            out.push((*language).to_string());
        }
    }

    let mut extras: Vec<String> = projects
        .iter()
        .map(|project| project.language.clone())
        .filter(|language| !out.contains(language))
        .collect();
    extras.sort();
    extras.dedup();
    out.extend(extras);
    out
}

#[component]
pub fn HomePage() -> impl IntoView {
    let lang = use_lang();
    let text = move || ui(lang.0.get());

    view! {
        <div class="site-shell">
            <a class="skip-link" href="#main-content">{move || text().skip_to_content}</a>
            <SiteHeader/>
            <main id="main-content">
                <Hero/>
                <LanguageMarquee/>
                <SelectedWork/>
                <Archive/>
                <About/>
                <Toolbox/>
                <Contact/>
            </main>
            <SiteFooter/>
        </div>
    }
}

#[component]
fn SiteHeader() -> impl IntoView {
    let lang = use_lang();
    let text = move || ui(lang.0.get());
    let menu_open = RwSignal::new(false);

    view! {
        <header class="site-header">
            <div class="container header-inner">
                <Brand/>
                <nav class="desktop-nav" aria-label=move || text().nav_primary>
                    <a href="#work">{move || text().nav_work}</a>
                    <a href="#about">{move || text().nav_about}</a>
                    <a href="#stack">{move || text().nav_stack}</a>
                    <a href="#contact">{move || text().nav_contact}</a>
                </nav>
                <div class="header-end">
                    <LangSwitch/>
                    <button
                        class=move || if menu_open.get() { "menu-toggle is-open" } else { "menu-toggle" }
                        type="button"
                        aria-expanded=move || if menu_open.get() { "true" } else { "false" }
                        aria-controls="mobile-nav"
                        aria-label=move || if menu_open.get() { text().menu_close } else { text().menu_open }
                        on:click=move |_| menu_open.update(|open| *open = !*open)
                    >
                        <span></span>
                        <span></span>
                    </button>
                </div>
            </div>
            <nav
                id="mobile-nav"
                class=move || if menu_open.get() { "mobile-nav is-open" } else { "mobile-nav" }
                aria-label=move || text().nav_primary
            >
                <a href="#work" on:click=move |_| menu_open.set(false)>{move || text().nav_work}</a>
                <a href="#about" on:click=move |_| menu_open.set(false)>{move || text().nav_about}</a>
                <a href="#stack" on:click=move |_| menu_open.set(false)>{move || text().nav_stack}</a>
                <a href="#contact" on:click=move |_| menu_open.set(false)>{move || text().nav_contact}</a>
            </nav>
        </header>
    }
}

#[component]
fn Hero() -> impl IntoView {
    let lang = use_lang();
    let site = use_site();
    let projects = use_projects();
    let text = move || ui(lang.0.get());
    let code = move || lang.0.get().code();

    let lines = move || {
        let headline = site.0.get().headline.get(code()).to_string();
        headline
            .split('\n')
            .enumerate()
            .map(|(index, line)| {
                let class = if index == 0 {
                    "hero-line"
                } else {
                    "hero-line is-outline"
                };
                view! { <span class=class>{line.to_string()}</span> }
            })
            .collect_view()
    };

    let language_count = move || collect_languages(&projects.0.get()).len();
    let project_count = move || projects.0.get().len();

    view! {
        <section class="hero" id="top">
            <div class="hero-grid-bg" aria-hidden="true"></div>
            <div class="hero-orb" aria-hidden="true"></div>
            <div class="container hero-layout">
                <div class="hero-copy">
                    <div class="eyebrow hero-eyebrow">
                        <span class="status-dot"></span>
                        <span>{move || site.0.get().role.get(code()).to_string()}</span>
                    </div>
                    <h1 class="hero-title">{lines}</h1>
                    <p class="hero-intro">{move || site.0.get().intro.get(code()).to_string()}</p>
                    <div class="hero-actions">
                        <a class="btn btn-primary" href="#work">
                            {move || text().hero_cta_work}
                            <span class="btn-arrow" aria-hidden="true">"↓"</span>
                        </a>
                        <a
                            class="btn btn-ghost"
                            href=move || site.0.get().github_url.clone()
                            target="_blank"
                            rel="noreferrer"
                        >
                            {move || text().hero_cta_github}
                            <span class="btn-arrow" aria-hidden="true">"↗"</span>
                        </a>
                    </div>
                    <div class="hero-stats">
                        <div class="stat">
                            <span class="stat-value">{move || site.0.get().public_repos.to_string()}</span>
                            <span class="stat-label">{move || text().stats_repos}</span>
                        </div>
                        <div class="stat">
                            <span class="stat-value">{move || language_count().to_string()}</span>
                            <span class="stat-label">{move || text().stats_languages}</span>
                        </div>
                        <div class="stat">
                            <span class="stat-value">{move || project_count().to_string()}</span>
                            <span class="stat-label">{move || text().stats_projects}</span>
                        </div>
                        <div class="stat">
                            <span class="stat-value">{move || site.0.get().since_year.to_string()}</span>
                            <span class="stat-label">{move || text().stats_since}</span>
                        </div>
                    </div>
                </div>
                <aside class="hero-side">
                    <Terminal/>
                    <div class="hero-availability">
                        <span class="pulse-dot"></span>
                        <span>{move || site.0.get().availability.get(code()).to_string()}</span>
                    </div>
                </aside>
            </div>
            <a class="scroll-cue" href="#work">
                <span>{move || text().hero_scroll}</span>
                <span class="scroll-line" aria-hidden="true"></span>
            </a>
        </section>
    }
}

#[component]
fn Terminal() -> impl IntoView {
    let lang = use_lang();
    let site = use_site();
    let projects = use_projects();
    let text = move || ui(lang.0.get());
    let code = move || lang.0.get().code();

    let stack_line = move || {
        collect_languages(&projects.0.get())
            .into_iter()
            .take(5)
            .map(|language| language.to_lowercase())
            .collect::<Vec<_>>()
            .join(" · ")
    };

    view! {
        <div class="terminal">
            <div class="terminal-bar">
                <span class="terminal-dots" aria-hidden="true">
                    <i></i>
                    <i></i>
                    <i></i>
                </span>
                <span class="terminal-title">{move || text().terminal_title}</span>
                <span class="terminal-badge">"zsh"</span>
            </div>
            <div class="terminal-body">
                <div class="term-row">
                    <span class="term-prompt">"$"</span>
                    <span class="term-cmd">{move || text().terminal_whoami}</span>
                </div>
                <div class="term-out term-identity">{move || site.0.get().handle.clone()}</div>

                <div class="term-row">
                    <span class="term-prompt">"$"</span>
                    <span class="term-cmd">{move || text().terminal_stack}</span>
                </div>
                <div class="term-out term-langs">{move || stack_line()}</div>

                <div class="term-row">
                    <span class="term-prompt">"$"</span>
                    <span class="term-cmd">{move || text().terminal_now}</span>
                </div>
                <div class="term-out">{move || site.0.get().now.get(code()).to_string()}</div>

                <div class="term-row">
                    <span class="term-prompt">"$"</span>
                    <span class="term-cmd">{move || text().terminal_status}</span>
                </div>
                <div class="term-out term-status">
                    <span class="status-dot"></span>
                    <span>{move || text().terminal_online}</span>
                </div>

                <div class="term-row term-cursor-row">
                    <span class="term-prompt">"$"</span>
                    <span class="term-cursor" aria-hidden="true"></span>
                </div>
            </div>
        </div>
    }
}

#[component]
fn LanguageMarquee() -> impl IntoView {
    let lang = use_lang();
    let projects = use_projects();
    let text = move || ui(lang.0.get());

    let group = move || -> AnyView {
        let languages = collect_languages(&projects.0.get());
        if languages.is_empty() {
            return view! { <span></span> }.into_any();
        }

        let mut items = Vec::new();
        for language in languages {
            let color = language_color(&language);
            items.push(view! {
                <span class="marquee-item">
                    <span class="lang-dot" style=format!("background:{color}")></span>
                    <span>{language}</span>
                </span>
            });
        }
        items.collect_view().into_any()
    };

    view! {
        <section class="marquee-section" aria-label=move || text().marquee_label>
            <div class="container marquee-head">
                <span class="eyebrow">{move || text().marquee_label}</span>
            </div>
            <div class="marquee" aria-hidden="true">
                <div class="marquee-track">
                    <div class="marquee-group">{group()}</div>
                    <div class="marquee-group">{group()}</div>
                </div>
            </div>
        </section>
    }
}

#[component]
fn SelectedWork() -> impl IntoView {
    let lang = use_lang();
    let projects = use_projects();
    let text = move || ui(lang.0.get());

    let featured = move || {
        projects
            .0
            .get()
            .into_iter()
            .filter(|project| project.featured)
            .collect::<Vec<_>>()
    };

    view! {
        <section class="section" id="work">
            <div class="container">
                <div class="section-head reveal">
                    <div class="section-head-main">
                        <span class="eyebrow">{move || text().selected_eyebrow}</span>
                        <h2>{move || text().selected_title}</h2>
                    </div>
                    <div class="section-head-side">
                        <p>{move || text().selected_desc}</p>
                        <a class="text-link" href="#archive">
                            {move || text().selected_all}
                            <span aria-hidden="true">"↓"</span>
                        </a>
                    </div>
                </div>

                {move || {
                    let items = featured();
                    if items.is_empty() {
                        return view! { <div class="empty-panel">"—"</div> }.into_any();
                    }

                    view! {
                        <div class="featured-grid">
                            {items
                                .into_iter()
                                .enumerate()
                                .map(|(index, project)| {
                                    view! { <FeaturedCard project=project index=index/> }
                                })
                                .collect_view()}
                        </div>
                    }
                    .into_any()
                }}
            </div>
        </section>
    }
}

#[component]
fn FeaturedCard(project: Project, index: usize) -> impl IntoView {
    let lang = use_lang();
    let text = move || ui(lang.0.get());
    let code = move || lang.0.get().code();

    let url = project.url.clone();
    let name = project.name.clone();
    let language = project.language.clone();
    let summary = project.summary.clone();
    let color = language_color(&language);
    let year = project.year;
    let stars = project.stars;
    let fork = project.kind == ProjectKind::Fork;
    let source = project.source;
    let source_class = if source == ProjectSource::GitLab {
        "source-tag is-gitlab"
    } else {
        "source-tag"
    };
    let topics = project
        .topics
        .iter()
        .take(4)
        .cloned()
        .map(|topic| view! { <span class="topic">"#" {topic}</span> })
        .collect_view();
    let class = format!("featured-card span-{}", index % 4);

    view! {
        <a class=class href=url target="_blank" rel="noreferrer">
            <div class="featured-top">
                <span class="featured-index">{format!("{:02}", index + 1)}</span>
                <span class="featured-meta">
                    <span class="lang-dot" style=format!("background:{color}")></span>
                    <span>{language.clone()}</span>
                    <span class="meta-sep">"·"</span>
                    <span>{year}</span>
                    <span class=source_class>{source.label()}</span>
                    {fork.then(|| view! {
                        <span class="badge badge-fork">{move || text().project_fork}</span>
                    })}
                </span>
            </div>
            <h3>{name}</h3>
            <p class="featured-summary">{move || summary.get(code()).to_string()}</p>
            <div class="topic-row">{topics}</div>
            <div class="featured-foot">
                <span class="stars">
                    {(stars > 0).then(|| view! { "★ " {stars} })}
                </span>
                <span class="card-cta">
                    {move || text().project_repo}
                    <span aria-hidden="true">"↗"</span>
                </span>
            </div>
        </a>
    }
}

#[component]
fn Archive() -> impl IntoView {
    let lang = use_lang();
    let projects = use_projects();
    let text = move || ui(lang.0.get());
    let active = RwSignal::new("all".to_string());
    let active_source = RwSignal::new("all".to_string());

    let languages = move || {
        let items = projects.0.get();
        collect_languages(&items)
            .into_iter()
            .map(|language| {
                let count = items
                    .iter()
                    .filter(|project| project.language.as_str() == language.as_str())
                    .count();
                (language, count)
            })
            .collect::<Vec<_>>()
    };

    let filtered = move || {
        let selected = active.get();
        let selected_source = active_source.get();
        projects
            .0
            .get()
            .into_iter()
            .filter(|project| selected == "all" || project.language == selected)
            .filter(|project| {
                selected_source == "all" || project.source.as_str() == selected_source
            })
            .collect::<Vec<_>>()
    };

    let source_counts = move || {
        let items = projects.0.get();
        let github = items
            .iter()
            .filter(|project| project.source == ProjectSource::GitHub)
            .count();
        let gitlab = items
            .iter()
            .filter(|project| project.source == ProjectSource::GitLab)
            .count();
        (github, gitlab)
    };

    view! {
        <section class="section archive-section" id="archive">
            <div class="container">
                <div class="section-head reveal">
                    <div class="section-head-main">
                        <span class="eyebrow">{move || text().archive_eyebrow}</span>
                        <h2>{move || text().archive_title}</h2>
                    </div>
                    <div class="section-head-side">
                        <p>{move || text().archive_desc}</p>
                    </div>
                </div>

                <div class="filter-stack">
                    <div class="filter-row">
                        <span class="filter-label">{move || text().archive_source_label}</span>
                        <div class="filter-bar" role="group" aria-label=move || text().archive_source_label>
                            <button
                                type="button"
                                class=move || if active_source.get() == "all" { "filter-chip is-active" } else { "filter-chip" }
                                aria-pressed=move || if active_source.get() == "all" { "true" } else { "false" }
                                on:click=move |_| active_source.set("all".to_string())
                            >
                                {move || text().archive_all}
                                <span class="chip-count">{move || projects.0.get().len()}</span>
                            </button>
                            <button
                                type="button"
                                class=move || if active_source.get() == "github" { "filter-chip is-active" } else { "filter-chip" }
                                aria-pressed=move || if active_source.get() == "github" { "true" } else { "false" }
                                on:click=move |_| active_source.set("github".to_string())
                            >
                                <span class="source-dot is-github"></span>
                                {move || text().source_github}
                                <span class="chip-count">{move || source_counts().0}</span>
                            </button>
                            <button
                                type="button"
                                class=move || if active_source.get() == "gitlab" { "filter-chip is-active" } else { "filter-chip" }
                                aria-pressed=move || if active_source.get() == "gitlab" { "true" } else { "false" }
                                on:click=move |_| active_source.set("gitlab".to_string())
                            >
                                <span class="source-dot is-gitlab"></span>
                                {move || text().source_gitlab}
                                <span class="chip-count">{move || source_counts().1}</span>
                            </button>
                        </div>
                    </div>

                    <div class="filter-row">
                        <span class="filter-label">{move || text().archive_filter_label}</span>
                        <div class="filter-bar" role="group" aria-label=move || text().archive_filter_label>
                            <button
                                type="button"
                                class=move || if active.get() == "all" { "filter-chip is-active" } else { "filter-chip" }
                                aria-pressed=move || if active.get() == "all" { "true" } else { "false" }
                                on:click=move |_| active.set("all".to_string())
                            >
                                {move || text().archive_all}
                                <span class="chip-count">{move || projects.0.get().len()}</span>
                            </button>

                            {move || {
                                languages()
                                    .into_iter()
                                    .map(|(language, count)| {
                                        let color = language_color(&language);
                                        let click_value = language.clone();
                                        let class_value = language.clone();
                                        let aria_value = language.clone();
                                        view! {
                                            <button
                                                type="button"
                                                class=move || if active.get() == class_value { "filter-chip is-active" } else { "filter-chip" }
                                                aria-pressed=move || if active.get() == aria_value { "true" } else { "false" }
                                                on:click=move |_| active.set(click_value.clone())
                                            >
                                                <span class="lang-dot" style=format!("background:{color}")></span>
                                                {language.clone()}
                                                <span class="chip-count">{count}</span>
                                            </button>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </div>
                    </div>
                </div>

                {move || {
                    let items = filtered();
                    if items.is_empty() {
                        return view! { <p class="archive-empty">{move || text().archive_empty}</p> }.into_any();
                    }

                    view! {
                        <div class="archive-list">
                            {items
                                .into_iter()
                                .enumerate()
                                .map(|(index, project)| {
                                    view! { <ArchiveRow project=project index=index/> }
                                })
                                .collect_view()}
                        </div>
                    }
                    .into_any()
                }}
            </div>
        </section>
    }
}

#[component]
fn ArchiveRow(project: Project, index: usize) -> impl IntoView {
    let lang = use_lang();
    let text = move || ui(lang.0.get());
    let code = move || lang.0.get().code();

    let url = project.url.clone();
    let name = project.name.clone();
    let language = project.language.clone();
    let summary = project.summary.clone();
    let color = language_color(&language);
    let year = project.year;
    let stars = project.stars;
    let fork = project.kind == ProjectKind::Fork;
    let source = project.source;
    let source_class = if source == ProjectSource::GitLab {
        "source-tag is-gitlab"
    } else {
        "source-tag"
    };

    view! {
        <a class="archive-row" href=url target="_blank" rel="noreferrer">
            <span class="archive-index">{format!("{:02}", index + 1)}</span>
            <span class="archive-main">
                <span class="archive-title">
                    {name}
                    {fork.then(|| view! {
                        <span class="badge badge-fork">{move || text().project_fork}</span>
                    })}
                </span>
                <span class="archive-desc">{move || summary.get(code()).to_string()}</span>
            </span>
            <span class="archive-meta">
                <span class="archive-lang">
                    <span class="lang-dot" style=format!("background:{color}")></span>
                    {language.clone()}
                </span>
                <span class="archive-year">{year}</span>
                <span class=source_class>{source.label()}</span>
                {(stars > 0).then(|| view! {
                    <span class="archive-stars">"★ " {stars}</span>
                })}
            </span>
            <span class="archive-arrow" aria-hidden="true">"↗"</span>
        </a>
    }
}

#[component]
fn About() -> impl IntoView {
    let lang = use_lang();
    let site = use_site();
    let text = move || ui(lang.0.get());
    let code = move || lang.0.get().code();

    let paragraphs = move || {
        let about = site.0.get().about.get(code()).to_string();
        about
            .split("\n\n")
            .filter(|paragraph| !paragraph.trim().is_empty())
            .map(|paragraph| view! { <p>{paragraph.trim().to_string()}</p> })
            .collect_view()
    };

    view! {
        <section class="section about-section" id="about">
            <div class="container">
                <div class="section-head reveal">
                    <div class="section-head-main">
                        <span class="eyebrow">{move || text().about_eyebrow}</span>
                        <h2>{move || text().about_title}</h2>
                    </div>
                </div>

                <div class="about-grid">
                    <div class="about-portrait reveal">
                        <div class="portrait-card">
                            <span class="corner corner-tl" aria-hidden="true"></span>
                            <span class="corner corner-tr" aria-hidden="true"></span>
                            <span class="corner corner-bl" aria-hidden="true"></span>
                            <span class="corner corner-br" aria-hidden="true"></span>
                            <div class="portrait-frame">
                                <img
                                    src="/assets/img/avatar.png"
                                    alt=move || format!("{} avatar", site.0.get().handle)
                                    width="420"
                                    height="420"
                                />
                            </div>
                            <div class="portrait-meta">
                                <span class="mono">{move || site.0.get().handle.clone()}</span>
                                <span>
                                    {move || text().about_since}
                                    " "
                                    {move || site.0.get().since_year.to_string()}
                                </span>
                            </div>
                        </div>
                        <div class="availability-row">
                            <span class="pulse-dot"></span>
                            <span>{move || site.0.get().availability.get(code()).to_string()}</span>
                        </div>
                    </div>

                    <div class="about-copy reveal">
                        <div class="about-text">{paragraphs}</div>
                        <div class="now-card">
                            <div class="now-head">
                                <span class="eyebrow">
                                    <span class="status-dot"></span>
                                    {move || text().about_now}
                                </span>
                                <span class="mono now-tag">"/now"</span>
                            </div>
                            <p>{move || site.0.get().now.get(code()).to_string()}</p>
                        </div>
                    </div>
                </div>
            </div>
        </section>
    }
}

#[component]
fn Toolbox() -> impl IntoView {
    let lang = use_lang();
    let text = move || ui(lang.0.get());

    const LANGUAGES: &[&str] = &[
        "Rust",
        "Go",
        "Nim",
        "TypeScript",
        "JavaScript",
        "Java",
        "TeX",
        "SQL",
    ];
    const SYSTEMS: &[&str] = &[
        "Axum", "Leptos", "Tokio", "Tauri", "React", "Astro", "SQLite", "Fabric",
    ];
    const TOOLS: &[&str] = &[
        "Linux", "Wayland", "Git", "Cargo", "Trunk", "XeLaTeX", "SymPy", "FFI",
    ];

    view! {
        <section class="section stack-section" id="stack">
            <div class="container">
                <div class="section-head reveal">
                    <div class="section-head-main">
                        <span class="eyebrow">{move || text().stack_eyebrow}</span>
                        <h2>{move || text().stack_title}</h2>
                    </div>
                    <div class="section-head-side">
                        <p>{move || text().stack_desc}</p>
                    </div>
                </div>

                <div class="stack-grid">
                    <div class="stack-group reveal">
                        <div class="stack-head">
                            <span class="stack-index">"01"</span>
                            <h3>{move || text().stack_langs}</h3>
                        </div>
                        <div class="pill-row">
                            {LANGUAGES
                                .iter()
                                .map(|language| {
                                    let color = language_color(language);
                                    view! {
                                        <span class="pill pill-lang">
                                            <span class="lang-dot" style=format!("background:{color}")></span>
                                            {*language}
                                        </span>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>

                    <div class="stack-group reveal">
                        <div class="stack-head">
                            <span class="stack-index">"02"</span>
                            <h3>{move || text().stack_systems}</h3>
                        </div>
                        <div class="pill-row">
                            {SYSTEMS
                                .iter()
                                .map(|item| view! { <span class="pill">{*item}</span> })
                                .collect_view()}
                        </div>
                    </div>

                    <div class="stack-group reveal">
                        <div class="stack-head">
                            <span class="stack-index">"03"</span>
                            <h3>{move || text().stack_tools}</h3>
                        </div>
                        <div class="pill-row">
                            {TOOLS
                                .iter()
                                .map(|item| view! { <span class="pill">{*item}</span> })
                                .collect_view()}
                        </div>
                    </div>
                </div>
            </div>
        </section>
    }
}

#[component]
fn Contact() -> impl IntoView {
    let lang = use_lang();
    let site = use_site();
    let text = move || ui(lang.0.get());
    let code = move || lang.0.get().code();

    view! {
        <section class="section contact-section" id="contact">
            <div class="container">
                <div class="contact-panel reveal">
                    <div class="contact-glow" aria-hidden="true"></div>
                    <span class="eyebrow">{move || text().contact_eyebrow}</span>
                    <h2>{move || site.0.get().contact.get(code()).to_string()}</h2>
                    <div class="contact-actions">
                        <a
                            class="btn btn-primary"
                            href=move || site.0.get().github_url.clone()
                            target="_blank"
                            rel="noreferrer"
                        >
                            {move || text().contact_github}
                            <span class="btn-arrow" aria-hidden="true">"↗"</span>
                        </a>
                        <a
                            class="btn btn-ghost"
                            href=move || site.0.get().gitlab_url.clone()
                            target="_blank"
                            rel="noreferrer"
                        >
                            {move || text().contact_gitlab}
                            <span class="btn-arrow" aria-hidden="true">"↗"</span>
                        </a>
                        <a class="btn btn-ghost" href="#work">
                            {move || text().contact_work}
                            <span class="btn-arrow" aria-hidden="true">"↑"</span>
                        </a>
                    </div>
                    <div class="contact-meta">
                        <span class="mono">{move || site.0.get().handle.clone()}</span>
                        <span class="contact-sep" aria-hidden="true">"·"</span>
                        <span class="status-dot"></span>
                        <span>{move || site.0.get().availability.get(code()).to_string()}</span>
                    </div>
                </div>
            </div>
        </section>
    }
}

#[component]
fn SiteFooter() -> impl IntoView {
    let lang = use_lang();
    let site = use_site();
    let text = move || ui(lang.0.get());

    view! {
        <footer class="site-footer">
            <div class="container footer-top">
                <Brand/>
                <nav class="footer-nav" aria-label=move || text().nav_footer>
                    <a href="#work">{move || text().nav_work}</a>
                    <a href="#about">{move || text().nav_about}</a>
                    <a href="#stack">{move || text().nav_stack}</a>
                    <a href="#contact">{move || text().nav_contact}</a>
                </nav>
            </div>
            <div class="container footer-bottom">
                <p>{move || format!("© {}", site.0.get().handle)}</p>
                <p>{move || text().footer_built}</p>
                <p>{move || text().footer_privacy}</p>
                <div class="footer-links">
                    <a
                        href=move || site.0.get().github_url.clone()
                        target="_blank"
                        rel="noreferrer"
                    >
                        {move || text().footer_source}
                        <span aria-hidden="true">"↗"</span>
                    </a>
                    <a
                        href=move || site.0.get().gitlab_url.clone()
                        target="_blank"
                        rel="noreferrer"
                    >
                        {move || text().footer_gitlab}
                        <span aria-hidden="true">"↗"</span>
                    </a>
                    <a href="/admin">{move || text().footer_admin}</a>
                    <LangSwitch/>
                </div>
            </div>
        </footer>
    }
}
