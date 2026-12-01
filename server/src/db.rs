use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use libsql::params::IntoParams;
use libsql::{params, Builder, Connection, Database, Row, Value};
use portfolio_shared::models::{Project, ProjectInput, SiteContent};
use portfolio_shared::{seed, slugify};
use rand::distributions::Alphanumeric;
use rand::rngs::OsRng as TokenRng;
use rand::{Rng, RngCore};
use sha2::{Digest, Sha256};

pub const SESSION_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
}

pub struct Db {
    // Keeps the database handle (and any remote client state) alive.
    _database: Database,
    remote: bool,
}

impl Db {
    /// Open local SQLite, or Turso when `turso` is `Some((url, token))`.
    /// Runs idempotent migrations, seeds demo content on an empty database and
    /// creates the first admin account. Returns a generated password when one
    /// had to be created and `ADMIN_PASSWORD` was not provided.
    pub async fn open(
        path: &Path,
        turso: Option<(&str, &str)>,
        admin_username: &str,
        admin_password: Option<&str>,
    ) -> Result<(Self, Option<String>)> {
        let (database, remote) = if let Some((url, token)) = turso {
            let database = Builder::new_remote(url.to_string(), token.to_string())
                .build()
                .await
                .with_context(|| "connecting to Turso")?;
            tracing::info!("using Turso remote database");
            (database, true)
        } else {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    let created_parent = !parent.exists();
                    std::fs::create_dir_all(parent).with_context(|| {
                        format!("creating database directory {}", parent.display())
                    })?;

                    #[cfg(unix)]
                    if created_parent {
                        use std::os::unix::fs::PermissionsExt;
                        if let Err(error) =
                            std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))
                        {
                            tracing::warn!(
                                path = %parent.display(),
                                %error,
                                "could not restrict database directory permissions"
                            );
                        }
                    }
                }
            }

            let database = Builder::new_local(path)
                .build()
                .await
                .with_context(|| format!("opening local database {}", path.display()))?;
            tracing::info!(path = %path.display(), "using local SQLite database");
            (database, false)
        };

        let conn = database.connect()?;

        if !remote {
            conn.busy_timeout(Duration::from_secs(5))?;

            let mut rows = conn.query("PRAGMA journal_mode=WAL", ()).await?;
            let _ = rows.next().await?;
            drop(rows);

            conn.execute("PRAGMA foreign_keys=ON", ()).await?;
        }

        migrate(&conn).await?;
        seed_content(&conn).await?;
        let generated = ensure_admin(&conn, admin_username, admin_password).await?;
        cleanup_sessions(&conn).await?;

        if !remote {
            restrict_database_permissions(path);
        }

        drop(conn);

        Ok((
            Self {
                _database: database,
                remote,
            },
            generated,
        ))
    }

    /// Use a fresh connection per operation. Remote libSQL streams expire
    /// after idle, and local SQLite connections are cheap.
    fn connect(&self) -> Result<Connection> {
        let conn = self._database.connect()?;
        if !self.remote {
            conn.busy_timeout(Duration::from_secs(5))?;
        }
        Ok(conn)
    }

    pub async fn list_projects(&self, published_only: bool) -> Result<Vec<Project>> {
        let conn = self.connect()?;
        list_projects_with(&conn, published_only).await
    }

    pub async fn get_project(&self, id: &str) -> Result<Option<Project>> {
        let conn = self.connect()?;
        get_project_with(&conn, id).await
    }

    pub async fn create_project(&self, input: &ProjectInput) -> Result<Project> {
        let conn = self.connect()?;
        let sort = scalar_i64(
            &conn,
            "SELECT COALESCE(MAX(sort), -1) + 1 FROM projects",
            (),
        )
        .await?
        .unwrap_or(0);
        let id = unique_slug(&conn, &slugify(&input.name)).await?;
        insert_project(&conn, input, &id, sort as i32).await?;
        get_project_with(&conn, &id)
            .await?
            .ok_or_else(|| anyhow!("project not found after insert"))
    }

    pub async fn update_project(&self, id: &str, input: &ProjectInput) -> Result<Option<Project>> {
        let conn = self.connect()?;
        let changed = conn
            .execute(
                "UPDATE projects SET
                    name = ?1, year = ?2, language = ?3,
                    summary_en = ?4, summary_fi = ?5, topics = ?6,
                    url = ?7, homepage = ?8, stars = ?9,
                    featured = ?10, published = ?11, kind = ?12,
                    source = ?13, updated_at = ?14
                 WHERE id = ?15",
                update_values(input, id),
            )
            .await?;

        if changed == 0 {
            return Ok(None);
        }

        get_project_with(&conn, id).await
    }

    pub async fn delete_project(&self, id: &str) -> Result<bool> {
        let conn = self.connect()?;
        Ok(conn
            .execute("DELETE FROM projects WHERE id = ?1", params![id])
            .await?
            > 0)
    }

    pub async fn reorder_projects(&self, ids: &[String]) -> Result<()> {
        let conn = self.connect()?;
        let total = scalar_i64(&conn, "SELECT COUNT(*) FROM projects", ())
            .await?
            .unwrap_or(0);
        let unique: HashSet<&String> = ids.iter().collect();

        if ids.len() as i64 != total || unique.len() != ids.len() {
            bail!("order must contain every project exactly once");
        }

        let tx = conn.transaction().await?;
        for (index, id) in ids.iter().enumerate() {
            let changed = tx
                .execute(
                    "UPDATE projects SET sort = ?1 WHERE id = ?2",
                    params![index as i64, id.as_str()],
                )
                .await?;
            if changed == 0 {
                bail!("unknown project in order: {id}");
            }
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_site(&self) -> Result<SiteContent> {
        let conn = self.connect()?;
        get_site_with(&conn).await
    }

    pub async fn update_site(&self, site: &SiteContent) -> Result<SiteContent> {
        let conn = self.connect()?;
        let json = serde_json::to_string(site)?;
        conn.execute(
            "UPDATE site SET content = ?1, updated_at = ?2 WHERE id = 1",
            params![json, now()],
        )
        .await?;
        get_site_with(&conn).await
    }

    pub async fn verify_login(&self, username: &str, password: &str) -> Result<Option<AuthUser>> {
        let row = {
            let conn = self.connect()?;
            query_optional(
                &conn,
                "SELECT id, username, password_hash FROM users WHERE username = ?1",
                params![username],
            )
            .await?
        };

        let Some(row) = row else {
            return Ok(None);
        };

        let id: i64 = row.get(0)?;
        let username: String = row.get(1)?;
        let hash: String = row.get(2)?;

        if verify_password(password, &hash)? {
            Ok(Some(AuthUser { id, username }))
        } else {
            Ok(None)
        }
    }

    pub async fn create_session(&self, user_id: i64) -> Result<String> {
        let conn = self.connect()?;
        cleanup_sessions(&conn).await?;

        let mut bytes = [0u8; 32];
        TokenRng.fill_bytes(&mut bytes);
        let token = hex::encode(bytes);
        let expires_at = now() + SESSION_TTL_SECONDS;

        conn.execute(
            "INSERT INTO sessions (token_hash, user_id, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![hash_token(&token), user_id, now(), expires_at],
        )
        .await?;

        Ok(token)
    }

    pub async fn user_for_session(&self, token: &str) -> Result<Option<AuthUser>> {
        let conn = self.connect()?;
        let row = query_optional(
            &conn,
            "SELECT u.id, u.username
             FROM sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1 AND s.expires_at > ?2",
            params![hash_token(token), now()],
        )
        .await?;

        row.map(|row| {
            Ok(AuthUser {
                id: row.get(0)?,
                username: row.get(1)?,
            })
        })
        .transpose()
    }

    pub async fn delete_session(&self, token: &str) -> Result<()> {
        let conn = self.connect()?;
        conn.execute(
            "DELETE FROM sessions WHERE token_hash = ?1",
            params![hash_token(token)],
        )
        .await?;
        Ok(())
    }

    /// Returns `false` when the current password does not match.
    pub async fn change_password(&self, user_id: i64, current: &str, new: &str) -> Result<bool> {
        let hash = {
            let conn = self.connect()?;
            scalar_string(
                &conn,
                "SELECT password_hash FROM users WHERE id = ?1",
                params![user_id],
            )
            .await?
        };

        let Some(hash) = hash else {
            return Ok(false);
        };

        if !verify_password(current, &hash)? {
            return Ok(false);
        }

        let new_hash = hash_password(new)?;
        let conn = self.connect()?;
        conn.execute(
            "UPDATE users SET password_hash = ?1 WHERE id = ?2",
            params![new_hash, user_id],
        )
        .await?;
        conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user_id])
            .await?;
        Ok(true)
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

async fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS projects (
            id          TEXT PRIMARY KEY,
            name        TEXT NOT NULL,
            year        INTEGER NOT NULL,
            language    TEXT NOT NULL,
            summary_en  TEXT NOT NULL,
            summary_fi  TEXT NOT NULL,
            topics      TEXT NOT NULL,
            url         TEXT NOT NULL,
            homepage    TEXT,
            stars       INTEGER NOT NULL DEFAULT 0,
            featured    INTEGER NOT NULL DEFAULT 0,
            published   INTEGER NOT NULL DEFAULT 1,
            kind        TEXT NOT NULL DEFAULT 'original',
            source      TEXT NOT NULL DEFAULT 'github',
            sort        INTEGER NOT NULL DEFAULT 0,
            created_at  INTEGER NOT NULL,
            updated_at  INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS site (
            id          INTEGER PRIMARY KEY CHECK (id = 1),
            content     TEXT NOT NULL,
            updated_at  INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS users (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            username      TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL,
            created_at    INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sessions (
            token_hash  TEXT PRIMARY KEY,
            user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            created_at  INTEGER NOT NULL,
            expires_at  INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);
        CREATE INDEX IF NOT EXISTS idx_projects_sort ON projects(sort);",
    )
    .await?;

    // v1 databases predate the multi-platform source column. A SELECT is
    // portable across local libSQL and Turso, unlike table_info PRAGMAs.
    let has_source = conn
        .query("SELECT source FROM projects LIMIT 1", ())
        .await
        .is_ok();

    if !has_source {
        conn.execute(
            "ALTER TABLE projects ADD COLUMN source TEXT NOT NULL DEFAULT 'github'",
            (),
        )
        .await?;
    }

    Ok(())
}

async fn seed_content(conn: &Connection) -> Result<()> {
    let project_count = scalar_i64(conn, "SELECT COUNT(*) FROM projects", ())
        .await?
        .unwrap_or(0);

    if project_count == 0 {
        let tx = conn.transaction().await?;
        for project in seed::projects() {
            let input = ProjectInput::from(&project);
            insert_project(&tx, &input, &project.id, project.sort).await?;
        }
        tx.commit().await?;
    }

    let site_count = scalar_i64(conn, "SELECT COUNT(*) FROM site", ())
        .await?
        .unwrap_or(0);
    if site_count == 0 {
        let content = serde_json::to_string(&seed::site_content())?;
        conn.execute(
            "INSERT INTO site (id, content, updated_at) VALUES (1, ?1, ?2)",
            params![content, now()],
        )
        .await?;
    }

    Ok(())
}

async fn ensure_admin(
    conn: &Connection,
    username: &str,
    password: Option<&str>,
) -> Result<Option<String>> {
    let count = scalar_i64(conn, "SELECT COUNT(*) FROM users", ())
        .await?
        .unwrap_or(0);
    if count > 0 {
        return Ok(None);
    }

    let username = if username.trim().is_empty() {
        "admin"
    } else {
        username.trim()
    };
    if username.chars().count() > 80 {
        bail!("ADMIN_USERNAME must be at most 80 characters");
    }

    let generated = password.is_none();
    let password = match password {
        Some(value) => {
            let length = value.chars().count();
            if length < 12 {
                bail!("ADMIN_PASSWORD must be at least 12 characters");
            }
            if length > 1024 {
                bail!("ADMIN_PASSWORD must be at most 1024 characters");
            }
            value.to_string()
        }
        None => generate_password(),
    };
    let hash = hash_password(&password)?;

    conn.execute(
        "INSERT INTO users (username, password_hash, created_at) VALUES (?1, ?2, ?3)",
        params![username, hash, now()],
    )
    .await?;

    Ok(if generated { Some(password) } else { None })
}

async fn cleanup_sessions(conn: &Connection) -> Result<()> {
    conn.execute(
        "DELETE FROM sessions WHERE expires_at <= ?1",
        params![now()],
    )
    .await?;
    Ok(())
}

#[cfg(unix)]
fn restrict_database_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    for suffix in ["", "-wal", "-shm"] {
        let candidate = if suffix.is_empty() {
            path.to_path_buf()
        } else {
            std::path::PathBuf::from(format!("{}{}", path.display(), suffix))
        };

        if candidate.exists() {
            if let Err(error) =
                std::fs::set_permissions(&candidate, std::fs::Permissions::from_mode(0o600))
            {
                tracing::warn!(
                    path = %candidate.display(),
                    %error,
                    "could not restrict database file permissions"
                );
            }
        }
    }
}

#[cfg(not(unix))]
fn restrict_database_permissions(_path: &Path) {}

fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| anyhow!("hashing password: {error}"))?;
    Ok(hash.to_string())
}

