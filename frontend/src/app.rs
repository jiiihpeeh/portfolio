use leptos::prelude::*;

use crate::admin::AdminPage;
use crate::bootstrap::{Bootstrap, Page};
use crate::home::HomePage;
#[cfg(feature = "hydrate")]
use crate::i18n;
use crate::i18n::LangCtx;
use crate::state::{ProjectsCtx, SiteCtx};
use crate::ui::{Brand, LangSwitch};

#[component]
pub fn App(bootstrap: Bootstrap) -> impl IntoView {
    let Bootstrap {
        page,
        lang: initial_lang,
        site: initial_site,
        projects: initial_projects,
        admin_user,
    } = bootstrap;

    let lang = RwSignal::new(initial_lang);
    let site = RwSignal::new(initial_site);
    let projects = RwSignal::new(initial_projects);

    provide_context(LangCtx(lang));
    provide_context(SiteCtx(site));
    provide_context(ProjectsCtx(projects));

    #[cfg(feature = "hydrate")]
    {
        Effect::new(move |_| {
            let current = lang.get();
            let content = site.get();
            i18n::apply_document(current, &content);
            i18n::persist_lang(current);
            i18n::sync_url(current);
        });
    }

    match page {
        Page::Home => view! { <HomePage/> }.into_any(),
        Page::Admin => view! { <AdminPage initial_user=admin_user/> }.into_any(),
        Page::NotFound => view! { <NotFoundPage/> }.into_any(),
    }
}

#[component]
fn NotFoundPage() -> impl IntoView {
    let lang = crate::i18n::use_lang();
    let text = move || crate::i18n::ui(lang.0.get());

    view! {
        <div class="notfound-shell">
            <a class="skip-link" href="#main-content">{move || text().skip_to_content}</a>
            <header class="notfound-header">
                <Brand/>
                <LangSwitch/>
            </header>
            <main class="notfound-main" id="main-content">
                <div class="notfound-card">
                    <span class="eyebrow">"// 404"</span>
                    <h1>{move || text().notfound_title}</h1>
                    <p>{move || text().notfound_desc}</p>
                    <a class="btn btn-primary" href="/">
                        {move || text().notfound_back}
                        <span class="btn-arrow" aria-hidden="true">"→"</span>
                    </a>
                </div>
            </main>
        </div>
    }
}
