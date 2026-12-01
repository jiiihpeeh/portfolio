use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use portfolio_shared::models::{Project, ProjectInput, SiteContent};
use portfolio_shared::{seed, slugify};
use rand::distributions::Alphanumeric;
use rand::rngs::OsRng as TokenRng;
use rand::{Rng, RngCore};
use rusqlite::{params, Connection, OptionalExtension, Row};
use sha2::{Digest, Sha256};

pub const SESSION_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
}

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Open (or create) the database, run migrations, seed demo content and
    /// make sure an admin account exists. Returns a generated password when
    /// one had to be created and `ADMIN_PASSWORD` was not provided.
    pub fn open(
        path: &Path,
        admin_username: &str,
        admin_password: Option<&str>,
    ) -> Result<(Self, Option<String>)> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let created_parent = !parent.exists();
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating database directory {}", parent.display()))?;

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

        let mut conn = Connection::open(path)
            .with_context(|| format!("opening database {}", path.display()))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Err(error) =
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            {
                tracing::warn!(
                    path = %path.display(),
                    %error,
                    "could not restrict database file permissions"
                );
            }
        }

        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;

        migrate(&conn)?;
        seed_content(&mut conn)?;
        let generated = ensure_admin(&conn, admin_username, admin_password)?;
        cleanup_sessions(&conn)?;
        restrict_database_permissions(path);

        Ok((
            Self {
                conn: Mutex::new(conn),
            },
            generated,
        ))
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| anyhow!("database lock poisoned"))
    }

    pub fn list_projects(&self, published_only: bool) -> Result<Vec<Project>> {
        let conn = self.lock()?;
        list_projects_with(&conn, published_only)
    }

    pub fn get_project(&self, id: &str) -> Result<Option<Project>> {
        let conn = self.lock()?;
        get_project_with(&conn, id)
    }

    pub fn create_project(&self, input: &ProjectInput) -> Result<Project> {
        let conn = self.lock()?;
        let sort: i64 = conn.query_row(
            "SELECT COALESCE(MAX(sort), -1) + 1 FROM projects",
            [],
            |row| row.get(0),
        )?;
        let id = unique_slug(&conn, &slugify(&input.name))?;
        insert_project(&conn, input, &id, sort as i32)?;
        get_project_with(&conn, &id)?.ok_or_else(|| anyhow!("project not found after insert"))
    }

    pub fn update_project(&self, id: &str, input: &ProjectInput) -> Result<Option<Project>> {
        let conn = self.lock()?;
        let changed = conn.execute(
            "UPDATE projects SET
                name = ?1, year = ?2, language = ?3,
                summary_en = ?4, summary_fi = ?5, topics = ?6,
                url = ?7, homepage = ?8, stars = ?9,
                featured = ?10, published = ?11, kind = ?12,
                source = ?13, updated_at = ?14
             WHERE id = ?15",
            params![
                input.name.trim(),
                input.year as i64,
                input.language.trim(),
                input.summary.en.trim(),
                input.summary.fi.trim(),
                serde_json::to_string(&input.topics)?,
                input.url.trim(),
                input
                    .homepage
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty()),
                input.stars as i64,
                input.featured as i64,
                input.published as i64,
                input.kind.as_str(),
                input.source.as_str(),
                now(),
                id,
            ],
        )?;

        if changed == 0 {
            return Ok(None);
        }

        get_project_with(&conn, id)
    }

    pub fn delete_project(&self, id: &str) -> Result<bool> {
        let conn = self.lock()?;
        Ok(conn.execute("DELETE FROM projects WHERE id = ?1", [id])? > 0)
    }

    pub fn reorder_projects(&self, ids: &[String]) -> Result<()> {
        let mut conn = self.lock()?;
        let total: i64 = conn.query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))?;
        let unique: HashSet<&String> = ids.iter().collect();

        if ids.len() as i64 != total || unique.len() != ids.len() {
            bail!("order must contain every project exactly once");
        }

        let tx = conn.transaction()?;
        for (index, id) in ids.iter().enumerate() {
            let changed = tx.execute(
                "UPDATE projects SET sort = ?1 WHERE id = ?2",
                params![index as i64, id],
            )?;
            if changed == 0 {
                bail!("unknown project in order: {id}");
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_site(&self) -> Result<SiteContent> {
        let conn = self.lock()?;
        get_site_with(&conn)
    }

    pub fn update_site(&self, site: &SiteContent) -> Result<SiteContent> {
        let conn = self.lock()?;
        let json = serde_json::to_string(site)?;
        conn.execute(
            "UPDATE site SET content = ?1, updated_at = ?2 WHERE id = 1",
            params![json, now()],
        )?;
        get_site_with(&conn)
    }

    pub fn verify_login(&self, username: &str, password: &str) -> Result<Option<AuthUser>> {
        let conn = self.lock()?;
        let row: Option<(i64, String, String)> = conn
            .query_row(
                "SELECT id, username, password_hash FROM users WHERE username = ?1",
                [username],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        let Some((id, username, hash)) = row else {
            return Ok(None);
        };

        if verify_password(password, &hash)? {
            Ok(Some(AuthUser { id, username }))
        } else {
            Ok(None)
        }
    }

    pub fn create_session(&self, user_id: i64) -> Result<String> {
        let conn = self.lock()?;
        cleanup_sessions(&conn)?;

        let mut bytes = [0u8; 32];
        TokenRng.fill_bytes(&mut bytes);
        let token = hex::encode(bytes);
        let expires_at = now() + SESSION_TTL_SECONDS;

        conn.execute(
            "INSERT INTO sessions (token_hash, user_id, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![hash_token(&token), user_id, now(), expires_at],
        )?;

        Ok(token)
    }

    pub fn user_for_session(&self, token: &str) -> Result<Option<AuthUser>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT u.id, u.username
             FROM sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1 AND s.expires_at > ?2",
            params![hash_token(token), now()],
            |row| {
                Ok(AuthUser {
                    id: row.get(0)?,
                    username: row.get(1)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn delete_session(&self, token: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM sessions WHERE token_hash = ?1",
            [hash_token(token)],
        )?;
        Ok(())
    }

    /// Returns `false` when the current password does not match.
    pub fn change_password(&self, user_id: i64, current: &str, new: &str) -> Result<bool> {
        let conn = self.lock()?;
        let hash: Option<String> = conn
            .query_row(
                "SELECT password_hash FROM users WHERE id = ?1",
                [user_id],
                |row| row.get(0),
            )
            .optional()?;

        let Some(hash) = hash else {
            return Ok(false);
        };

        if !verify_password(current, &hash)? {
            return Ok(false);
        }

        let new_hash = hash_password(new)?;
        conn.execute(
            "UPDATE users SET password_hash = ?1 WHERE id = ?2",
            params![new_hash, user_id],
        )?;
        conn.execute("DELETE FROM sessions WHERE user_id = ?1", [user_id])?;
        Ok(true)
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > 2 {
        bail!("database schema is newer than this server");
    }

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
    )?;

    // Upgrade v1 databases that predate the multi-platform source column.
    let has_source = {
        let mut statement = conn.prepare("PRAGMA table_info(projects)")?;
        let columns = statement.query_map([], |row| row.get::<_, String>(1))?;
        let mut found = false;
        for column in columns {
            if column? == "source" {
                found = true;
                break;
            }
        }
        found
    };

    if !has_source {
        conn.execute(
            "ALTER TABLE projects ADD COLUMN source TEXT NOT NULL DEFAULT 'github'",
            [],
        )?;
    }

    if version < 2 {
        conn.execute_batch("PRAGMA user_version = 2;")?;
    }

    Ok(())
}

fn seed_content(conn: &mut Connection) -> Result<()> {
    let project_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))?;

    if project_count == 0 {
        let tx = conn.transaction()?;
        for project in seed::projects() {
            let input = ProjectInput::from(&project);
            insert_project(&tx, &input, &project.id, project.sort)?;
        }
        tx.commit()?;
    }

    let site_count: i64 = conn.query_row("SELECT COUNT(*) FROM site", [], |row| row.get(0))?;
    if site_count == 0 {
        let content = serde_json::to_string(&seed::site_content())?;
        conn.execute(
            "INSERT INTO site (id, content, updated_at) VALUES (1, ?1, ?2)",
            params![content, now()],
        )?;
    }

    Ok(())
}

fn ensure_admin(
    conn: &Connection,
    username: &str,
    password: Option<&str>,
) -> Result<Option<String>> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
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
    )?;

    Ok(if generated { Some(password) } else { None })
}