fn verify_password(password: &str, hash: &str) -> Result<bool> {
    let parsed =
        PasswordHash::new(hash).map_err(|error| anyhow!("parsing password hash: {error}"))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn generate_password() -> String {
    let raw: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(24)
        .map(char::from)
        .collect();

    raw.as_bytes()
        .chunks(6)
        .filter_map(|chunk| std::str::from_utf8(chunk).ok())
        .collect::<Vec<_>>()
        .join("-")
}

async fn query_optional(
    conn: &Connection,
    sql: &str,
    params: impl IntoParams,
) -> Result<Option<Row>> {
    let mut rows = conn.query(sql, params).await?;
    Ok(rows.next().await?)
}

async fn scalar_i64(conn: &Connection, sql: &str, params: impl IntoParams) -> Result<Option<i64>> {
    Ok(query_optional(conn, sql, params)
        .await?
        .map(|row| row.get(0))
        .transpose()?)
}

async fn scalar_string(
    conn: &Connection,
    sql: &str,
    params: impl IntoParams,
) -> Result<Option<String>> {
    Ok(query_optional(conn, sql, params)
        .await?
        .map(|row| row.get(0))
        .transpose()?)
}

fn text(value: impl Into<String>) -> Value {
    Value::Text(value.into())
}

fn optional_text(value: Option<String>) -> Value {
    match value {
        Some(value) if !value.trim().is_empty() => Value::Text(value.trim().to_string()),
        _ => Value::Null,
    }
}

fn base_project_values(input: &ProjectInput) -> Vec<Value> {
    vec![
        text(input.name.trim()),
        Value::Integer(input.year as i64),
        text(input.language.trim()),
        text(input.summary.en.trim()),
        text(input.summary.fi.trim()),
        text(serde_json::to_string(&input.topics).unwrap_or_else(|_| "[]".into())),
        text(input.url.trim()),
        optional_text(input.homepage.clone()),
        Value::Integer(input.stars as i64),
        Value::Integer(input.featured as i64),
        Value::Integer(input.published as i64),
        text(input.kind.as_str()),
        text(input.source.as_str()),
    ]
}

fn insert_values(input: &ProjectInput, id: &str, sort: i32) -> Vec<Value> {
    let timestamp = now();
    let mut values = vec![text(id)];
    values.extend(base_project_values(input));
    values.push(Value::Integer(sort as i64));
    values.push(Value::Integer(timestamp));
    values.push(Value::Integer(timestamp));
    values
}

fn update_values(input: &ProjectInput, id: &str) -> Vec<Value> {
    let mut values = base_project_values(input);
    values.push(Value::Integer(now()));
    values.push(text(id));
    values
}

async fn insert_project(
    conn: &Connection,
    input: &ProjectInput,
    id: &str,
    sort: i32,
) -> Result<()> {
    conn.execute(
        "INSERT INTO projects (
            id, name, year, language, summary_en, summary_fi, topics,
            url, homepage, stars, featured, published, kind, source, sort,
            created_at, updated_at
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17
         )",
        insert_values(input, id, sort),
    )
    .await?;
    Ok(())
}

