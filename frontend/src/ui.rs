use leptos::prelude::*;

use crate::i18n::{ui, use_lang, Lang};
use crate::state::use_site;

#[component]
pub fn Brand() -> impl IntoView {
    let site = use_site();

    view! {
        <a class="brand" href="/" aria-label=move || site.0.get().display_name.clone()>
            <span class="brand-mark" aria-hidden="true">"j"</span>
            <span class="brand-name">{move || site.0.get().display_name.clone()}</span>
        </a>
    }
}

#[component]
pub fn LangSwitch() -> impl IntoView {
    let lang = use_lang();
    let text = move || ui(lang.0.get());

    view! {
        <div class="lang-switch" role="group" aria-label=move || text().lang_switch>
            <button
                type="button"
                class:active=move || lang.0.get() == Lang::Fi
                aria-pressed=move || if lang.0.get() == Lang::Fi { "true" } else { "false" }
                on:click=move |_| lang.0.set(Lang::Fi)
            >
                "FI"
            </button>
            <button
                type="button"
                class:active=move || lang.0.get() == Lang::En
                aria-pressed=move || if lang.0.get() == Lang::En { "true" } else { "false" }
                on:click=move |_| lang.0.set(Lang::En)
            >
                "EN"
            </button>
        </div>
    }
}

pub fn language_color(language: &str) -> &'static str {
    match language.to_ascii_lowercase().as_str() {
        "rust" => "#f6a97a",
        "go" => "#4fd1e0",
        "nim" => "#ffd54a",
        "typescript" => "#6ea8fe",
        "javascript" => "#f3e37a",
        "java" => "#f2a05a",
        "tex" => "#8fd18a",
        "css" => "#c3a6ff",
        "sql" => "#b8a1f5",
        _ => "#a6adba",
    }
}