fn cleanup_sessions(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", [now()])?;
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

fn unique_slug(conn: &Connection, base: &str) -> rusqlite::Result<String> {
    let base = if base.is_empty() { "project" } else { base };
    let mut candidate = base.to_string();
    let mut counter = 2;

    loop {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
            [&candidate],
            |row| row.get(0),
        )?;

        if !exists {
            return Ok(candidate);
        }

        candidate = format!("{base}-{counter}");
        counter += 1;
    }
}

fn insert_project(
    conn: &Connection,
    input: &ProjectInput,
    id: &str,
    sort: i32,
) -> rusqlite::Result<()> {
    let timestamp = now();
    conn.execute(
        "INSERT INTO projects (
            id, name, year, language, summary_en, summary_fi, topics,
            url, homepage, stars, featured, published, kind, source, sort,
            created_at, updated_at
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17
         )",
        params![
            id,
            input.name.trim(),
            input.year as i64,
            input.language.trim(),
            input.summary.en.trim(),
            input.summary.fi.trim(),
            serde_json::to_string(&input.topics).unwrap_or_else(|_| "[]".into()),
            input.url.trim(),
            input
                .homepage
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            input.stars as i64,
            input.featured as i64,
            input.published as i64,
            input.kind.as_str(),
            input.source.as_str(),
            sort,
            timestamp,
            timestamp,
        ],
    )?;
    Ok(())
}