fn project_from_row(row: &Row) -> Result<Project> {
    let topics_json: String = row.get(6)?;
    let topics: Vec<String> = serde_json::from_str(&topics_json).unwrap_or_default();
    let kind: String = row.get(12)?;
    let source: String = row.get(13)?;
    let year: i64 = row.get(2)?;
    let stars: i64 = row.get(9)?;

    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        year: year as u16,
        language: row.get(3)?,
        summary: portfolio_shared::Localized {
            en: row.get(4)?,
            fi: row.get(5)?,
        },
        topics,
        url: row.get(7)?,
        homepage: row.get(8)?,
        stars: stars.max(0) as u32,
        featured: row.get::<i64>(10)? != 0,
        published: row.get::<i64>(11)? != 0,
        kind: portfolio_shared::ProjectKind::from_db(&kind),
        source: portfolio_shared::ProjectSource::from_db(&source),
        sort: row.get::<i64>(14)? as i32,
    })
}

async fn list_projects_with(conn: &Connection, published_only: bool) -> Result<Vec<Project>> {
    let sql = if published_only {
        "SELECT id, name, year, language, summary_en, summary_fi, topics, url, homepage, stars, featured, published, kind, source, sort
         FROM projects WHERE published = 1 ORDER BY sort ASC, name ASC"
    } else {
        "SELECT id, name, year, language, summary_en, summary_fi, topics, url, homepage, stars, featured, published, kind, source, sort
         FROM projects ORDER BY sort ASC, name ASC"
    };

    let mut rows = conn.query(sql, ()).await?;
    let mut projects = Vec::new();
    while let Some(row) = rows.next().await? {
        projects.push(project_from_row(&row)?);
    }
    Ok(projects)
}

