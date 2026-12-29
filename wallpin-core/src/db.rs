use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPublic {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub bio: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wallpaper {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub author: String,
    pub kind: String,
    pub source: String,
    pub workshop_id: String,
    pub plugin_id: String,
    pub file_path: String,
    pub thumb_path: String,
    pub tags: Vec<String>,
    pub resolution: String,
    pub aspect_ratio: String,
    pub orientation: String,
    pub format: String,
    pub file_size: i64,
    pub fps: f64,
    pub duration_sec: f64,
    pub codec: String,
    pub rating: String,
    #[serde(default)]
    pub file_hash: String,
    #[serde(default)]
    pub author_url: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub quality_tier: String,
    #[serde(default)]
    pub is_original: bool,
    pub likes: i64,
    pub is_liked: bool,
    pub downloads: i64,
    #[serde(default)]
    pub score_avg: f64,
    #[serde(default)]
    pub score_votes: i64,
    pub created_at: String,
    #[serde(default)]
    pub thumb_url: String,
    #[serde(default)]
    pub file_url: String,
    #[serde(default)]
    pub file_size_human: String,
    #[serde(default)]
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub board_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: i64,
    pub author: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub item_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub interval_min: i64,
    pub item_ids: Vec<i64>,
    pub item_count: i64,
    pub last_index: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub entry: String,
    pub args: Vec<String>,
    pub manifest_json: Value,
    pub dir_path: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TagCount {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatorSummary {
    pub name: String,
    pub bio: String,
    pub uploads: usize,
    pub total_likes: i64,
    pub total_downloads: i64,
    pub total_votes: i64,
    pub avg_score: f64,
    pub top_wallpapers: Vec<Wallpaper>,
}

#[derive(Debug, Clone, Default)]
pub struct WallpaperExtra {
    pub resolution: String,
    pub aspect_ratio: String,
    pub orientation: String,
    pub format: String,
    pub file_size: i64,
    pub fps: f64,
    pub duration_sec: f64,
    pub codec: String,
    pub rating: String,
    pub author_url: String,
    pub source_url: String,
    pub license: String,
    pub quality_tier: String,
    pub is_original: bool,
}

pub struct Database {
    pub data_dir: PathBuf,
    pub uploads_dir: PathBuf,
    pub thumbs_dir: PathBuf,
    pub extracted_dir: PathBuf,
    pub plugins_dir: PathBuf,
    conn: Mutex<Connection>,
}

fn hash_password(salt: &str, password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(password.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Database {
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        let uploads_dir = data_dir.join("uploads");
        let thumbs_dir = data_dir.join("thumbs");
        let extracted_dir = data_dir.join("workshop_extracted");
        let plugins_dir = data_dir.join("plugins");

        for d in [&data_dir, &uploads_dir, &thumbs_dir, &extracted_dir, &plugins_dir] {
            let _ = fs::create_dir_all(d);
        }

        let conn = Connection::open(data_dir.join("wallpin.db"))?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;

        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT NOT NULL UNIQUE,
                display_name TEXT NOT NULL,
                password_hash TEXT NOT NULL,
                salt TEXT NOT NULL,
                bio TEXT DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                user_id INTEGER NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS wallpapers (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                description TEXT DEFAULT '',
                author TEXT DEFAULT 'Comunidad',
                kind TEXT NOT NULL,
                source TEXT NOT NULL DEFAULT 'community',
                workshop_id TEXT DEFAULT '',
                plugin_id TEXT DEFAULT '',
                file_path TEXT NOT NULL,
                thumb_path TEXT DEFAULT '',
                tags TEXT DEFAULT '[]',
                resolution TEXT DEFAULT '',
                aspect_ratio TEXT DEFAULT '16:9',
                orientation TEXT DEFAULT 'landscape',
                format TEXT DEFAULT '',
                file_size INTEGER NOT NULL DEFAULT 0,
                fps REAL NOT NULL DEFAULT 0,
                duration_sec REAL NOT NULL DEFAULT 0,
                codec TEXT DEFAULT '',
                rating TEXT DEFAULT 'everyone',
                file_hash TEXT DEFAULT '',
                likes INTEGER NOT NULL DEFAULT 0,
                is_liked INTEGER NOT NULL DEFAULT 0,
                downloads INTEGER NOT NULL DEFAULT 0,
                score_sum INTEGER NOT NULL DEFAULT 0,
                score_votes INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS boards (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                description TEXT DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS board_items (
                board_id INTEGER NOT NULL,
                wallpaper_id INTEGER NOT NULL,
                PRIMARY KEY (board_id, wallpaper_id),
                FOREIGN KEY (board_id) REFERENCES boards(id) ON DELETE CASCADE,
                FOREIGN KEY (wallpaper_id) REFERENCES wallpapers(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS comments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                wallpaper_id INTEGER NOT NULL,
                author TEXT NOT NULL DEFAULT 'Usuario',
                body TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                FOREIGN KEY (wallpaper_id) REFERENCES wallpapers(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS plugins (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                version TEXT NOT NULL DEFAULT '1.0.0',
                author TEXT NOT NULL DEFAULT 'Comunidad',
                description TEXT DEFAULT '',
                entry TEXT NOT NULL,
                args_json TEXT DEFAULT '[]',
                manifest_json TEXT DEFAULT '{}',
                dir_path TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                interval_min INTEGER NOT NULL DEFAULT 30,
                last_index INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS playlist_items (
                playlist_id INTEGER NOT NULL,
                wallpaper_id INTEGER NOT NULL,
                position INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (playlist_id, wallpaper_id),
                FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                FOREIGN KEY (wallpaper_id) REFERENCES wallpapers(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS wallpaper_ratings (
                voter_key TEXT NOT NULL,
                wallpaper_id INTEGER NOT NULL,
                score INTEGER NOT NULL,
                PRIMARY KEY (voter_key, wallpaper_id),
                FOREIGN KEY (wallpaper_id) REFERENCES wallpapers(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;

        // Migraciones seguras para bases de datos creadas en v2.3.1.0
        for sql in [
            "ALTER TABLE wallpapers ADD COLUMN orientation TEXT DEFAULT 'landscape'",
            "ALTER TABLE wallpapers ADD COLUMN format TEXT DEFAULT ''",
            "ALTER TABLE wallpapers ADD COLUMN file_size INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE wallpapers ADD COLUMN fps REAL NOT NULL DEFAULT 0",
            "ALTER TABLE wallpapers ADD COLUMN duration_sec REAL NOT NULL DEFAULT 0",
            "ALTER TABLE wallpapers ADD COLUMN codec TEXT DEFAULT ''",
            "ALTER TABLE wallpapers ADD COLUMN rating TEXT DEFAULT 'everyone'",
            "ALTER TABLE wallpapers ADD COLUMN score_sum INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE wallpapers ADD COLUMN score_votes INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE wallpapers ADD COLUMN file_hash TEXT DEFAULT ''",
            "ALTER TABLE wallpapers ADD COLUMN author_url TEXT DEFAULT ''",
            "ALTER TABLE wallpapers ADD COLUMN source_url TEXT DEFAULT ''",
            "ALTER TABLE wallpapers ADD COLUMN license TEXT DEFAULT ''",
            "ALTER TABLE wallpapers ADD COLUMN quality_tier TEXT DEFAULT ''",
            "ALTER TABLE wallpapers ADD COLUMN is_original INTEGER NOT NULL DEFAULT 0",
        ] {
            let _ = conn.execute(sql, []);
        }

        conn.execute(
            "INSERT OR IGNORE INTO boards (name, description) VALUES (?1, ?2)",
            params!["Favoritos", "Tus fondos guardados"],
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO boards (name, description) VALUES (?1, ?2)",
            params!["Setup Nocturno", "Estética oscura, cyberpunk y minimalista"],
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO playlists (name, interval_min) VALUES (?1, ?2)",
            params!["Rotación Diaria", 30],
        )?;

        for (k, v) in default_settings() {
            conn.execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
                params![k, v.to_string()],
            )?;
        }

        Ok(Self {
            data_dir,
            uploads_dir,
            thumbs_dir,
            extracted_dir,
            plugins_dir,
            conn: Mutex::new(conn),
        })
    }

    // ---- Cuentas / Sesiones ----

    pub fn register_user(&self, username: &str, display_name: &str, password: &str, bio: &str) -> std::result::Result<(UserPublic, String), String> {
        let uname = username.trim().to_lowercase();
        if uname.len() < 3 {
            return Err("El usuario debe tener al menos 3 caracteres.".into());
        }
        if password.len() < 6 {
            return Err("La contraseña debe tener al menos 6 caracteres.".into());
        }
        let dname = if display_name.trim().is_empty() { uname.clone() } else { display_name.trim().to_string() };
        let salt = Uuid::new_v4().simple().to_string();
        let phash = hash_password(&salt, password);
        let token = Uuid::new_v4().to_string();

        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO users (username, display_name, password_hash, salt, bio) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![uname, dname, phash, salt, bio.trim()],
        )
        .map_err(|_| "Ese nombre de usuario ya existe.".to_string())?;
        let uid = conn.last_insert_rowid();
        let _ = conn.execute(
            "INSERT INTO sessions (token, user_id) VALUES (?1, ?2)",
            params![token, uid],
        );
        let user = conn
            .query_row(
                "SELECT id, username, display_name, bio, created_at FROM users WHERE id = ?1",
                params![uid],
                |r| Ok(UserPublic { id: r.get(0)?, username: r.get(1)?, display_name: r.get(2)?, bio: r.get(3)?, created_at: r.get(4)? }),
            )
            .map_err(|_| "Error al leer usuario.".to_string())?;
        Ok((user, token))
    }

    pub fn login_user(&self, username: &str, password: &str) -> std::result::Result<(UserPublic, String), String> {
        let uname = username.trim().to_lowercase();
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT id, username, display_name, bio, created_at, password_hash, salt FROM users WHERE username = ?1",
                params![uname],
                |r| {
                    Ok((
                        UserPublic {
                            id: r.get(0)?,
                            username: r.get(1)?,
                            display_name: r.get(2)?,
                            bio: r.get(3)?,
                            created_at: r.get(4)?,
                        },
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                    ))
                },
            )
            .map_err(|_| "Usuario o contraseña incorrectos.".to_string())?;

        if hash_password(&row.2, password) != row.1 {
            return Err("Usuario o contraseña incorrectos.".into());
        }
        let token = Uuid::new_v4().to_string();
        let _ = conn.execute(
            "INSERT INTO sessions (token, user_id) VALUES (?1, ?2)",
            params![token, row.0.id],
        );
        Ok((row.0, token))
    }

    pub fn get_user_by_token(&self, token: &str) -> Option<UserPublic> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT u.id, u.username, u.display_name, u.bio, u.created_at \
             FROM sessions s INNER JOIN users u ON u.id = s.user_id WHERE s.token = ?1",
            params![token],
            |r| Ok(UserPublic { id: r.get(0)?, username: r.get(1)?, display_name: r.get(2)?, bio: r.get(3)?, created_at: r.get(4)? }),
        )
        .ok()
    }

    pub fn logout_token(&self, token: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM sessions WHERE token = ?1", params![token]);
    }

    // ---- Ajustes ----

    pub fn get_settings(&self) -> HashMap<String, Value> {
        let mut map = default_settings();
        let conn = self.conn.lock().unwrap();
        if let Ok(mut stmt) = conn.prepare("SELECT key, value FROM settings") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                for pair in rows.flatten() {
                    if let Ok(v) = serde_json::from_str::<Value>(&pair.1) {
                        map.insert(pair.0, v);
                    }
                }
            }
        }
        map
    }

    pub fn update_settings(&self, updates: HashMap<String, Value>) -> HashMap<String, Value> {
        let allowed = default_settings();
        let conn = self.conn.lock().unwrap();
        for (k, v) in updates {
            if allowed.contains_key(&k) {
                let _ = conn.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, v.to_string()],
                );
            }
        }
        drop(conn);
        self.get_settings()
    }

    fn decorate(mut w: Wallpaper) -> Wallpaper {
        w.thumb_url = if !w.thumb_path.is_empty() {
            format!("/api/media/thumb/{}", w.id)
        } else {
            format!("/api/media/file/{}", w.id)
        };
        w.file_url = format!("/api/media/file/{}", w.id);
        w.file_size_human = crate::media::format_bytes(w.file_size.max(0) as u64);
        w
    }

    fn row_to_wallpaper(r: &rusqlite::Row<'_>) -> rusqlite::Result<Wallpaper> {
        let tags_str: String = r.get("tags")?;
        Ok(Wallpaper {
            id: r.get("id")?,
            title: r.get("title")?,
            description: r.get("description")?,
            author: r.get("author")?,
            kind: r.get("kind")?,
            source: r.get("source")?,
            workshop_id: r.get("workshop_id")?,
            plugin_id: r.get("plugin_id")?,
            file_path: r.get("file_path")?,
            thumb_path: r.get("thumb_path")?,
            tags: serde_json::from_str(&tags_str).unwrap_or_default(),
            resolution: r.get("resolution")?,
            aspect_ratio: r.get("aspect_ratio")?,
            orientation: r.get("orientation").unwrap_or_else(|_| "landscape".into()),
            format: r.get("format").unwrap_or_default(),
            file_size: r.get("file_size").unwrap_or(0),
            fps: r.get("fps").unwrap_or(0.0),
            duration_sec: r.get("duration_sec").unwrap_or(0.0),
            codec: r.get("codec").unwrap_or_default(),
            rating: r.get("rating").unwrap_or_else(|_| "everyone".into()),
            file_hash: r.get("file_hash").unwrap_or_default(),
            author_url: r.get("author_url").unwrap_or_default(),
            source_url: r.get("source_url").unwrap_or_default(),
            license: r.get("license").unwrap_or_default(),
            quality_tier: r.get("quality_tier").unwrap_or_default(),
            is_original: r.get::<_, i64>("is_original").unwrap_or(0) != 0,
            likes: r.get("likes")?,
            is_liked: r.get::<_, i64>("is_liked")? != 0,
            downloads: r.get("downloads")?,
            score_avg: {
                let s: i64 = r.get("score_sum").unwrap_or(0);
                let v: i64 = r.get("score_votes").unwrap_or(0);
                if v > 0 { ((s as f64 / v as f64) * 10.0).round() / 10.0 } else { 0.0 }
            },
            score_votes: r.get("score_votes").unwrap_or(0),
            created_at: r.get("created_at")?,
            thumb_url: String::new(),
            file_url: String::new(),
            file_size_human: String::new(),
            comments: vec![],
            board_ids: vec![],
        })
    }

    pub fn list_wallpapers(
        &self,
        q: &str,
        kind: &str,
        tag: &str,
        source: &str,
        sort: &str,
        board_id: Option<i64>,
    ) -> Vec<Wallpaper> {
        self.list_wallpapers_filtered(q, kind, tag, source, sort, board_id, "", "")
    }

    #[allow(clippy::too_many_arguments)]
    pub fn list_wallpapers_filtered(
        &self,
        q: &str,
        kind: &str,
        tag: &str,
        source: &str,
        sort: &str,
        board_id: Option<i64>,
        orientation: &str,
        rating: &str,
    ) -> Vec<Wallpaper> {
        self.list_wallpapers_v2(q, kind, tag, source, sort, board_id, orientation, rating, "")
    }

    #[allow(clippy::too_many_arguments)]
    pub fn list_wallpapers_v2(
        &self,
        q: &str,
        kind: &str,
        tag: &str,
        source: &str,
        sort: &str,
        board_id: Option<i64>,
        orientation: &str,
        rating: &str,
        resolution: &str,
    ) -> Vec<Wallpaper> {
        let conn = self.conn.lock().unwrap();
        let mut clauses = Vec::new();
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        let mut join = "";

        if let Some(bid) = board_id {
            join = "INNER JOIN board_items bi ON bi.wallpaper_id = w.id";
            clauses.push("bi.board_id = ?");
            args.push(bid.into());
        }
        if kind == "animated" {
            clauses.push("w.kind IN ('animated', 'scene', 'video', 'web', 'plugin')");
        } else if !kind.is_empty() && kind != "all" {
            clauses.push("w.kind = ?");
            args.push(kind.to_string().into());
        }
        if !source.is_empty() && source != "all" {
            clauses.push("w.source = ?");
            args.push(source.to_string().into());
        }
        if !orientation.is_empty() && orientation != "all" {
            if orientation == "4k" {
                clauses.push("(w.resolution LIKE '3840%' OR w.resolution LIKE '4096%')");
            } else {
                clauses.push("w.orientation = ?");
                args.push(orientation.to_string().into());
            }
        }
        if !rating.is_empty() && rating != "all" {
            clauses.push("w.rating = ?");
            args.push(rating.to_string().into());
        }
        if !resolution.is_empty() && resolution != "all" {
            let norm = resolution.trim().to_lowercase().replace('×', "x");
            clauses.push("REPLACE(LOWER(w.resolution), '×', 'x') = ?");
            args.push(norm.into());
        }
        if !q.trim().is_empty() {
            let pat = format!("%{}%", q.trim());
            clauses.push("(w.title LIKE ? OR w.description LIKE ? OR w.author LIKE ? OR w.tags LIKE ? OR w.format LIKE ?)");
            for _ in 0..5 {
                args.push(pat.clone().into());
            }
        }
        if !tag.trim().is_empty() {
            clauses.push("LOWER(w.tags) LIKE ?");
            args.push(format!("%\"{}\"%", tag.trim().to_lowercase()).into());
        }

        let where_sql = if clauses.is_empty() { String::new() } else { format!("WHERE {}", clauses.join(" AND ")) };
        let order_sql = match sort {
            "popular" => "w.likes DESC, w.id DESC",
            "downloads" => "w.downloads DESC, w.id DESC",
            "largest" => "w.file_size DESC, w.id DESC",
            "fps" => "w.fps DESC, w.id DESC",
            "score" => "CASE WHEN w.score_votes > 0 THEN CAST(w.score_sum AS REAL) / w.score_votes ELSE 0 END DESC, w.score_votes DESC, w.id DESC",
            _ => "w.id DESC",
        };

        let sql = format!("SELECT w.* FROM wallpapers w {join} {where_sql} ORDER BY {order_sql}");
        let mut stmt = match conn.prepare(&sql) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let rows = stmt.query_map(rusqlite::params_from_iter(args), Self::row_to_wallpaper);
        rows.map(|it| it.flatten().map(Self::decorate).collect())
            .unwrap_or_default()
    }

    pub fn get_wallpaper(&self, id: i64) -> Option<Wallpaper> {
        let conn = self.conn.lock().unwrap();
        let mut w = conn
            .query_row("SELECT * FROM wallpapers WHERE id = ?1", params![id], Self::row_to_wallpaper)
            .ok()?;

        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, author, body, created_at FROM comments WHERE wallpaper_id = ?1 ORDER BY id DESC",
        ) {
            if let Ok(iter) = stmt.query_map(params![id], |r| {
                Ok(Comment { id: r.get(0)?, author: r.get(1)?, body: r.get(2)?, created_at: r.get(3)? })
            }) {
                w.comments = iter.flatten().collect();
            }
        }
        if let Ok(mut stmt) = conn.prepare("SELECT board_id FROM board_items WHERE wallpaper_id = ?1") {
            if let Ok(iter) = stmt.query_map(params![id], |r| r.get::<_, i64>(0)) {
                w.board_ids = iter.flatten().collect();
            }
        }
        Some(Self::decorate(w))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_wallpaper(
        &self,
        title: &str,
        description: &str,
        author: &str,
        kind: &str,
        source: &str,
        workshop_id: &str,
        plugin_id: &str,
        file_path: &str,
        thumb_path: &str,
        tags: &[String],
        resolution: &str,
        aspect_ratio: &str,
    ) -> Result<i64> {
        self.insert_wallpaper_full(
            title,
            description,
            author,
            kind,
            source,
            workshop_id,
            plugin_id,
            file_path,
            thumb_path,
            tags,
            WallpaperExtra {
                resolution: resolution.into(),
                aspect_ratio: aspect_ratio.into(),
                orientation: "landscape".into(),
                rating: "everyone".into(),
                ..Default::default()
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_wallpaper_full(
        &self,
        title: &str,
        description: &str,
        author: &str,
        kind: &str,
        source: &str,
        workshop_id: &str,
        plugin_id: &str,
        file_path: &str,
        thumb_path: &str,
        tags: &[String],
        extra: WallpaperExtra,
    ) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".into());
        let rating = if ["everyone", "questionable", "mature"].contains(&extra.rating.as_str()) {
            extra.rating
        } else {
            "everyone".into()
        };
        conn.execute(
            "INSERT INTO wallpapers (title, description, author, kind, source, workshop_id, plugin_id, file_path, thumb_path, tags, resolution, aspect_ratio, orientation, format, file_size, fps, duration_sec, codec, rating, author_url, source_url, license, quality_tier, is_original) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
            params![
                title.trim(),
                description.trim(),
                if author.trim().is_empty() { "Comunidad" } else { author.trim() },
                kind,
                source,
                workshop_id,
                plugin_id,
                file_path,
                thumb_path,
                tags_json,
                extra.resolution,
                if extra.aspect_ratio.is_empty() { "16:9" } else { &extra.aspect_ratio },
                if extra.orientation.is_empty() { "landscape" } else { &extra.orientation },
                extra.format,
                extra.file_size,
                extra.fps,
                extra.duration_sec,
                extra.codec,
                rating,
                extra.author_url.trim(),
                extra.source_url.trim(),
                extra.license.trim(),
                extra.quality_tier.trim(),
                if extra.is_original { 1 } else { 0 }
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn exists_workshop(&self, workshop_id: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.query_row("SELECT 1 FROM wallpapers WHERE workshop_id = ?1 LIMIT 1", params![workshop_id], |_| Ok(true))
            .unwrap_or(false)
    }

    pub fn delete_wallpaper(&self, id: i64) -> Option<Wallpaper> {
        let wp = self.get_wallpaper(id)?;
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM wallpapers WHERE id = ?1", params![id]);
        Some(wp)
    }

    pub fn toggle_like(&self, id: i64) -> Option<Wallpaper> {
        {
            let conn = self.conn.lock().unwrap();
            let (likes, liked): (i64, i64) = conn
                .query_row("SELECT likes, is_liked FROM wallpapers WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
                .ok()?;
            let new_liked = if liked == 0 { 1 } else { 0 };
            let new_likes = (likes + if new_liked == 1 { 1 } else { -1 }).max(0);
            let _ = conn.execute("UPDATE wallpapers SET is_liked = ?1, likes = ?2 WHERE id = ?3", params![new_liked, new_likes, id]);
        }
        self.get_wallpaper(id)
    }

    pub fn increment_downloads(&self, id: i64) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("UPDATE wallpapers SET downloads = downloads + 1 WHERE id = ?1", params![id]);
    }

    pub fn add_comment(&self, wallpaper_id: i64, author: &str, body: &str) -> Result<Comment> {
        let conn = self.conn.lock().unwrap();
        let who = if author.trim().is_empty() { "Usuario" } else { author.trim() };
        conn.execute("INSERT INTO comments (wallpaper_id, author, body) VALUES (?1, ?2, ?3)", params![wallpaper_id, who, body.trim()])?;
        let cid = conn.last_insert_rowid();
        conn.query_row("SELECT id, author, body, created_at FROM comments WHERE id = ?1", params![cid], |r| {
            Ok(Comment { id: r.get(0)?, author: r.get(1)?, body: r.get(2)?, created_at: r.get(3)? })
        })
    }

    pub fn list_boards(&self) -> Vec<Board> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT b.id, b.name, b.description, COUNT(bi.wallpaper_id) \
             FROM boards b LEFT JOIN board_items bi ON bi.board_id = b.id \
             GROUP BY b.id ORDER BY b.id ASC",
        ) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        stmt.query_map([], |r| Ok(Board { id: r.get(0)?, name: r.get(1)?, description: r.get(2)?, item_count: r.get(3)? }))
            .map(|it| it.flatten().collect())
            .unwrap_or_default()
    }

    pub fn create_board(&self, name: &str, description: &str) -> Result<Board> {
        let conn = self.conn.lock().unwrap();
        conn.execute("INSERT INTO boards (name, description) VALUES (?1, ?2)", params![name.trim(), description.trim()])?;
        Ok(Board { id: conn.last_insert_rowid(), name: name.trim().into(), description: description.trim().into(), item_count: 0 })
    }

    pub fn toggle_board_item(&self, board_id: i64, wallpaper_id: i64) -> bool {
        let conn = self.conn.lock().unwrap();
        let exists: bool = conn
            .query_row("SELECT 1 FROM board_items WHERE board_id = ?1 AND wallpaper_id = ?2", params![board_id, wallpaper_id], |_| Ok(true))
            .unwrap_or(false);
        if exists {
            let _ = conn.execute("DELETE FROM board_items WHERE board_id = ?1 AND wallpaper_id = ?2", params![board_id, wallpaper_id]);
            false
        } else {
            let _ = conn.execute("INSERT INTO board_items (board_id, wallpaper_id) VALUES (?1, ?2)", params![board_id, wallpaper_id]);
            true
        }
    }

    pub fn upsert_plugin(&self, p: &PluginRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO plugins (id, name, version, author, description, entry, args_json, manifest_json, dir_path, enabled) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, version=excluded.version, author=excluded.author, \
             description=excluded.description, entry=excluded.entry, args_json=excluded.args_json, \
             manifest_json=excluded.manifest_json, dir_path=excluded.dir_path",
            params![
                p.id, p.name, p.version, p.author, p.description, p.entry,
                serde_json::to_string(&p.args).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&p.manifest_json).unwrap_or_else(|_| "{}".into()),
                p.dir_path, if p.enabled { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn list_plugins(&self) -> Vec<PluginRecord> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare("SELECT id, name, version, author, description, entry, args_json, manifest_json, dir_path, enabled FROM plugins ORDER BY name ASC") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        stmt.query_map([], |r| {
            let args_str: String = r.get(6)?;
            let man_str: String = r.get(7)?;
            Ok(PluginRecord {
                id: r.get(0)?, name: r.get(1)?, version: r.get(2)?, author: r.get(3)?,
                description: r.get(4)?, entry: r.get(5)?,
                args: serde_json::from_str(&args_str).unwrap_or_default(),
                manifest_json: serde_json::from_str(&man_str).unwrap_or(Value::Object(Default::default())),
                dir_path: r.get(8)?, enabled: r.get::<_, i64>(9)? != 0,
            })
        })
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn get_plugin(&self, id: &str) -> Option<PluginRecord> {
        self.list_plugins().into_iter().find(|p| p.id == id)
    }

    pub fn toggle_plugin(&self, id: &str) -> Option<bool> {
        let conn = self.conn.lock().unwrap();
        let cur: i64 = conn
            .query_row("SELECT enabled FROM plugins WHERE id = ?1", params![id], |r| r.get(0))
            .ok()?;
        let next = if cur == 0 { 1 } else { 0 };
        let _ = conn.execute("UPDATE plugins SET enabled = ?1 WHERE id = ?2", params![next, id]);
        Some(next != 0)
    }

    pub fn delete_plugin(&self, id: &str) -> Option<PluginRecord> {
        let p = self.get_plugin(id)?;
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM plugins WHERE id = ?1", params![id]);
        let path = Path::new(&p.dir_path);
        if path.starts_with(&self.plugins_dir) && path.exists() {
            let _ = fs::remove_dir_all(path);
        }
        Some(p)
    }

    // ---- Playlists ----

    pub fn list_playlists(&self) -> Vec<Playlist> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare("SELECT id, name, interval_min, last_index FROM playlists ORDER BY id ASC") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let mut list: Vec<Playlist> = stmt
            .query_map([], |r| {
                Ok(Playlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    interval_min: r.get(2)?,
                    item_ids: vec![],
                    item_count: 0,
                    last_index: r.get(3)?,
                })
            })
            .map(|it| it.flatten().collect())
            .unwrap_or_default();

        for pl in &mut list {
            if let Ok(mut st) = conn.prepare("SELECT wallpaper_id FROM playlist_items WHERE playlist_id = ?1 ORDER BY position ASC, wallpaper_id ASC") {
                if let Ok(rows) = st.query_map(params![pl.id], |r| r.get::<_, i64>(0)) {
                    pl.item_ids = rows.flatten().collect();
                    pl.item_count = pl.item_ids.len() as i64;
                }
            }
        }
        list
    }

    pub fn create_playlist(&self, name: &str, interval_min: i64) -> Result<Playlist> {
        let conn = self.conn.lock().unwrap();
        let iv = interval_min.max(1);
        conn.execute(
            "INSERT INTO playlists (name, interval_min) VALUES (?1, ?2)",
            params![name.trim(), iv],
        )?;
        Ok(Playlist {
            id: conn.last_insert_rowid(),
            name: name.trim().into(),
            interval_min: iv,
            item_ids: vec![],
            item_count: 0,
            last_index: 0,
        })
    }

    pub fn delete_playlist(&self, id: i64) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    pub fn toggle_playlist_item(&self, playlist_id: i64, wallpaper_id: i64) -> bool {
        let conn = self.conn.lock().unwrap();
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM playlist_items WHERE playlist_id = ?1 AND wallpaper_id = ?2",
                params![playlist_id, wallpaper_id],
                |_| Ok(true),
            )
            .unwrap_or(false);
        if exists {
            let _ = conn.execute(
                "DELETE FROM playlist_items WHERE playlist_id = ?1 AND wallpaper_id = ?2",
                params![playlist_id, wallpaper_id],
            );
            false
        } else {
            let pos: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(position), 0) + 1 FROM playlist_items WHERE playlist_id = ?1",
                    params![playlist_id],
                    |r| r.get(0),
                )
                .unwrap_or(1);
            let _ = conn.execute(
                "INSERT INTO playlist_items (playlist_id, wallpaper_id, position) VALUES (?1, ?2, ?3)",
                params![playlist_id, wallpaper_id, pos],
            );
            true
        }
    }

    pub fn next_playlist_wallpaper(&self, playlist_id: i64) -> Option<Wallpaper> {
        let wid = {
            let conn = self.conn.lock().unwrap();
            let last_idx: i64 = conn
                .query_row("SELECT last_index FROM playlists WHERE id = ?1", params![playlist_id], |r| r.get(0))
                .ok()?;
            let mut st = conn.prepare("SELECT wallpaper_id FROM playlist_items WHERE playlist_id = ?1 ORDER BY position ASC, wallpaper_id ASC").ok()?;
            let ids: Vec<i64> = st.query_map(params![playlist_id], |r| r.get(0)).ok()?.flatten().collect();
            if ids.is_empty() {
                return None;
            }
            let next_idx = ((last_idx + 1) as usize) % ids.len();
            let _ = conn.execute("UPDATE playlists SET last_index = ?1 WHERE id = ?2", params![next_idx as i64, playlist_id]);
            ids[next_idx]
        };
        self.get_wallpaper(wid)
    }

    // ---- Calificación por Resonancia (◆ 1..5, sin estrellas) ----

    pub fn rate_wallpaper(&self, id: i64, score: i64) -> Option<Wallpaper> {
        self.rate_wallpaper_by(id, score, "local")
    }

    pub fn rate_wallpaper_by(&self, id: i64, score: i64, voter_key: &str) -> Option<Wallpaper> {
        let clamped = score.clamp(1, 5);
        {
            let conn = self.conn.lock().unwrap();
            let exists: bool = conn
                .query_row("SELECT 1 FROM wallpapers WHERE id = ?1", params![id], |_| Ok(true))
                .unwrap_or(false);
            if !exists {
                return None;
            }
            let _ = conn.execute(
                "INSERT INTO wallpaper_ratings (voter_key, wallpaper_id, score) VALUES (?1, ?2, ?3)                  ON CONFLICT(voter_key, wallpaper_id) DO UPDATE SET score = excluded.score",
                params![voter_key, id, clamped],
            );
            let (sum, votes): (i64, i64) = conn
                .query_row(
                    "SELECT COALESCE(SUM(score), 0), COUNT(*) FROM wallpaper_ratings WHERE wallpaper_id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or((clamped, 1));
            let _ = conn.execute(
                "UPDATE wallpapers SET score_sum = ?1, score_votes = ?2 WHERE id = ?3",
                params![sum, votes, id],
            );
        }
        self.get_wallpaper(id)
    }

    pub fn random_wallpaper(&self) -> Option<Wallpaper> {
        let id: i64 = {
            let conn = self.conn.lock().unwrap();
            conn.query_row("SELECT id FROM wallpapers ORDER BY RANDOM() LIMIT 1", [], |r| r.get(0))
                .ok()?
        };
        self.get_wallpaper(id)
    }

    pub fn related_wallpapers(&self, id: i64, limit: usize) -> Vec<Wallpaper> {
        let Some(base) = self.get_wallpaper(id) else { return vec![]; };
        let base_tags: std::collections::HashSet<String> = base.tags.iter().map(|t| t.to_lowercase()).collect();
        let all = self.list_wallpapers("", "all", "", "all", "popular", None);
        let mut scored: Vec<(usize, Wallpaper)> = all
            .into_iter()
            .filter(|w| w.id != id)
            .map(|w| {
                let shared = w.tags.iter().filter(|t| base_tags.contains(&t.to_lowercase())).count();
                let bonus = (if w.kind == base.kind { 2 } else { 0 })
                    + (if !base.resolution.is_empty() && w.resolution == base.resolution { 2 } else { 0 });
                (shared * 3 + bonus, w)
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.score_avg.partial_cmp(&a.1.score_avg).unwrap_or(std::cmp::Ordering::Equal)));
        scored.into_iter().take(limit).map(|(_, w)| w).collect()
    }

    // ---- Duplicados (SHA-256) & Perfiles de Creadores (v2.8.0.0) ----

    pub fn set_file_hash(&self, id: i64, hash: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("UPDATE wallpapers SET file_hash = ?1 WHERE id = ?2", params![hash, id]);
    }

    pub fn mark_duplicate_by_hash(&self, hash: &str) -> usize {
        let hash = hash.trim();
        if hash.is_empty() {
            return 0;
        }
        let rows = {
            let conn = self.conn.lock().unwrap();
            let Ok(mut stmt) = conn.prepare("SELECT id, tags FROM wallpapers WHERE file_hash = ?1") else {
                return 0;
            };
            stmt.query_map(params![hash], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
                .map(|rows| rows.flatten().collect::<Vec<_>>())
                .unwrap_or_default()
        };
        let mut marked = 0;
        for (id, tags_json) in rows {
            let mut tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
            if tags.iter().any(|tag| tag.eq_ignore_ascii_case("duplicado")) {
                continue;
            }
            tags.push("duplicado".into());
            let Ok(tags_json) = serde_json::to_string(&tags) else { continue };
            let conn = self.conn.lock().unwrap();
            if conn.execute("UPDATE wallpapers SET tags = ?1 WHERE id = ?2", params![tags_json, id]).is_ok() {
                marked += 1;
            }
        }
        marked
    }

    pub fn find_by_source_url(&self, source_url: &str) -> Option<Wallpaper> {
        let u = source_url.trim();
        if u.is_empty() { return None; }
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT w.*, 0 AS is_liked FROM wallpapers w WHERE w.source_url = ?1 LIMIT 1",
            params![u],
            Self::row_to_wallpaper,
        ).ok()
    }

    pub fn find_by_hash(&self, hash: &str) -> Option<Wallpaper> {
        if hash.trim().is_empty() {
            return None;
        }
        let id: i64 = {
            let conn = self.conn.lock().unwrap();
            conn.query_row(
                "SELECT id FROM wallpapers WHERE file_hash = ?1 LIMIT 1",
                params![hash.trim()],
                |r| r.get(0),
            )
            .ok()?
        };
        self.get_wallpaper(id)
    }

    pub fn list_creators(&self) -> Vec<CreatorSummary> {
        let all = self.list_wallpapers("", "all", "", "all", "score", None);
        let bios: HashMap<String, String> = {
            let conn = self.conn.lock().unwrap();
            let mut m = HashMap::new();
            if let Ok(mut st) = conn.prepare("SELECT display_name, bio FROM users") {
                if let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                    for pair in rows.flatten() {
                        m.insert(pair.0.to_lowercase(), pair.1);
                    }
                }
            }
            m
        };

        let mut grouped: HashMap<String, Vec<Wallpaper>> = HashMap::new();
        for w in all {
            grouped.entry(w.author.clone()).or_default().push(w);
        }

        let mut creators: Vec<CreatorSummary> = grouped
            .into_iter()
            .map(|(name, mut items)| {
                let uploads = items.len();
                let total_likes: i64 = items.iter().map(|w| w.likes).sum();
                let total_downloads: i64 = items.iter().map(|w| w.downloads).sum();
                let total_votes: i64 = items.iter().map(|w| w.score_votes).sum();
                let avg_score = if total_votes > 0 {
                    let weighted: f64 = items.iter().map(|w| w.score_avg * w.score_votes as f64).sum();
                    ((weighted / total_votes as f64) * 10.0).round() / 10.0
                } else {
                    0.0
                };
                items.sort_by(|a, b| {
                    b.score_avg
                        .partial_cmp(&a.score_avg)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| b.likes.cmp(&a.likes))
                });
                let bio = bios.get(&name.to_lowercase()).cloned().unwrap_or_default();
                CreatorSummary {
                    name,
                    bio,
                    uploads,
                    total_likes,
                    total_downloads,
                    total_votes,
                    avg_score,
                    top_wallpapers: items.into_iter().take(4).collect(),
                }
            })
            .collect();

        creators.sort_by(|a, b| {
            b.total_votes
                .cmp(&a.total_votes)
                .then_with(|| b.avg_score.partial_cmp(&a.avg_score).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| b.total_likes.cmp(&a.total_likes))
        });
        creators
    }

    pub fn get_creator_profile(&self, name: &str) -> Option<CreatorSummary> {
        let target = name.trim().to_lowercase();
        let all: Vec<Wallpaper> = self
            .list_wallpapers("", "all", "", "all", "score", None)
            .into_iter()
            .filter(|w| w.author.to_lowercase() == target)
            .collect();
        if all.is_empty() {
            return None;
        }
        let uploads = all.len();
        let total_likes: i64 = all.iter().map(|w| w.likes).sum();
        let total_downloads: i64 = all.iter().map(|w| w.downloads).sum();
        let total_votes: i64 = all.iter().map(|w| w.score_votes).sum();
        let avg_score = if total_votes > 0 {
            let weighted: f64 = all.iter().map(|w| w.score_avg * w.score_votes as f64).sum();
            ((weighted / total_votes as f64) * 10.0).round() / 10.0
        } else {
            0.0
        };
        let bio = {
            let conn = self.conn.lock().unwrap();
            conn.query_row(
                "SELECT bio FROM users WHERE LOWER(display_name) = ?1 OR LOWER(username) = ?1 LIMIT 1",
                params![target],
                |r| r.get::<_, String>(0),
            )
            .unwrap_or_default()
        };
        Some(CreatorSummary {
            name: all[0].author.clone(),
            bio,
            uploads,
            total_likes,
            total_downloads,
            total_votes,
            avg_score,
            top_wallpapers: all,
        })
    }

    pub fn list_tags(&self) -> Vec<TagCount> {
        let conn = self.conn.lock().unwrap();
        let mut counts: HashMap<String, usize> = HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT tags FROM wallpapers") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for s in rows.flatten() {
                    if let Ok(tags) = serde_json::from_str::<Vec<String>>(&s) {
                        for t in tags {
                            let clean = t.trim().to_lowercase();
                            if !clean.is_empty() {
                                *counts.entry(clean).or_insert(0) += 1;
                            }
                        }
                    }
                }
            }
        }
        let mut out: Vec<TagCount> = counts.into_iter().map(|(name, count)| TagCount { name, count }).collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        out
    }
}

fn default_settings() -> HashMap<String, Value> {
    let mut m = HashMap::new();
    m.insert("engine_bin".into(), json!("linux-wallpaperengine"));
    m.insert("assets_dir".into(), json!(""));
    m.insert("fps".into(), json!(30));
    m.insert("volume".into(), json!(50));
    m.insert("silent".into(), json!(true));
    m.insert("hwdec".into(), json!("auto"));
    m.insert("scaling".into(), json!("fill"));
    m.insert("clamping".into(), json!("clamp"));
    m.insert("disable_mouse".into(), json!(false));
    m.insert("disable_parallax".into(), json!(false));
    m.insert("no_fullscreen_pause".into(), json!(false));
    m.insert("nvidia_gl_fix".into(), json!(false));
    m.insert("static_backend".into(), json!("auto"));
    m.insert("perf_preset".into(), json!("balanced"));
    m.insert("battery_eco".into(), json!(true));
    m.insert("battery_fps".into(), json!(15));
    m.insert("no_audio_processing".into(), json!(false));
    m.insert("sync_sddm".into(), json!(false));
    m.insert("playlist_interval_min".into(), json!(30));
    m.insert("theme_hook".into(), json!("none"));
    m.insert("post_apply_cmd".into(), json!(""));
    m.insert("exclude_tags".into(), json!(""));
    m.insert("last_wallpaper_id".into(), json!(0));
    m.insert("last_monitor".into(), json!("default"));
    m.insert("auto_rotate".into(), json!(false));
    m.insert("active_playlist_id".into(), json!(0));
    m.insert("sddm_layout".into(), json!("glass"));
    m.insert("ui_accent".into(), json!("#83aaff"));
    m.insert("ui_radius".into(), json!(14));
    m.insert("ui_theme_plugin".into(), json!(""));
    m.insert("store_repo_url".into(), json!(""));
    m.insert("local_scan_dirs".into(), json!(""));
    m.insert("download_dir".into(), json!(""));
    m.insert("smart_pause_mode".into(), json!("pause"));
    m.insert("pause_apps".into(), json!("obs,blender,gamescope,lutris,wine"));
    m.insert("language".into(), json!("es"));
    m.insert("day_night_enabled".into(), json!(false));
    m.insert("day_playlist_id".into(), json!(0));
    m.insert("night_playlist_id".into(), json!(0));
    m.insert("day_start_hour".into(), json!(7));
    m.insert("night_start_hour".into(), json!(19));
    m.insert("demo_seeded".into(), json!(false));
    m.insert("bundled_nord_registered".into(), json!(false));
    m
}
