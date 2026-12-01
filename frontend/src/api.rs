use gloo_net::http::{Request, Response};
use portfolio_shared::{
    ChangePasswordRequest, LoginRequest, OrderRequest, Project, ProjectInput, ProjectSource,
    RepoPreview, RepoPreviewRequest, SessionInfo, SiteContent,
};

#[derive(Clone, Debug)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl ApiError {
    pub fn is_auth(&self) -> bool {
        self.status == 401
    }
}

fn network(error: gloo_net::Error) -> ApiError {
    ApiError {
        status: 0,
        message: error.to_string(),
    }
}

async fn check(response: Response) -> Result<Response, ApiError> {
    if (200..300).contains(&response.status()) {
        return Ok(response);
    }

    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    let message = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .and_then(|error| error.as_str())
                .map(str::to_string)
        })
        .or_else(|| (!body.is_empty()).then_some(body))
        .unwrap_or_else(|| format!("HTTP {status}"));

    Err(ApiError { status, message })
}

pub async fn fetch_projects() -> Result<Vec<Project>, ApiError> {
    let response = Request::get("/api/projects")
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    response.json::<Vec<Project>>().await.map_err(network)
}

pub async fn fetch_site() -> Result<SiteContent, ApiError> {
    let response = Request::get("/api/site").send().await.map_err(network)?;
    let response = check(response).await?;
    response.json::<SiteContent>().await.map_err(network)
}

pub async fn login(username: &str, password: &str) -> Result<String, ApiError> {
    let body = LoginRequest {
        username: username.to_string(),
        password: password.to_string(),
    };
    let response = Request::post("/api/admin/login")
        .json(&body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    let info = response.json::<SessionInfo>().await.map_err(network)?;
    Ok(info.username)
}

pub async fn logout() -> Result<(), ApiError> {
    let response = Request::post("/api/admin/logout")
        .send()
        .await
        .map_err(network)?;
    check(response).await?;
    Ok(())
}

/// `Ok(None)` means there is no valid session.
pub async fn session() -> Result<Option<String>, ApiError> {
    let response = Request::get("/api/admin/session")
        .send()
        .await
        .map_err(network)?;

    if response.status() == 401 {
        return Ok(None);
    }

    let response = check(response).await?;
    let info = response.json::<SessionInfo>().await.map_err(network)?;
    Ok(Some(info.username))
}

pub async fn fetch_admin_projects() -> Result<Vec<Project>, ApiError> {
    let response = Request::get("/api/admin/projects")
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    response.json::<Vec<Project>>().await.map_err(network)
}

pub async fn fetch_admin_site() -> Result<SiteContent, ApiError> {
    let response = Request::get("/api/admin/site")
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    response.json::<SiteContent>().await.map_err(network)
}

pub async fn create_project(input: &ProjectInput) -> Result<Project, ApiError> {
    let response = Request::post("/api/admin/projects")
        .json(input)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    response.json::<Project>().await.map_err(network)
}

pub async fn update_project(id: &str, input: &ProjectInput) -> Result<Project, ApiError> {
    let response = Request::put(&format!("/api/admin/projects/{id}"))
        .json(input)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    response.json::<Project>().await.map_err(network)
}

pub async fn delete_project(id: &str) -> Result<(), ApiError> {
    let response = Request::delete(&format!("/api/admin/projects/{id}"))
        .send()
        .await
        .map_err(network)?;
    check(response).await?;
    Ok(())
}

pub async fn reorder_projects(ids: &[String]) -> Result<(), ApiError> {
    let body = OrderRequest { ids: ids.to_vec() };
    let response = Request::put("/api/admin/order")
        .json(&body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(response).await?;
    Ok(())
}

pub async fn update_site(site: &SiteContent) -> Result<SiteContent, ApiError> {
    let response = Request::put("/api/admin/site")
        .json(site)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    response.json::<SiteContent>().await.map_err(network)
}

pub async fn change_password(current: &str, new_password: &str) -> Result<String, ApiError> {
    let body = ChangePasswordRequest {
        current_password: current.to_string(),
        new_password: new_password.to_string(),
    };
    let response = Request::put("/api/admin/password")
        .json(&body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    let info = response.json::<SessionInfo>().await.map_err(network)?;
    Ok(info.username)
}

pub async fn fetch_repo_preview(
    source: ProjectSource,
    repo: String,
) -> Result<RepoPreview, ApiError> {
    let body = RepoPreviewRequest { source, repo };
    let response = Request::post("/api/admin/repo-preview")
        .json(&body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    let response = check(response).await?;
    response.json::<RepoPreview>().await.map_err(network)
}