async fn get_project_with(conn: &Connection, id: &str) -> Result<Option<Project>> {
    let row = query_optional(
        conn,
        "SELECT id, name, year, language, summary_en, summary_fi, topics, url, homepage, stars, featured, published, kind, source, sort
         FROM projects WHERE id = ?1",
        params![id],
    )
    .await?;

    row.map(|row| project_from_row(&row)).transpose()
}

async fn get_site_with(conn: &Connection) -> Result<SiteContent> {
    let row = query_optional(conn, "SELECT content FROM site WHERE id = 1", ()).await?;
    let row = row.ok_or_else(|| anyhow!("site content missing"))?;
    let json: String = row.get(0)?;
    serde_json::from_str(&json).context("parsing site content")
}

async fn unique_slug(conn: &Connection, base: &str) -> Result<String> {
    let base = if base.is_empty() { "project" } else { base };
    let mut candidate = base.to_string();
    let mut counter = 2;

    loop {
        let exists = scalar_i64(
            conn,
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
            params![candidate.as_str()],
        )
        .await?
        .unwrap_or(0);

        if exists == 0 {
            return Ok(candidate);
        }

        candidate = format!("{base}-{counter}");
        counter += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().expect("temp dir");
        let (db, generated) = Db::open(
            &dir.path().join("test.db"),
            None,
            "admin",
            Some("correct horse battery staple"),
        )
        .await
        .expect("open db");
        assert!(generated.is_none());
        (dir, db)
    }

    #[tokio::test]
    async fn seeds_projects_and_site() {
        let (_dir, db) = temp_db().await;
        let all = db.list_projects(false).await.expect("projects");
        let published = db.list_projects(true).await.expect("published");
        assert!(all.len() >= 20);
        assert!(published.len() < all.len());
        assert!(all.iter().any(|p| p.featured));
        assert!(all
            .iter()
            .any(|p| p.source == portfolio_shared::ProjectSource::GitLab));

        let site = db.get_site().await.expect("site");
        assert_eq!(site.handle, "jiiihpeeh");
    }

    #[tokio::test]
    async fn project_crud_and_reorder() {
        let (_dir, db) = temp_db().await;
        let mut input = ProjectInput::from(&seed::projects()[0]);
        input.name = "Test Project".into();
        input.published = false;

        let created = db.create_project(&input).await.expect("create");
        assert_eq!(created.id, "test-project");
        assert!(!created.published);

        input.name = "Test Project Renamed".into();
        input.published = true;
        let updated = db
            .update_project("test-project", &input)
            .await
            .expect("update")
            .expect("exists");
        assert_eq!(updated.name, "Test Project Renamed");
        assert!(updated.published);

        let mut ids: Vec<String> = db
            .list_projects(false)
            .await
            .expect("list")
            .into_iter()
            .map(|p| p.id)
            .collect();
        let first = ids.remove(0);
        ids.push(first);
        db.reorder_projects(&ids).await.expect("reorder");
        let reordered = db.list_projects(false).await.expect("list");
        assert_eq!(
            reordered.last().map(|p| p.id.as_str()),
            Some(ids.last().unwrap().as_str())
        );

        assert!(db.delete_project("test-project").await.expect("delete"));
        assert!(db.get_project("test-project").await.expect("get").is_none());
    }

    #[tokio::test]
    async fn login_sessions_and_password_change() {
        let (_dir, db) = temp_db().await;
        assert!(db
            .verify_login("admin", "wrong password")
            .await
            .expect("login")
            .is_none());

        let user = db
            .verify_login("admin", "correct horse battery staple")
            .await
            .expect("login")
            .expect("user");

        let token = db.create_session(user.id).await.expect("session");
        let session_user = db
            .user_for_session(&token)
            .await
            .expect("lookup")
            .expect("session user");
        assert_eq!(session_user.username, "admin");

        assert!(!db
            .change_password(user.id, "nope", "a-new-long-password")
            .await
            .expect("change"));
        assert!(db
            .change_password(
                user.id,
                "correct horse battery staple",
                "a-new-long-password"
            )
            .await
            .expect("change"));
        assert!(!db
            .change_password(
                user.id,
                "correct horse battery staple",
                "another-long-password"
            )
            .await
            .expect("change"));
        assert!(db.user_for_session(&token).await.expect("lookup").is_none());

        assert!(db
            .verify_login("admin", "a-new-long-password")
            .await
            .expect("login")
            .is_some());
    }

    #[tokio::test]
    async fn site_copy_can_be_updated() {
        let (_dir, db) = temp_db().await;
        let mut site = db.get_site().await.expect("site");
        site.display_name = "Someone".into();
        let saved = db.update_site(&site).await.expect("save");
        assert_eq!(saved.display_name, "Someone");
        assert_eq!(db.get_site().await.expect("site").display_name, "Someone");
    }

    #[tokio::test]
    async fn short_first_run_password_is_rejected() {
        let dir = tempfile::tempdir().expect("temp dir");
        let result = Db::open(&dir.path().join("short.db"), None, "admin", Some("short")).await;
        assert!(result.is_err());
        assert!(result
            .err()
            .expect("error")
            .to_string()
            .contains("at least 12"));
    }

    #[tokio::test]
    async fn upgrades_v1_projects_table() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("v1.db");

        {
            let database = Builder::new_local(&path).build().await.expect("v1 db");
            let conn = database.connect().expect("v1 conn");
            conn.execute_batch(
                "CREATE TABLE projects (
                    id TEXT PRIMARY KEY, name TEXT NOT NULL, year INTEGER NOT NULL,
                    language TEXT NOT NULL, summary_en TEXT NOT NULL, summary_fi TEXT NOT NULL,
                    topics TEXT NOT NULL, url TEXT NOT NULL, homepage TEXT,
                    stars INTEGER NOT NULL DEFAULT 0, featured INTEGER NOT NULL DEFAULT 0,
                    published INTEGER NOT NULL DEFAULT 1, kind TEXT NOT NULL DEFAULT 'original',
                    sort INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL
                );
                CREATE TABLE site (id INTEGER PRIMARY KEY CHECK (id = 1), content TEXT NOT NULL, updated_at INTEGER NOT NULL);",
            )
            .await
            .expect("v1 schema");

            conn.execute(
                "INSERT INTO projects (id, name, year, language, summary_en, summary_fi, topics, url, sort, created_at, updated_at)
                 VALUES ('old-project', 'Old project', 2022, 'Rust', 'Old', 'Vanha', '[]', 'https://example.com', 0, 0, 0)",
                (),
            )
            .await
            .expect("v1 project");

            let content = serde_json::to_string(&seed::site_content()).expect("site json");
            conn.execute(
                "INSERT INTO site (id, content, updated_at) VALUES (1, ?1, 0)",
                params![content],
            )
            .await
            .expect("v1 site");
        }

        let (db, _) = Db::open(&path, None, "admin", Some("a-long-enough-password"))
            .await
            .expect("upgrade db");
        let projects = db.list_projects(false).await.expect("projects");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].source, portfolio_shared::ProjectSource::GitHub);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn database_permissions_are_restricted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("temp dir");
        let database_dir = dir.path().join("nested");
        let database_path = database_dir.join("test.db");
        let (_db, _) = Db::open(
            &database_path,
            None,
            "admin",
            Some("a-long-enough-password"),
        )
        .await
        .expect("open db");

        let directory_mode = std::fs::metadata(&database_dir)
            .expect("dir")
            .permissions()
            .mode()
            & 0o777;
        let file_mode = std::fs::metadata(&database_path)
            .expect("file")
            .permissions()
            .mode()
            & 0o777;

        assert_eq!(directory_mode, 0o700);
        assert_eq!(file_mode, 0o600);
    }
}
