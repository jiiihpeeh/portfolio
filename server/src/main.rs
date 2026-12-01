use std::sync::Arc;

use anyhow::Context;
use portfolio_server::{build_app, AppState, Config, Db};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env();

    let (db, generated_password) = Db::open(
        &config.database_path,
        &config.admin_username,
        config.admin_password.as_deref(),
    )
    .with_context(|| "initializing the database")?;

    if let Some(password) = generated_password {
        println!(
            "\n  ┌──────────────────────────────────────────────────────────┐\n  │  Admin account created                                   │\n  └──────────────────────────────────────────────────────────┘\n    username: {}\n    password: {}\n\n  Set ADMIN_PASSWORD (and ADMIN_USERNAME) to choose your own.\n",
            config.admin_username, password
        );
    }

    if !config.static_dir.join("index.html").exists() {
        tracing::warn!(
            static_dir = %config.static_dir.display(),
            "no frontend build found — run `make build-web` or `cd frontend && trunk build`"
        );
    }

    if !config.cookie_secure {
        tracing::warn!(
            "COOKIE_SECURE=0 — session cookies are not marked Secure; use this only on localhost or with COOKIE_SECURE=1 behind HTTPS"
        );
    }

    let assets = portfolio_server::Assets::discover(&config.static_dir);
    let login_slots = std::thread::available_parallelism()
        .map(|threads| threads.get())
        .unwrap_or(2)
        .clamp(2, 4);

    let state = AppState {
        db: Arc::new(db),
        config: Arc::new(config.clone()),
        assets: Arc::new(assets),
        login_slots: Arc::new(tokio::sync::Semaphore::new(login_slots)),
    };

    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port))
        .await
        .with_context(|| format!("binding port {}", config.port))?;

    tracing::info!(
        "jiiihpeeh portfolio listening on http://127.0.0.1:{} (database: {})",
        config.port,
        config.database_path.display()
    );

    axum::serve(listener, app).await?;
    Ok(())
}
