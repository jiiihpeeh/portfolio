use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub database_path: PathBuf,
    pub static_dir: PathBuf,
    pub cookie_secure: bool,
    pub admin_username: String,
    pub admin_password: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        let port = env::var("PORT")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(3000);

        let database_path = env::var("DATABASE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/portfolio.db"));

        let static_dir = env::var("STATIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("frontend/dist"));

        let cookie_secure = matches!(
            env::var("COOKIE_SECURE").unwrap_or_default().as_str(),
            "1" | "true" | "TRUE" | "yes"
        );

        let admin_username = env::var("ADMIN_USERNAME")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "admin".to_string());

        let admin_password = env::var("ADMIN_PASSWORD")
            .ok()
            .filter(|value| !value.trim().is_empty());

        Self {
            port,
            database_path,
            static_dir,
            cookie_secure,
            admin_username,
            admin_password,
        }
    }
}