fn project_from_row(row: &Row<'_>) -> rusqlite::Result<Project> {
    let topics_json: String = row.get("topics")?;
    let topics: Vec<String> = serde_json::from_str(&topics_json).unwrap_or_default();
    let kind: String = row.get("kind")?;
    let source: String = row.get("source")?;
    let year: i64 = row.get("year")?;
    let stars: i64 = row.get("stars")?;

    Ok(Project {
        id: row.get("id")?,
        name: row.get("name")?,
        year: year as u16,
        language: row.get("language")?,
        summary: portfolio_shared::Localized {
            en: row.get("summary_en")?,
            fi: row.get("summary_fi")?,
        },
        topics,
        url: row.get("url")?,
        homepage: row.get("homepage")?,
        stars: stars.max(0) as u32,
        featured: row.get::<_, i64>("featured")? != 0,
        published: row.get::<_, i64>("published")? != 0,
        kind: portfolio_shared::ProjectKind::from_db(&kind),
        source: portfolio_shared::ProjectSource::from_db(&source),
        sort: row.get("sort")?,
    })
}

fn list_projects_with(conn: &Connection, published_only: bool) -> Result<Vec<Project>> {
    let sql = if published_only {
        "SELECT * FROM projects WHERE published = 1 ORDER BY sort ASC, name ASC"
    } else {
        "SELECT * FROM projects ORDER BY sort ASC, name ASC"
    };

    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], project_from_row)?;
    let mut projects = Vec::new();
    for row in rows {
        projects.push(row?);
    }
    Ok(projects)
}

fn get_project_with(conn: &Connection, id: &str) -> Result<Option<Project>> {
    conn.query_row(
        "SELECT * FROM projects WHERE id = ?1",
        [id],
        project_from_row,
    )
    .optional()
    .map_err(Into::into)
}

