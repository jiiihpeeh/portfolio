use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use portfolio_shared::{
    validate_project, validate_site, ChangePasswordRequest, LoginRequest, OrderRequest, Project,
    ProjectInput, RepoPreview, RepoPreviewRequest, SessionInfo, SiteContent,
};
use serde_json::json;
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::cookies::cookie_value;
use crate::db::{AuthUser, Db, SESSION_TTL_SECONDS};
use crate::error::AppError;
use crate::pages::Assets;
use crate::repos::RepoClient;

const SESSION_COOKIE: &str = "portfolio_session";

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub config: Arc<Config>,
    pub assets: Arc<Assets>,
    pub login_slots: Arc<Semaphore>,
    pub repo_client: RepoClient,
}

impl AppState {
    pub(crate) async fn authenticate(&self, headers: &HeaderMap) -> Result<AuthUser, AppError> {
        let token = cookie_value(headers, SESSION_COOKIE).ok_or(AppError::Unauthorized)?;
        self.db
            .user_for_session(&token)
            .await?
            .ok_or(AppError::Unauthorized)
    }
}

pub fn build_app(state: AppState) -> Router {
    let api = Router::new().nest("/api", api_router(state.clone()));
    let secure = state.config.cookie_secure;
    let csp = HeaderValue::from_str(&state.assets.content_security_policy())
        .expect("CSP header is valid ASCII");

    let router = Router::new()
        .route("/", get(crate::pages::home))
        .route("/admin", get(crate::pages::admin))
        .route("/admin/", get(crate::pages::admin))
        .route("/robots.txt", get(crate::pages::robots))
        .fallback(crate::pages::static_or_not_found)
        .with_state(state)
        .merge(api)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(security_header("x-content-type-options", "nosniff"))
        .layer(security_header("x-frame-options", "DENY"))
        .layer(security_header(
            "referrer-policy",
            "strict-origin-when-cross-origin",
        ))
        .layer(security_header(
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ))
        .layer(security_header("cross-origin-opener-policy", "same-origin"))
        .layer(security_header(
            "cross-origin-resource-policy",
            "same-origin",
        ))
        .layer(security_header("x-permitted-cross-domain-policies", "none"))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("content-security-policy"),
            csp,
        ));

    if secure {
        router.layer(security_header(
            "strict-transport-security",
            "max-age=31536000",
        ))
    } else {
        router
    }
}

fn security_header(name: &'static str, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    )
}

pub fn api_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/projects", get(public_projects))
        .route("/site", get(public_site))
        .route("/admin/login", post(login))
        .route("/admin/logout", post(logout))
        .route("/admin/session", get(current_session))
        .route("/admin/password", put(change_password))
        .route("/admin/projects", get(admin_projects).post(create_project))
        .route("/admin/repo-preview", post(repo_preview))
        .route(
            "/admin/projects/{id}",
            put(update_project).delete(delete_project),
        )
        .route("/admin/order", put(reorder_projects))
        .route("/admin/site", get(admin_site).put(update_site))
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn public_projects(State(state): State<AppState>) -> Result<Json<Vec<Project>>, AppError> {
    Ok(Json(state.db.list_projects(true).await?))
}

async fn public_site(State(state): State<AppState>) -> Result<Json<SiteContent>, AppError> {
    Ok(Json(state.db.get_site().await?))
}

async fn login(
    State(state): State<AppState>,
    Json(request): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let username = request.username.trim().to_string();
    let password = request.password;
    let valid_shape = !username.is_empty()
        && username.chars().count() <= 200
        && !password.is_empty()
        && password.len() <= 1024;

    if !valid_shape {
        tokio::time::sleep(Duration::from_millis(350)).await;
        return Err(AppError::Unauthorized);
    }

    // Bound Argon2 work across concurrent attempts. A reverse proxy should add
    // per-IP rate limiting for internet-facing deployments.
    let _permit = state
        .login_slots
        .acquire()
        .await
        .map_err(AppError::internal)?;

    let lookup = state.db.verify_login(&username, &password).await?;

    let Some(user) = lookup else {
        tokio::time::sleep(Duration::from_millis(400)).await;
        return Err(AppError::Unauthorized);
    };

    let token = state.db.create_session(user.id).await?;
    let mut response = Json(SessionInfo {
        username: user.username,
    })
    .into_response();
    response.headers_mut().append(
        header::SET_COOKIE,
        session_cookie(&token, state.config.cookie_secure, SESSION_TTL_SECONDS),
    );
    Ok(response)
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(token) = cookie_value(&headers, SESSION_COOKIE) {
        if let Err(error) = state.db.delete_session(&token).await {
            tracing::warn!(%error, "failed to delete session");
        }
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().append(
        header::SET_COOKIE,
        session_cookie("", state.config.cookie_secure, 0),
    );
    response
}

async fn current_session(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<SessionInfo>, AppError> {
    let user = state.authenticate(&headers).await?;
    Ok(Json(SessionInfo {
        username: user.username,
    }))
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ChangePasswordRequest>,
) -> Result<Response, AppError> {
    let user = state.authenticate(&headers).await?;

    if request.new_password.chars().count() < 12 || request.new_password.chars().count() > 200 {
        return Err(AppError::BadRequest(
            "New password must be 12–200 characters.".into(),
        ));
    }
    if request.current_password.len() > 1024 {
        return Err(AppError::BadRequest("Current password is invalid.".into()));
    }

    let _permit = state
        .login_slots
        .acquire()
        .await
        .map_err(AppError::internal)?;

    let changed = state
        .db
        .change_password(user.id, &request.current_password, &request.new_password)
        .await?;

    if !changed {
        return Err(AppError::BadRequest(
            "Current password is incorrect.".into(),
        ));
    }

    let token = state.db.create_session(user.id).await?;
    let mut response = Json(SessionInfo {
        username: user.username,
    })
    .into_response();
    response.headers_mut().append(
        header::SET_COOKIE,
        session_cookie(&token, state.config.cookie_secure, SESSION_TTL_SECONDS),
    );
    Ok(response)
}

async fn repo_preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<RepoPreviewRequest>,
) -> Result<Json<RepoPreview>, AppError> {
    state.authenticate(&headers).await?;
    Ok(Json(
        state
            .repo_client
            .preview(request.source, &request.repo)
            .await?,
    ))
}

async fn admin_projects(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Project>>, AppError> {
    state.authenticate(&headers).await?;
    Ok(Json(state.db.list_projects(false).await?))
}

async fn create_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProjectInput>,
) -> Result<(StatusCode, Json<Project>), AppError> {
    state.authenticate(&headers).await?;
    validate_project(&input).map_err(AppError::BadRequest)?;
    let project = state.db.create_project(&input).await?;
    Ok((StatusCode::CREATED, Json(project)))
}

async fn update_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<ProjectInput>,
) -> Result<Json<Project>, AppError> {
    state.authenticate(&headers).await?;
    validate_project(&input).map_err(AppError::BadRequest)?;
    match state.db.update_project(&id, &input).await? {
        Some(project) => Ok(Json(project)),
        None => Err(AppError::NotFound),
    }
}

