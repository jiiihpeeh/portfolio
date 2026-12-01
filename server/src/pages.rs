use std::path::Path;

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use portfolio_frontend::bootstrap::Bootstrap;
use portfolio_frontend::i18n::Lang;
use portfolio_frontend::ssr::{render_page, RenderOptions};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use tower_http::services::ServeDir;

use crate::api::AppState;
use crate::cookies::cookie_value;
use crate::error::AppError;

const HYDRATION_MODULE: &str = r#"import init from "/portfolio-frontend.js"; const wasm = await init({ module_or_path: "/portfolio-frontend_bg.wasm" }); window.dispatchEvent(new CustomEvent("TrunkApplicationStarted", { detail: { wasm } }));"#;

const HYDRATION_HEAD: &str = concat!(
    r#"<link rel="modulepreload" href="/portfolio-frontend.js" crossorigin="anonymous">"#,
    r#"<link rel="preload" href="/portfolio-frontend_bg.wasm" as="fetch" type="application/wasm" crossorigin="anonymous">"#
);

#[derive(Clone, Debug)]
pub struct Assets {
    pub css_href: String,
    pub hydration_script: String,
}

impl Assets {
    pub fn empty() -> Self {
        Self {
            css_href: String::new(),
            hydration_script: String::new(),
        }
    }

    pub fn discover(static_dir: &Path) -> Self {
        let css_href = first_file_with_extension(static_dir, "css")
            .map(|name| format!("/{name}"))
            .unwrap_or_default();

        if css_href.is_empty() {
            tracing::warn!(
                dir = %static_dir.display(),
                "no CSS asset found — build the frontend with Trunk"
            );
        }

        let js_ready = static_dir.join("portfolio-frontend.js").is_file();
        let wasm_ready = static_dir.join("portfolio-frontend_bg.wasm").is_file();

        let hydration_script = if js_ready && wasm_ready {
            format!("{HYDRATION_HEAD}<script type=\"module\">{HYDRATION_MODULE}</script>")
        } else {
            tracing::warn!(
                dir = %static_dir.display(),
                "hydration assets missing — pages will render, but stay static until the frontend is built"
            );
            String::new()
        };

        Self {
            css_href,
            hydration_script,
        }
    }

    /// Script is allow-listed by its exact SHA-256 hash instead of `unsafe-inline`.
    pub fn content_security_policy(&self) -> String {
        let mut script_src = String::from("script-src 'self' 'wasm-unsafe-eval'");

        if !self.hydration_script.is_empty() {
            let digest = Sha256::digest(HYDRATION_MODULE.as_bytes());
            let hash = STANDARD.encode(digest);
            script_src.push_str(&format!(" 'sha256-{hash}'"));
        }

        format!(
            "default-src 'self'; {script_src}; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'; object-src 'none'"
        )
    }
}

fn first_file_with_extension(dir: &Path, extension: &str) -> Option<String> {
    let mut files = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some(extension))
        .filter_map(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(str::to_string)
        })
        .collect::<Vec<_>>();

    files.sort();
    files.into_iter().next()
}

pub async fn home(
    State(state): State<AppState>,
    headers: HeaderMap,
    uri: Uri,
) -> Result<Response, AppError> {
    render_page_for(
        &state,
        &headers,
        &uri,
        portfolio_frontend::bootstrap::Page::Home,
    )
    .await
}

pub async fn admin(
    State(state): State<AppState>,
    headers: HeaderMap,
    uri: Uri,
) -> Result<Response, AppError> {
    render_page_for(
        &state,
        &headers,
        &uri,
        portfolio_frontend::bootstrap::Page::Admin,
    )
    .await
}

pub async fn robots() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "User-agent: *\nAllow: /\nDisallow: /admin\n",
    )
}

async fn render_page_for(
    state: &AppState,
    headers: &HeaderMap,
    uri: &Uri,
    page: portfolio_frontend::bootstrap::Page,
) -> Result<Response, AppError> {
    use portfolio_frontend::bootstrap::Page;

    let lang = detect_lang(headers, uri);
    let site = state.db.get_site().await?;

    let (projects, admin_user) = match page {
        Page::Home => (state.db.list_projects(true).await?, None),
        Page::Admin => match state.authenticate(headers).await {
            Ok(user) => (state.db.list_projects(false).await?, Some(user.username)),
            Err(_) => (Vec::new(), None),
        },
        Page::NotFound => (Vec::new(), None),
    };

    let bootstrap = Bootstrap {
        page,
        lang,
        site,
        projects,
        admin_user,
    };

    let html = render_page(RenderOptions {
        bootstrap,
        css_href: state.assets.css_href.clone(),
        hydration_script: state.assets.hydration_script.clone(),
    });

    let status = if page == Page::NotFound {
        StatusCode::NOT_FOUND
    } else {
        StatusCode::OK
    };

    let mut response = (status, Html(html)).into_response();
    let cache = if page == Page::Admin || page == Page::NotFound {
        "no-store"
    } else {
        "no-cache"
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));

    if query_has_lang(uri) {
        let cookie = format!(
            "lang={}; Path=/; SameSite=Lax; Max-Age=31536000",
            lang.code()
        );
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
    }

    Ok(response)
}

