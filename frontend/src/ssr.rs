use leptos::prelude::*;

use crate::app::App;
use crate::bootstrap::{Bootstrap, Page};
use crate::i18n::{admin_text, ui, Lang};

pub struct RenderOptions {
    pub bootstrap: Bootstrap,
    pub css_href: String,
    pub hydration_script: String,
}

/// Render a complete SSR document. The same bootstrap payload is embedded in
/// the head and reused by the hydration entry point.
pub fn render_page(options: RenderOptions) -> String {
    let bootstrap = options.bootstrap;
    let lang = bootstrap.lang;
    let page = bootstrap.page;
    let site = bootstrap.site.clone();

    let (title, description, robots) = match page {
        Page::Home => (
            site.meta_title.get(lang.code()).to_string(),
            site.meta_description.get(lang.code()).to_string(),
            "index,follow",
        ),
        Page::Admin => (
            format!(
                "{} — {}",
                admin_text(lang).dashboard_title,
                site.display_name
            ),
            admin_text(lang).dashboard_subtitle.to_string(),
            "noindex,nofollow",
        ),
        Page::NotFound => (
            format!("404 — {}", site.display_name),
            ui(lang).notfound_desc.to_string(),
            "noindex,nofollow",
        ),
    };

    let bootstrap_json = serde_json::to_string(&bootstrap).unwrap_or_default();
    let bootstrap_json = escape_json(&bootstrap_json);
    let body = {
        let owner = Owner::new();
        owner.with(|| view! { <App bootstrap=bootstrap/> }.to_html())
    };

    let css = if options.css_href.is_empty() {
        String::new()
    } else {
        format!(
            r#"<link rel="stylesheet" href="{}">"#,
            html_escape(&options.css_href)
        )
    };

    let locale = if lang == Lang::Fi { "fi_FI" } else { "en_US" };
    let title = html_escape(&title);
    let description = html_escape(&description);
    let display_name = html_escape(&site.display_name);
    let lang_code = lang.code();

    format!(
        r##"<!DOCTYPE html>
<html lang="{lang_code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{description}">
<meta name="author" content="{display_name}">
<meta name="color-scheme" content="dark">
<meta name="theme-color" content="#07080a">
<meta name="robots" content="{robots}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="{display_name}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:locale" content="{locale}">
<meta property="og:image" content="/assets/img/avatar.png">
<meta name="twitter:card" content="summary">
<meta name="twitter:title" content="{title}">
<meta name="twitter:description" content="{description}">
<link rel="icon" type="image/svg+xml" href="/assets/img/favicon.svg">
<link rel="preload" href="/assets/fonts/space-grotesk.woff2" as="font" type="font/woff2" crossorigin>
<link rel="preload" href="/assets/fonts/inter.woff2" as="font" type="font/woff2" crossorigin>
<link rel="preload" href="/assets/fonts/jetbrains-mono.woff2" as="font" type="font/woff2" crossorigin>
{css}
<script type="application/json" id="__portfolio_bootstrap">{bootstrap_json}</script>
{hydration}
</head>
<body>{body}</body>
</html>"##,
        hydration = options.hydration_script,
    )
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Prevent CMS content from closing the JSON script tag.
fn escape_json(value: &str) -> String {
    value
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

#[cfg(test)]
mod tests {
    use super::*;
    use portfolio_shared::seed;

    fn options(page: Page) -> RenderOptions {
        RenderOptions {
            bootstrap: Bootstrap {
                page,
                lang: Lang::Fi,
                site: seed::site_content(),
                projects: seed::published_projects(),
                admin_user: None,
            },
            css_href: "/main.css".into(),
            hydration_script: "<script type=\"module\">/* boot */</script>".into(),
        }
    }

    #[test]
    fn renders_finnish_home_with_content_and_meta() {
        let html = render_page(options(Page::Home));

        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains(r#"<html lang="fi">"#));
        assert!(html.contains("Pieniä työkaluja"));
        assert!(html.contains("NotEnoughBandwidth"));
        assert!(html.contains("__portfolio_bootstrap"));
        assert!(html.contains("/assets/fonts/space-grotesk.woff2"));
        assert!(html.contains("boot"));
    }

    #[test]
    fn admin_page_is_noindex() {
        let html = render_page(options(Page::Admin));
        assert!(html.contains(r#"<meta name="robots" content="noindex,nofollow">"#));
    }

    #[test]
    fn bootstrap_json_cannot_close_script_tag() {
        let mut opts = options(Page::NotFound);
        opts.bootstrap.site.display_name = "</script><script>alert(1)</script>".into();
        let html = render_page(opts);
        assert!(!html.contains("</script><script>alert(1)"));
    }
}