async fn delete_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    state.authenticate(&headers).await?;
    if state.db.delete_project(&id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

async fn reorder_projects(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<OrderRequest>,
) -> Result<StatusCode, AppError> {
    state.authenticate(&headers).await?;
    state
        .db
        .reorder_projects(&request.ids)
        .await
        .map_err(|error| AppError::BadRequest(error.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn admin_site(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<SiteContent>, AppError> {
    state.authenticate(&headers).await?;
    Ok(Json(state.db.get_site().await?))
}

async fn update_site(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(site): Json<SiteContent>,
) -> Result<Json<SiteContent>, AppError> {
    state.authenticate(&headers).await?;
    validate_site(&site).map_err(AppError::BadRequest)?;
    Ok(Json(state.db.update_site(&site).await?))
}

fn session_cookie(token: &str, secure: bool, max_age: i64) -> HeaderValue {
    let mut value =
        format!("{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}");
    if secure {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).expect("session cookie is valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    const PASSWORD: &str = "test-password-123";

    async fn test_state(dir: &std::path::Path) -> AppState {
        let (db, _) = Db::open(&dir.join("test.db"), None, "admin", Some(PASSWORD))
            .await
            .expect("db");
        AppState {
            db: Arc::new(db),
            config: Arc::new(Config {
                port: 0,
                database_path: dir.join("test.db"),
                turso_url: None,
                turso_token: None,
                github_token: None,
                gitlab_token: None,
                static_dir: dir.to_path_buf(),
                cookie_secure: false,
                admin_username: "admin".into(),
                admin_password: None,
            }),
            assets: Arc::new(Assets::empty()),
            login_slots: Arc::new(Semaphore::new(2)),
            repo_client: RepoClient::new(None, None).expect("repo client"),
        }
    }

    async fn json_body(response: axum::response::Response) -> serde_json::Value {
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        serde_json::from_slice(&bytes).expect("json")
    }

    #[tokio::test]
    async fn public_endpoints_and_admin_auth() {
        let dir = tempfile::tempdir().expect("temp");
        let app = Router::new().nest("/api", api_router(test_state(dir.path()).await));

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let projects = json_body(response).await;
        assert!(projects.as_array().expect("array").len() > 10);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/admin/projects")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/admin/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "username": "admin", "password": "nope" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/admin/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "username": "admin", "password": PASSWORD }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .expect("set-cookie")
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();
        assert!(cookie.starts_with("portfolio_session="));
    }

    #[tokio::test]
    async fn authenticated_project_lifecycle() {
        let dir = tempfile::tempdir().expect("temp");
        let state = test_state(dir.path()).await;
        let app = Router::new().nest("/api", api_router(state.clone()));

        // Create a session directly to keep the test focused on the API.
        let user = state
            .db
            .verify_login("admin", PASSWORD)
            .await
            .expect("login")
            .expect("user");
        let token = state.db.create_session(user.id).await.expect("session");
        let cookie = format!("portfolio_session={token}");

        let input = ProjectInput::from(
            &portfolio_shared::seed::projects()
                .into_iter()
                .find(|p| p.id == "torille")
                .expect("seed project"),
        );

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/admin/projects")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &cookie)
                    .body(Body::from(serde_json::to_vec(&input).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let created = json_body(response).await;
        let id = created["id"].as_str().unwrap().to_string();

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/admin/projects/{id}"))
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
}