fn get_site_with(conn: &Connection) -> Result<SiteContent> {
    let json: String = conn.query_row("SELECT content FROM site WHERE id = 1", [], |row| {
        row.get(0)
    })?;
    serde_json::from_str(&json).context("parsing site content")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().expect("temp dir");
        let (db, generated) = Db::open(
            &dir.path().join("test.db"),
            "admin",
            Some("correct horse battery staple"),
        )
        .expect("open db");
        assert!(generated.is_none());
        (dir, db)
    }

    #[test]
    fn seeds_projects_and_site() {
        let (_dir, db) = temp_db();
        let all = db.list_projects(false).expect("projects");
        let published = db.list_projects(true).expect("published");
        assert!(all.len() >= 20);
        assert!(published.len() < all.len());
        assert!(all.iter().any(|p| p.featured));
        assert!(all
            .iter()
            .any(|p| p.source == portfolio_shared::ProjectSource::GitLab));

        let site = db.get_site().expect("site");
        assert_eq!(site.handle, "jiiihpeeh");
    }

    #[test]
    fn project_crud_and_reorder() {
        let (_dir, db) = temp_db();
        let mut input = ProjectInput::from(&seed::projects()[0]);
        input.name = "Test Project".into();
        input.published = false;

        let created = db.create_project(&input).expect("create");
        assert_eq!(created.id, "test-project");
        assert!(!created.published);

        input.name = "Test Project Renamed".into();
        input.published = true;
        let updated = db
            .update_project("test-project", &input)
            .expect("update")
            .expect("exists");
        assert_eq!(updated.name, "Test Project Renamed");
        assert!(updated.published);

        let mut ids: Vec<String> = db
            .list_projects(false)
            .expect("list")
            .into_iter()
            .map(|p| p.id)
            .collect();
        let first = ids.remove(0);
        ids.push(first);
        db.reorder_projects(&ids).expect("reorder");
        let reordered = db.list_projects(false).expect("list");
        assert_eq!(
            reordered.last().map(|p| p.id.as_str()),
            Some(ids.last().unwrap().as_str())
        );

        assert!(db.delete_project("test-project").expect("delete"));
        assert!(db.get_project("test-project").expect("get").is_none());
    }

    #[test]
    fn login_sessions_and_password_change() {
        let (_dir, db) = temp_db();
        assert!(db
            .verify_login("admin", "wrong password")
            .expect("login")
            .is_none());

        let user = db
            .verify_login("admin", "correct horse battery staple")
            .expect("login")
            .expect("user");

        let token = db.create_session(user.id).expect("session");
        let session_user = db
            .user_for_session(&token)
            .expect("lookup")
            .expect("session user");
        assert_eq!(session_user.username, "admin");

        assert!(!db
            .change_password(user.id, "nope", "a-new-long-password")
            .expect("change"));
        assert!(db
            .change_password(
                user.id,
                "correct horse battery staple",
                "a-new-long-password"
            )
            .expect("change"));
        assert!(!db
            .change_password(
                user.id,
                "correct horse battery staple",
                "another-long-password"
            )
            .expect("change"));
        assert!(db.user_for_session(&token).expect("lookup").is_none());

        assert!(db
            .verify_login("admin", "a-new-long-password")
            .expect("login")
            .is_some());
    }

    #[test]
    fn site_copy_can_be_updated() {
        let (_dir, db) = temp_db();
        let mut site = db.get_site().expect("site");
        site.display_name = "Someone".into();
        let saved = db.update_site(&site).expect("save");
        assert_eq!(saved.display_name, "Someone");
        assert_eq!(db.get_site().expect("site").display_name, "Someone");
    }

    #[test]
    fn short_first_run_password_is_rejected() {
        let dir = tempfile::tempdir().expect("temp dir");
        let result = Db::open(&dir.path().join("short.db"), "admin", Some("short"));
        assert!(result.is_err());
        assert!(result
            .err()
            .expect("error")
            .to_string()
            .contains("at least 12"));
    }

    #[cfg(unix)]
    #[test]
    fn database_permissions_are_restricted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("temp dir");
        let database_dir = dir.path().join("nested");
        let database_path = database_dir.join("test.db");
        let (_db, _) =
            Db::open(&database_path, "admin", Some("a-long-enough-password")).expect("open db");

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