pub async fn static_or_not_found(State(state): State<AppState>, request: Request) -> Response {
    let headers = request.headers().clone();
    let uri = request.uri().clone();
    let path = uri.path().to_ascii_lowercase();

    let has_dot_segment = uri
        .path()
        .split('/')
        .any(|segment| segment.starts_with('.') || segment.contains("%2e"));
    let has_encoded_separator = path.contains("%2f") || path.contains("%5c");

    if uri.path() == "/index.html" || has_dot_segment || has_encoded_separator {
        return not_found(state, headers, uri).await;
    }

    let service = ServeDir::new(&state.config.static_dir).append_index_html_on_directories(false);

    match service.oneshot(request).await {
        Ok(response) if response.status() != StatusCode::NOT_FOUND => {
            let (parts, body) = response.into_parts();
            Response::from_parts(parts, axum::body::Body::new(body))
        }
        _ => not_found(state, headers, uri).await,
    }
}

async fn not_found(state: AppState, headers: HeaderMap, uri: Uri) -> Response {
    match render_page_for(
        &state,
        &headers,
        &uri,
        portfolio_frontend::bootstrap::Page::NotFound,
    )
    .await
    {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

fn query_has_lang(uri: &Uri) -> bool {
    uri.query()
        .map(|query| {
            query.split('&').any(|pair| {
                pair.split_once('=')
                    .map(|(key, value)| key == "lang" && Lang::from_code(value).is_some())
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn detect_lang(headers: &HeaderMap, uri: &Uri) -> Lang {
    if let Some(query) = uri.query() {
        for pair in query.split('&') {
            if let Some((key, value)) = pair.split_once('=') {
                if key == "lang" {
                    if let Some(lang) = Lang::from_code(value) {
                        return lang;
                    }
                }
            }
        }
    }

    if let Some(value) = cookie_value(headers, "lang") {
        if let Some(lang) = Lang::from_code(&value) {
            return lang;
        }
    }

    if let Some(accept) = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
    {
        let mut best: Option<(f32, &str)> = None;

        for part in accept.split(',') {
            let mut pieces = part.split(';');
            let tag = pieces.next().unwrap_or("").trim();
            let quality = pieces
                .find_map(|piece| {
                    piece
                        .trim()
                        .strip_prefix("q=")
                        .and_then(|value| value.parse::<f32>().ok())
                })
                .unwrap_or(1.0);

            if best.is_none_or(|(best_quality, _)| quality > best_quality) {
                best = Some((quality, tag));
            }
        }

        if let Some((_, tag)) = best {
            if tag.to_ascii_lowercase().starts_with("en") {
                return Lang::En;
            }
        }
    }

    Lang::Fi
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn language_prefers_query_then_cookie_then_accept() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::ACCEPT_LANGUAGE,
            HeaderValue::from_static("en-GB,en;q=0.9"),
        );
        headers.insert(header::COOKIE, HeaderValue::from_static("lang=fi"));

        assert_eq!(
            detect_lang(&headers, &Uri::from_static("/?lang=en")),
            Lang::En
        );
        assert_eq!(detect_lang(&headers, &Uri::from_static("/")), Lang::Fi);

        let headers = HeaderMap::new();
        assert_eq!(detect_lang(&headers, &Uri::from_static("/")), Lang::Fi);
    }

    #[test]
    fn csp_hashes_inline_hydration_module() {
        let assets = Assets {
            css_href: "/main.css".into(),
            hydration_script: "<script type=\"module\">hydration</script>".into(),
        };
        let csp = assets.content_security_policy();

        assert!(csp.contains("'sha256-"));
        assert!(csp.contains("script-src 'self' 'wasm-unsafe-eval' 'sha256-"));
        assert!(!csp.contains("script-src 'self' 'unsafe-inline'"));
    }
}
