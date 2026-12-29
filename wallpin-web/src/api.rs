use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Json, Response},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs::{self, File},
    io,
    path::{Path as StdPath, PathBuf},
    process::Command,
};
use uuid::Uuid;

use crate::AppState;
use wallpin_core::{
    db::{PluginRecord, WallpaperExtra},
    desktop::{detect_monitors, detect_session, detect_tools},
    engine::scan_steam_workshop,
    hooks::{list_we_properties, run_post_apply_hooks},
    media::{compute_sha256, evaluate_quality, inspect_media},
    power::{detect_power, preset_settings_map, presets as power_presets},
    resolutions::resolution_catalog,
    sddm,
};

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default = "default_all")]
    pub kind: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default = "default_all")]
    pub source: String,
    #[serde(default = "default_recent")]
    pub sort: String,
    #[serde(default = "default_all")]
    pub orientation: String,
    #[serde(default = "default_all")]
    pub rating: String,
    #[serde(default = "default_all")]
    pub resolution: String,
    #[serde(default)]
    pub exclude_tags: String,
    #[serde(default)]
    pub min_score: f64,
    pub board_id: Option<i64>,
}

fn default_all() -> String { "all".into() }
fn default_recent() -> String { "recent".into() }

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    raw.strip_prefix("Bearer ").map(|s| s.trim().to_string())
}

pub async fn index(State(state): State<AppState>) -> impl IntoResponse {
    match fs::read_to_string(state.static_dir.join("index.html")) {
        Ok(content) => Html(content).into_response(),
        Err(_) => (StatusCode::NOT_FOUND, "static/index.html no encontrado").into_response(),
    }
}

pub async fn health() -> impl IntoResponse {
    Json(json!({ "ok": true, "app": "Aether", "version": "3.6.0.0", "runtime": "rust" }))
}

pub async fn auth_register(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let username = payload.get("username").and_then(|v| v.as_str()).unwrap_or("");
    let display_name = payload.get("display_name").and_then(|v| v.as_str()).unwrap_or("");
    let password = payload.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let bio = payload.get("bio").and_then(|v| v.as_str()).unwrap_or("");
    match state.db.register_user(username, display_name, password, bio) {
        Ok((user, token)) => (StatusCode::CREATED, Json(json!({ "user": user, "token": token }))).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn auth_login(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let username = payload.get("username").and_then(|v| v.as_str()).unwrap_or("");
    let password = payload.get("password").and_then(|v| v.as_str()).unwrap_or("");
    match state.db.login_user(username, password) {
        Ok((user, token)) => Json(json!({ "user": user, "token": token })).into_response(),
        Err(msg) => (StatusCode::UNAUTHORIZED, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn auth_logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(tok) = bearer_token(&headers) {
        state.db.logout_token(&tok);
    }
    Json(json!({ "ok": true }))
}

pub async fn auth_me(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    match bearer_token(&headers).and_then(|t| state.db.get_user_by_token(&t)) {
        Some(user) => Json(json!({ "user": user })).into_response(),
        None => Json(json!({ "user": null })).into_response(),
    }
}

pub async fn system_info(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({
        "session": detect_session(),
        "monitors": detect_monitors(),
        "tools": detect_tools(),
        "running": state.engine.running(),
        "power": detect_power(),
        "sddm": sddm::get_status(&state.db.data_dir),
        "settings": state.db.get_settings(),
        "version": "3.6.0.0"
    }))
}

pub async fn list_wallpapers(State(state): State<AppState>, Query(q): Query<ListQuery>) -> impl IntoResponse {
    let excluded: Vec<String> = q
        .exclude_tags
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let items: Vec<_> = state
        .db
        .list_wallpapers_v2(
            &q.q, &q.kind, &q.tag, &q.source, &q.sort, q.board_id, &q.orientation, &q.rating, &q.resolution,
        )
        .into_iter()
        .filter(|w| {
            if q.min_score > 0.0 && w.score_avg < q.min_score {
                return false;
            }
            if !excluded.is_empty() && w.tags.iter().any(|t| excluded.contains(&t.to_lowercase())) {
                return false;
            }
            true
        })
        .collect();
    Json(json!({ "items": items }))
}

pub async fn get_wallpaper(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    match state.db.get_wallpaper(id) {
        Some(w) => {
            let monitors = detect_monitors();
            let quality = evaluate_quality(
                &w.resolution,
                &w.kind,
                w.fps,
                w.file_size.max(0) as u64,
                &w.format,
                &monitors,
                true,
            );
            let mut val = serde_json::to_value(&w).unwrap_or(json!({}));
            if let Some(obj) = val.as_object_mut() {
                obj.insert("quality".into(), serde_json::to_value(&quality).unwrap_or(json!(null)));
            }
            Json(val).into_response()
        }
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "Fondo no encontrado" }))).into_response(),
    }
}

pub async fn upload_wallpaper(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> impl IntoResponse {
    let current_user = bearer_token(&headers).and_then(|t| state.db.get_user_by_token(&t));
    let mut title = String::new();
    let mut description = String::new();
    let mut author = current_user.as_ref().map(|u| u.display_name.clone()).unwrap_or_else(|| "Comunidad".into());
    let mut tags_raw = String::new();
    let mut rating = String::from("everyone");
    let mut author_url = String::new();
    let mut source_url = String::new();
    let mut license = String::new();
    let mut quality_tier = String::new();
    let mut is_original = false;
    let mut force_upload = false;
    let mut file_bytes: Option<(String, Vec<u8>)> = None;
    let mut thumb_bytes: Option<(String, Vec<u8>)> = None;

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        let filename = field.file_name().unwrap_or("").to_string();
        match name.as_str() {
            "title" => title = field.text().await.unwrap_or_default(),
            "description" => description = field.text().await.unwrap_or_default(),
            "author" => {
                let v = field.text().await.unwrap_or_default();
                if !v.trim().is_empty() { author = v; }
            }
            "tags" => tags_raw = field.text().await.unwrap_or_default(),
            "rating" => rating = field.text().await.unwrap_or_else(|_| "everyone".into()),
            "author_url" => author_url = field.text().await.unwrap_or_default(),
            "source_url" => source_url = field.text().await.unwrap_or_default(),
            "license" => license = field.text().await.unwrap_or_default(),
            "quality_tier" => quality_tier = field.text().await.unwrap_or_default(),
            "is_original" => {
                let v = field.text().await.unwrap_or_default().to_lowercase();
                is_original = matches!(v.as_str(), "1" | "true" | "yes" | "on");
            }
            "force" => {
                let v = field.text().await.unwrap_or_default().to_lowercase();
                force_upload = matches!(v.as_str(), "1" | "true" | "yes" | "on");
            }
            "file" => {
                if let Ok(bytes) = field.bytes().await {
                    file_bytes = Some((filename, bytes.to_vec()));
                }
            }
            "thumbnail" => {
                if let Ok(bytes) = field.bytes().await {
                    thumb_bytes = Some((filename, bytes.to_vec()));
                }
            }
            _ => {}
        }
    }

    let Some((filename, bytes)) = file_bytes else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Falta el archivo principal." }))).into_response();
    };

    let ext = StdPath::new(&filename).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let uid = Uuid::new_v4().simple().to_string()[..12].to_string();
    let saved = state.db.uploads_dir.join(format!("{uid}.{ext}"));
    if fs::write(&saved, &bytes).is_err() {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "Error al guardar el archivo." }))).into_response();
    }

    let mut thumb_path = String::new();
    if let Some((tname, tbytes)) = thumb_bytes {
        let text = StdPath::new(&tname).extension().and_then(|s| s.to_str()).unwrap_or("jpg");
        let tp = state.db.thumbs_dir.join(format!("{uid}_thumb.{text}"));
        if fs::write(&tp, tbytes).is_ok() {
            thumb_path = tp.to_string_lossy().to_string();
        }
    }

    let (kind, target_path, auto_thumb) = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" => (
            "static".to_string(),
            saved.to_string_lossy().to_string(),
            saved.to_string_lossy().to_string(),
        ),
        "mp4" | "webm" | "mov" | "mkv" | "gif" => {
            let t = if ext == "gif" {
                saved.to_string_lossy().to_string()
            } else {
                let gen = state.db.thumbs_dir.join(format!("{uid}_thumb.jpg"));
                let ok = Command::new("ffmpeg")
                    .args(["-y", "-ss", "00:00:01", "-i"])
                    .arg(&saved)
                    .args(["-vframes", "1", "-q:v", "3"])
                    .arg(&gen)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                if ok { gen.to_string_lossy().to_string() } else { String::new() }
            };
            ("video".to_string(), saved.to_string_lossy().to_string(), t)
        }
        "zip" => {
            let extract_dir = state.db.extracted_dir.join(&uid);
            if extract_zip_safe(&saved, &extract_dir).is_err() {
                return (StatusCode::BAD_REQUEST, Json(json!({ "error": "ZIP inválido o corrupto." }))).into_response();
            }
            let scene_dir = find_file_dir(&extract_dir, "project.json").unwrap_or(extract_dir);
            let mut preview = String::new();
            for cand in ["preview.jpg", "preview.png", "preview.gif"] {
                let p = scene_dir.join(cand);
                if p.is_file() { preview = p.to_string_lossy().to_string(); break; }
            }
            ("scene".to_string(), scene_dir.to_string_lossy().to_string(), preview)
        }
        _ => {
            let _ = fs::remove_file(&saved);
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Formato no soportado." }))).into_response();
        }
    };

    if thumb_path.is_empty() { thumb_path = auto_thumb; }
    if title.trim().is_empty() {
        title = StdPath::new(&filename).file_stem().and_then(|s| s.to_str()).unwrap_or("Sin título").to_string();
    }

    // Calcular SHA-256 y evitar duplicados por archivo exacto o misma fuente (URL)
    let upload_hash = compute_sha256(StdPath::new(&target_path)).unwrap_or_default();
    if !force_upload {
        if !upload_hash.is_empty() {
            if let Some(existing) = state.db.find_by_hash(&upload_hash) {
                state.db.mark_duplicate_by_hash(&upload_hash);
                let _ = fs::remove_file(&saved);
                return (
                    StatusCode::CONFLICT,
                    Json(json!({ "error": format!("Este fondo ya existe en tu biblioteca: '{}' (SHA-256 duplicado).", existing.title), "duplicate": true, "existing": existing })),
                ).into_response();
            }
        }
        if !source_url.trim().is_empty() {
            if let Some(existing) = state.db.find_by_source_url(&source_url) {
                let _ = fs::remove_file(&saved);
                return (
                    StatusCode::CONFLICT,
                    Json(json!({ "error": format!("Esta publicación ya está registrada: '{}'. Elegí reemplazar si querés otra resolución.", existing.title), "duplicate": true, "reason": "source_url", "existing": existing })),
                ).into_response();
            }
        }
    }

    // Extraer metadatos técnicos reales (resolución, FPS, duración, códec, orientación, peso)
    let media_meta = inspect_media(StdPath::new(&target_path));
    let mut tags: Vec<String> = tags_raw.split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    if media_meta.orientation == "ultrawide" && !tags.contains(&"ultrawide".into()) {
        tags.push("ultrawide".into());
    }
    if media_meta.resolution.starts_with("3840") && !tags.contains(&"4k".into()) {
        tags.push("4k".into());
    }

    let extra = WallpaperExtra {
        resolution: media_meta.resolution,
        aspect_ratio: media_meta.aspect_ratio,
        orientation: media_meta.orientation,
        format: if kind == "scene" { "SCENE WE".into() } else { media_meta.format },
        file_size: media_meta.file_size as i64,
        fps: media_meta.fps,
        duration_sec: media_meta.duration_sec,
        codec: media_meta.codec,
        rating,
        author_url,
        source_url,
        license,
        quality_tier,
        is_original,
    };

    match state.db.insert_wallpaper_full(
        &title, &description, &author, &kind, "community", "", "", &target_path, &thumb_path, &tags, extra,
    ) {
        Ok(id) => {
            if !upload_hash.is_empty() { state.db.set_file_hash(id, &upload_hash); }
            (StatusCode::CREATED, Json(state.db.get_wallpaper(id))).into_response()
        },
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "Error al guardar en SQLite." }))).into_response(),
    }
}

pub async fn install_plugin(State(state): State<AppState>, mut multipart: Multipart) -> impl IntoResponse {
    let mut zip_bytes: Option<Vec<u8>> = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() == Some("file") {
            if let Ok(b) = field.bytes().await { zip_bytes = Some(b.to_vec()); }
        }
    }
    let Some(bytes) = zip_bytes else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Subí un archivo .zip con plugin.json." }))).into_response();
    };
    let tmp_zip = state.db.data_dir.join(format!("plugin_{}.zip", Uuid::new_v4().simple()));
    let _ = fs::write(&tmp_zip, bytes);
    let tmp_dir = state.db.plugins_dir.join(format!("tmp_{}", Uuid::new_v4().simple()));
    if extract_zip_safe(&tmp_zip, &tmp_dir).is_err() {
        let _ = fs::remove_file(&tmp_zip);
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "No se pudo extraer el ZIP." }))).into_response();
    }
    let _ = fs::remove_file(&tmp_zip);

    let Some(manifest_dir) = find_file_dir(&tmp_dir, "plugin.json") else {
        let _ = fs::remove_dir_all(&tmp_dir);
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Falta plugin.json en el ZIP." }))).into_response();
    };
    let Ok(text) = fs::read_to_string(manifest_dir.join("plugin.json")) else {
        let _ = fs::remove_dir_all(&tmp_dir);
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "No se pudo leer plugin.json." }))).into_response();
    };
    let Ok(manifest) = serde_json::from_str::<Value>(&text) else {
        let _ = fs::remove_dir_all(&tmp_dir);
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "plugin.json inválido." }))).into_response();
    };

    let id = manifest.get("id").and_then(|v| v.as_str()).map(|s| {
        s.trim().to_lowercase().replace(' ', "-")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
            .collect::<String>()
    }).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("plugin-{}", &Uuid::new_v4().simple().to_string()[..8]));
    let name = manifest.get("name").and_then(|v| v.as_str()).unwrap_or(&id).to_string();
    let version = manifest.get("version").and_then(|v| v.as_str()).unwrap_or("1.0.0").to_string();
    let author = manifest.get("author").and_then(|v| v.as_str()).unwrap_or("Comunidad").to_string();
    let description = manifest.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let entry = manifest.get("entry").and_then(|v| v.as_str()).unwrap_or("linux-wallpaperengine").to_string();
    let args: Vec<String> = manifest.get("args").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let mut tags: Vec<String> = manifest.get("tags").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_lowercase())).collect()).unwrap_or_default();
    if !tags.contains(&"plugin".into()) { tags.push("plugin".into()); }
    let is_ui_theme = manifest.get("kind").and_then(|v| v.as_str())
        .map(|kind| kind.eq_ignore_ascii_case("theme")).unwrap_or(false)
        || tags.iter().any(|tag| tag.as_str() == "theme");
    let is_source = manifest.get("kind").and_then(|v| v.as_str())
        .map(|kind| kind.eq_ignore_ascii_case("source")).unwrap_or(false)
        || tags.iter().any(|tag| tag.as_str() == "source");
    let is_non_wallpaper = is_ui_theme || is_source;

    if entry.contains("..") || entry.starts_with('/') || entry.contains('\\') {
        let _ = fs::remove_dir_all(&tmp_dir);
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "La entrada del plugin no es una ruta relativa válida." }))).into_response();
    }
    if is_ui_theme && (!entry.to_lowercase().ends_with(".css") || !manifest_dir.join(&entry).is_file()) {
        let _ = fs::remove_dir_all(&tmp_dir);
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Los temas UI deben incluir un archivo CSS válido como entry." }))).into_response();
    }
    if is_source && !manifest_dir.join(&entry).is_file() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Las extensiones de fuente deben incluir un entry válido." }))).into_response();
    }

    let final_dir = state.db.plugins_dir.join(&id);
    if final_dir.exists() { let _ = fs::remove_dir_all(&final_dir); }
    if fs::rename(&manifest_dir, &final_dir).is_err() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "Error al instalar plugin." }))).into_response();
    }
    let _ = fs::remove_dir_all(&tmp_dir);

    let record = PluginRecord {
        id: id.clone(), name: name.clone(), version, author: author.clone(), description: description.clone(),
        entry, args, manifest_json: manifest, dir_path: final_dir.to_string_lossy().to_string(), enabled: true,
    };
    #[cfg(unix)]
    if !is_non_wallpaper {
        use std::os::unix::fs::PermissionsExt;
        let ep = final_dir.join(&record.entry);
        if ep.is_file() {
            if let Ok(meta) = fs::metadata(&ep) {
                let mut perms = meta.permissions();
                perms.set_mode(perms.mode() | 0o111);
                let _ = fs::set_permissions(&ep, perms);
            }
        }
    }
    if let Err(error) = state.db.upsert_plugin(&record) {
        let _ = fs::remove_dir_all(&final_dir);
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": format!("No se pudo registrar el plugin: {error}") }))).into_response();
    }

    if !is_non_wallpaper {
        let mut preview = String::new();
        for cand in ["preview.png", "preview.jpg", "preview.webp", "preview.gif"] {
            let p = final_dir.join(cand);
            if p.is_file() { preview = p.to_string_lossy().to_string(); break; }
        }
        let extra = WallpaperExtra {
            format: "PLUGIN".into(),
            file_size: wallpin_core::media::dir_size(&final_dir) as i64,
            aspect_ratio: "16:9".into(),
            orientation: "landscape".into(),
            rating: "everyone".into(),
            ..Default::default()
        };
        if let Err(error) = state.db.insert_wallpaper_full(&name, &description, &author, "plugin", "plugin", "", &id, &final_dir.to_string_lossy(), &preview, &tags, extra) {
            let _ = state.db.delete_plugin(&id);
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": format!("No se pudo registrar el fondo del plugin: {error}") }))).into_response();
        }
    }
    (StatusCode::CREATED, Json(record)).into_response()
}

pub async fn list_plugins(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "items": state.db.list_plugins() }))
}

pub async fn delete_plugin(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    match state.db.delete_plugin(&id) {
        Some(_) => Json(json!({ "ok": true })).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "Plugin no encontrado" }))).into_response(),
    }
}

pub async fn delete_wallpaper(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    match state.db.delete_wallpaper(id) {
        Some(_) => Json(json!({ "ok": true })).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "No encontrado" }))).into_response(),
    }
}

pub async fn toggle_like(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    match state.db.toggle_like(id) {
        Some(w) => Json(w).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "No encontrado" }))).into_response(),
    }
}

pub async fn add_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    let body = payload.get("body").and_then(|v| v.as_str()).unwrap_or("").trim();
    if body.is_empty() {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Comentario vacío" }))).into_response();
    }
    let user = bearer_token(&headers).and_then(|t| state.db.get_user_by_token(&t));
    let author = user
        .map(|u| u.display_name)
        .or_else(|| payload.get("author").and_then(|v| v.as_str()).map(String::from))
        .unwrap_or_else(|| "Usuario".into());
    match state.db.add_comment(id, &author, body) {
        Ok(c) => (StatusCode::CREATED, Json(c)).into_response(),
        Err(_) => (StatusCode::BAD_REQUEST, Json(json!({ "error": "Error al comentar" }))).into_response(),
    }
}

pub async fn apply_wallpaper(State(state): State<AppState>, Path(id): Path<i64>, Json(payload): Json<Value>) -> impl IntoResponse {
    let Some(wp) = state.db.get_wallpaper(id) else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Fondo no encontrado" }))).into_response();
    };
    let monitor = payload.get("monitor").and_then(|v| v.as_str()).unwrap_or("default");
    let span: Option<Vec<String>> = payload.get("span_monitors").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect());
    let overrides: HashMap<String, Value> = payload.get("overrides").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let settings = state.db.get_settings();

    let res = if wp.kind == "static" {
        state.engine.apply_static(&wp, monitor, &settings).map(|b| json!({ "ok": true, "backend": b, "monitor": monitor }))
    } else if wp.kind == "plugin" {
        match state.db.get_plugin(&wp.plugin_id) {
            Some(p) => {
                let is_ui_theme = p.manifest_json.get("kind").and_then(|v| v.as_str())
                    .map(|kind| kind.eq_ignore_ascii_case("theme")).unwrap_or(false);
                let is_source = p.manifest_json.get("kind").and_then(|v| v.as_str())
                    .map(|kind| kind.eq_ignore_ascii_case("source")).unwrap_or(false);
                if is_ui_theme || is_source {
                    Err("Los temas y extensiones de fuente se gestionan desde Plugins & Temas, no como fondos.".into())
                } else {
                    state.engine.apply_plugin(&wp, &p, monitor, &state.db.get_settings()).map(|m| json!({ "ok": true, "backend": format!("plugin:{}", p.id), "pid": m.pid }))
                }
            }
            None => Err("Plugin asociado no encontrado.".into()),
        }
    } else {
        state.engine.apply_animated(&wp, monitor, span, &settings, &overrides).map(|m| json!({ "ok": true, "backend": "linux-wallpaperengine", "pid": m.pid, "monitor": m.monitor }))
    };

    match res {
        Ok(v) => {
            state.db.increment_downloads(id);
            if settings.get("sync_sddm").and_then(|x| x.as_bool()).unwrap_or(false) {
                let _ = sddm::prepare_theme(&state.db.data_dir, &wp);
            }
            let _ = run_post_apply_hooks(&wp.file_path, &settings);
            let mut last_map = HashMap::new();
            last_map.insert("last_wallpaper_id".into(), json!(wp.id));
            last_map.insert("last_monitor".into(), json!(monitor));
            let _ = state.db.update_settings(last_map);
            Json(v).into_response()
        }
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": msg }))).into_response(),
    }
}

pub async fn pause_engine(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let monitor = payload.get("monitor").and_then(|v| v.as_str()).unwrap_or("all");
    let paused = payload.get("paused").and_then(|v| v.as_bool()).unwrap_or(true);
    let (_busy, desktop) = wallpin_core::engine::is_desktop_busy();
    match state.engine.set_paused(monitor, paused) {
        Ok(affected) => Json(json!({ "ok": true, "paused": paused, "affected": affected, "desktop": desktop })).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn stop_engine(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    state.engine.stop(payload.get("monitor").and_then(|v| v.as_str()).unwrap_or("all"));
    Json(json!({ "ok": true, "running": state.engine.running() }))
}

pub async fn scan_workshop(State(state): State<AppState>) -> impl IntoResponse {
    let items = scan_steam_workshop();
    let found = items.len();
    let mut imported = 0usize;
    for (wid, title, desc, kind, dir, preview, tags) in items {
        if state.db.exists_workshop(&wid) { continue; }
        let extra = WallpaperExtra {
            format: format!("WE {}", kind.to_uppercase()),
            file_size: wallpin_core::media::dir_size(StdPath::new(&dir)) as i64,
            aspect_ratio: "16:9".into(),
            orientation: "landscape".into(),
            rating: "everyone".into(),
            ..Default::default()
        };
        if state.db.insert_wallpaper_full(&title, &desc, "Steam Workshop", &kind, "workshop", &wid, "", &dir, &preview, &tags, extra).is_ok() {
            imported += 1;
        }
    }
    Json(json!({ "ok": true, "found": found, "imported": imported }))
}

pub async fn media_thumb(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    let Some(wp) = state.db.get_wallpaper(id) else { return StatusCode::NOT_FOUND.into_response(); };
    serve_file(StdPath::new(if !wp.thumb_path.is_empty() { &wp.thumb_path } else { &wp.file_path }))
}

pub async fn media_file(State(state): State<AppState>, Path(id): Path<i64>) -> Response {
    let Some(wp) = state.db.get_wallpaper(id) else { return StatusCode::NOT_FOUND.into_response(); };
    let p = StdPath::new(&wp.file_path);
    if p.is_dir() { return serve_file(StdPath::new(&wp.thumb_path)); }
    serve_file(p)
}

fn serve_file(path: &StdPath) -> Response {
    if !path.is_file() { return StatusCode::NOT_FOUND.into_response(); }
    let Ok(bytes) = fs::read(path) else { return StatusCode::INTERNAL_SERVER_ERROR.into_response(); };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime.as_ref())
        .header(header::CACHE_CONTROL, "public, max-age=3600")
        .body(Body::from(bytes))
        .unwrap()
}

pub async fn list_boards(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "items": state.db.list_boards() }))
}

pub async fn create_board(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let name = payload.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if name.is_empty() { return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Nombre obligatorio" }))).into_response(); }
    match state.db.create_board(name, payload.get("description").and_then(|v| v.as_str()).unwrap_or("")) {
        Ok(b) => (StatusCode::CREATED, Json(b)).into_response(),
        Err(_) => (StatusCode::CONFLICT, Json(json!({ "error": "Ya existe" }))).into_response(),
    }
}

pub async fn toggle_board_item(State(state): State<AppState>, Path(id): Path<i64>, Json(payload): Json<Value>) -> impl IntoResponse {
    let wid = payload.get("wallpaper_id").and_then(|v| v.as_i64()).unwrap_or(0);
    if wid == 0 { return (StatusCode::BAD_REQUEST, Json(json!({ "error": "wallpaper_id requerido" }))).into_response(); }
    Json(json!({ "ok": true, "added": state.db.toggle_board_item(id, wid) })).into_response()
}

pub async fn list_tags(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "items": state.db.list_tags() }))
}

pub async fn get_settings(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.db.get_settings())
}

pub async fn update_settings(State(state): State<AppState>, Json(payload): Json<HashMap<String, Value>>) -> impl IntoResponse {
    Json(state.db.update_settings(payload))
}

fn extract_zip_safe(zip_path: &StdPath, dest: &StdPath) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else { continue; };
        let out_path = dest.join(rel);
        if entry.name().ends_with('/') {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() { fs::create_dir_all(parent)?; }
            io::copy(&mut entry, &mut File::create(&out_path)?)?;
            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(mode));
            }
        }
    }
    Ok(())
}

fn find_file_dir(root: &StdPath, target_name: &str) -> Option<PathBuf> {
    if root.join(target_name).is_file() { return Some(root.to_path_buf()); }
    for entry in fs::read_dir(root).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(f) = find_file_dir(&p, target_name) { return Some(f); }
        }
    }
    None
}


// ---- Resoluciones / Energía / SDDM / Playlists (v2.5.0.0) ----

pub async fn list_resolutions() -> impl IntoResponse {
    Json(json!({ "items": resolution_catalog() }))
}

pub async fn power_info() -> impl IntoResponse {
    Json(json!({
        "power": detect_power(),
        "presets": power_presets(),
    }))
}

pub async fn apply_power_preset(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let id = payload.get("preset").and_then(|v| v.as_str()).unwrap_or("balanced");
    match preset_settings_map(id) {
        Some(map) => {
            let settings = state.db.update_settings(map);
            Json(json!({ "ok": true, "preset": id, "settings": settings })).into_response()
        }
        None => (StatusCode::BAD_REQUEST, Json(json!({ "error": "Preset desconocido" }))).into_response(),
    }
}

pub async fn sddm_status(State(state): State<AppState>) -> impl IntoResponse {
    Json(sddm::get_status(&state.db.data_dir))
}

pub async fn sddm_prepare(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let Some(wp) = state.db.get_wallpaper(id) else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Fondo no encontrado" }))).into_response();
    };
    let layout = state.db.get_settings().get("sddm_layout").and_then(|v| v.as_str()).unwrap_or("glass").to_string();
    match sddm::prepare_theme_with_layout(&state.db.data_dir, &wp, &layout) {
        Ok(dir) => Json(json!({
            "ok": true,
            "staged_dir": dir.to_string_lossy(),
            "message": format!("Tema SDDM preparado para '{}'", wp.title),
            "status": sddm::get_status(&state.db.data_dir),
        })).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn sddm_apply(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let Some(wp) = state.db.get_wallpaper(id) else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Fondo no encontrado" }))).into_response();
    };
    let layout = state.db.get_settings().get("sddm_layout").and_then(|v| v.as_str()).unwrap_or("glass").to_string();
    let dir = match sddm::prepare_theme_with_layout(&state.db.data_dir, &wp, &layout) {
        Ok(d) => d,
        Err(msg) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    };
    match sddm::install_via_pkexec(&dir) {
        Ok(msg) => Json(json!({
            "ok": true,
            "message": msg,
            "status": sddm::get_status(&state.db.data_dir),
        })).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({
            "error": msg,
            "staged_dir": dir.to_string_lossy(),
            "status": sddm::get_status(&state.db.data_dir),
        }))).into_response(),
    }
}

pub async fn sddm_test(State(state): State<AppState>) -> impl IntoResponse {
    let dir = sddm::staged_theme_dir(&state.db.data_dir);
    if !dir.join("Main.qml").is_file() {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Primero prepará un fondo para SDDM." }))).into_response();
    }
    match sddm::test_preview(&dir) {
        Ok(msg) => Json(json!({ "ok": true, "message": msg })).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn list_playlists(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "items": state.db.list_playlists() }))
}

pub async fn create_playlist(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let name = payload.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if name.is_empty() {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "El nombre de la playlist es obligatorio." }))).into_response();
    }
    let iv = payload.get("interval_min").and_then(|v| v.as_i64()).unwrap_or(30);
    match state.db.create_playlist(name, iv) {
        Ok(pl) => (StatusCode::CREATED, Json(pl)).into_response(),
        Err(_) => (StatusCode::CONFLICT, Json(json!({ "error": "Ya existe una playlist con ese nombre." }))).into_response(),
    }
}

pub async fn delete_playlist(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    if state.db.delete_playlist(id) {
        Json(json!({ "ok": true })).into_response()
    } else {
        (StatusCode::NOT_FOUND, Json(json!({ "error": "Playlist no encontrada" }))).into_response()
    }
}

pub async fn toggle_playlist_item(State(state): State<AppState>, Path(id): Path<i64>, Json(payload): Json<Value>) -> impl IntoResponse {
    let Some(wid) = payload.get("wallpaper_id").and_then(|v| v.as_i64()) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "wallpaper_id requerido" }))).into_response();
    };
    let added = state.db.toggle_playlist_item(id, wid);
    Json(json!({ "added": added })).into_response()
}

pub async fn next_playlist_wallpaper(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    match state.db.next_playlist_wallpaper(id) {
        Some(wp) => Json(json!({ "ok": true, "wallpaper": wp })).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "La playlist está vacía o no existe." }))).into_response(),
    }
}


// ---- Calificación por Resonancia ◆, Relacionados, Propiedades WE, Restore & Random (v2.6.0.0) ----

pub async fn rate_wallpaper(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    let score = payload.get("score").and_then(|v| v.as_i64()).unwrap_or(0);
    if !(1..=5).contains(&score) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "La calificación debe ser entre 1 y 5." }))).into_response();
    }
    let voter_key = bearer_token(&headers)
        .and_then(|t| state.db.get_user_by_token(&t))
        .map(|u| format!("user:{}", u.id))
        .unwrap_or_else(|| "local".into());
    match state.db.rate_wallpaper_by(id, score, &voter_key) {
        Some(wp) => Json(wp).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "Fondo no encontrado" }))).into_response(),
    }
}

pub async fn related_wallpapers(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    Json(json!({ "items": state.db.related_wallpapers(id, 6) }))
}

pub async fn wallpaper_properties(State(state): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let Some(wp) = state.db.get_wallpaper(id) else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Fondo no encontrado" }))).into_response();
    };
    let settings = state.db.get_settings();
    let bin = settings.get("engine_bin").and_then(|v| v.as_str()).unwrap_or("linux-wallpaperengine");
    let target = if !wp.workshop_id.is_empty() { &wp.workshop_id } else { &wp.file_path };
    match list_we_properties(bin, target) {
        Ok(text) => Json(json!({ "ok": true, "properties": text })).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn apply_random(State(state): State<AppState>) -> impl IntoResponse {
    let Some(wp) = state.db.random_wallpaper() else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "No hay fondos en la biblioteca." }))).into_response();
    };
    apply_wallpaper(State(state), Path(wp.id), Json(json!({}))).await.into_response()
}

pub async fn restore_last(State(state): State<AppState>) -> impl IntoResponse {
    let settings = state.db.get_settings();
    let last_id = settings.get("last_wallpaper_id").and_then(|v| v.as_i64()).unwrap_or(0);
    if last_id <= 0 {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "No hay un fondo previo guardado para restaurar." }))).into_response();
    }
    let mon = settings.get("last_monitor").and_then(|v| v.as_str()).unwrap_or("default").to_string();
    apply_wallpaper(State(state), Path(last_id), Json(json!({ "monitor": mon }))).await.into_response()
}


pub async fn check_quality(Json(payload): Json<Value>) -> impl IntoResponse {
    let resolution = payload.get("resolution").and_then(|v| v.as_str()).unwrap_or("");
    let kind = payload.get("kind").and_then(|v| v.as_str()).unwrap_or("static");
    let fps = payload.get("fps").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let file_size = payload.get("file_size").and_then(|v| v.as_u64()).unwrap_or(0);
    let format = payload.get("format").and_then(|v| v.as_str()).unwrap_or("");
    let monitors = detect_monitors();
    let report = evaluate_quality(resolution, kind, fps, file_size, format, &monitors, true);
    Json(report)
}


// ---- Plugins UI / Temas & Respaldo de Ajustes (v2.7.0.0) ----

pub async fn toggle_plugin(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    match state.db.toggle_plugin(&id) {
        Some(enabled) => Json(json!({ "ok": true, "id": id, "enabled": enabled })).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "Plugin no encontrado" }))).into_response(),
    }
}

pub async fn plugin_asset(
    State(state): State<AppState>,
    Path((id, name)): Path<(String, String)>,
) -> impl IntoResponse {
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return (StatusCode::BAD_REQUEST, "Nombre inválido").into_response();
    }
    let Some(plugin) = state.db.get_plugin(&id) else {
        return (StatusCode::NOT_FOUND, "Plugin no encontrado").into_response();
    };
    if !plugin.enabled {
        return (StatusCode::FORBIDDEN, "Plugin desactivado").into_response();
    }
    let path = StdPath::new(&plugin.dir_path).join(&name);
    if !path.is_file() {
        return (StatusCode::NOT_FOUND, "Archivo no encontrado").into_response();
    }
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "html" => "text/html; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    };
    match fs::read(&path) {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .body(Body::from(bytes))
            .unwrap()
            .into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error de lectura").into_response(),
    }
}

pub async fn export_settings(State(state): State<AppState>) -> impl IntoResponse {
    let settings = state.db.get_settings();
    Json(json!({
        "app": "AETHER × WallPin",
        "version": "3.6.0.0",
        "settings": settings,
    }))
}


// ---- Tienda Cloud, Escáner Local sin copias, Duplicados (SHA-256) & Creadores (v2.8.0.0) ----

pub async fn list_creators(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "items": state.db.list_creators() }))
}

pub async fn get_creator(State(state): State<AppState>, Path(name): Path<String>) -> impl IntoResponse {
    match state.db.get_creator_profile(&name) {
        Some(c) => Json(c).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "error": "Creador no encontrado" }))).into_response(),
    }
}

pub async fn check_duplicate(State(state): State<AppState>, Query(params): Query<HashMap<String, String>>) -> impl IntoResponse {
    let hash = params.get("hash").map(|s| s.as_str()).unwrap_or("");
    if !hash.is_empty() {
        if let Some(existing) = state.db.find_by_hash(hash) {
            return Json(json!({ "duplicate": true, "reason": "sha256", "existing": existing }));
        }
    }
    let src = params.get("source_url").map(|s| s.as_str()).unwrap_or("");
    if !src.is_empty() {
        if let Some(existing) = state.db.find_by_source_url(src) {
            return Json(json!({ "duplicate": true, "reason": "source_url", "existing": existing }));
        }
    }
    Json(json!({ "duplicate": false, "existing": null }))
}

fn is_same_file_path(existing: &str, candidate: &StdPath) -> bool {
    let existing_path = StdPath::new(existing);
    if existing_path == candidate {
        return true;
    }
    match (existing_path.canonicalize(), candidate.canonicalize()) {
        (Ok(existing), Ok(candidate)) => existing == candidate,
        _ => false,
    }
}

fn collect_local_media_files(dir: &StdPath, img_exts: &[&str], vid_exts: &[&str], out: &mut Vec<PathBuf>) {
    const MAX_FILES: usize = 2000;
    if out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else { continue };
        let path = entry.path();
        if file_type.is_dir() {
            collect_local_media_files(&path, img_exts, vid_exts, out);
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        if img_exts.contains(&ext.as_str()) || vid_exts.contains(&ext.as_str()) {
            out.push(path);
            if out.len() >= MAX_FILES {
                return;
            }
        }
    }
}

pub async fn scan_local_folders(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()));
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(custom) = payload.get("dir").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(custom));
    } else {
        let configured = state.db.get_settings().get("local_scan_dirs")
            .and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if !configured.is_empty() {
            for raw in configured.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let p = if let Some(rest) = raw.strip_prefix("~/") {
                    home.join(rest)
                } else {
                    PathBuf::from(raw)
                };
                if p.is_dir() {
                    dirs.push(p);
                }
            }
        } else {
            for sub in ["Wallpapers", "Pictures/Wallpapers", "Pictures/UHDPaper", "Videos/Wallpapers", "Pictures"] {
                let p = home.join(sub);
                if p.is_dir() {
                    dirs.push(p);
                }
            }
        }
    }

    let mut imported = 0usize;
    let mut duplicates = 0usize;
    let mut failed = 0usize;
    let img_exts = ["png", "jpg", "jpeg", "webp", "bmp"];
    let vid_exts = ["mp4", "webm", "mov", "mkv", "gif"];
    let mut files = Vec::new();
    for dir in dirs {
        collect_local_media_files(&dir, &img_exts, &vid_exts, &mut files);
    }
    let scanned = files.len();

    for path in files {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            let kind = if img_exts.contains(&ext.as_str()) {
                "static"
            } else if vid_exts.contains(&ext.as_str()) {
                "video"
            } else {
                continue;
            };
            let Some(hash) = compute_sha256(&path) else { failed += 1; continue };
            if let Some(existing) = state.db.find_by_hash(&hash) {
                // Volver a escanear el mismo archivo no lo convierte en duplicado.
                if !is_same_file_path(&existing.file_path, &path) {
                    state.db.mark_duplicate_by_hash(&hash);
                }
                duplicates += 1;
                continue;
            }
            let meta = inspect_media(&path);
            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Local").replace(['_', '-'], " ");
            let extra = WallpaperExtra {
                resolution: meta.resolution,
                aspect_ratio: meta.aspect_ratio,
                orientation: meta.orientation,
                format: meta.format,
                file_size: meta.file_size as i64,
                fps: meta.fps,
                duration_sec: meta.duration_sec,
                codec: meta.codec,
                rating: "everyone".into(),
                ..Default::default()
            };
            let path_string = path.to_string_lossy().to_string();
            if let Ok(id) = state.db.insert_wallpaper_full(
                &title,
                "Indexado desde carpeta local (sin duplicar archivo)",
                "Local",
                kind,
                "local",
                "",
                "",
                &path_string,
                if kind == "static" { &path_string } else { "" },
                &["local".into(), kind.into()],
                extra,
            ) {
                state.db.set_file_hash(id, &hash);
                imported += 1;
            } else {
                failed += 1;
            }
    }

    Json(json!({ "ok": true, "scanned": scanned, "imported": imported, "duplicates_skipped": duplicates, "failed": failed }))
}

pub async fn store_catalog(State(state): State<AppState>) -> impl IntoResponse {
    let settings = state.db.get_settings();
    let repo_url = settings.get("store_repo_url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();

    // Lee el catálogo de ejemplo incluido (o prepara el enlace al repo remoto configurado)
    let remote_catalog: Option<Value> = if repo_url.starts_with("https://") || repo_url.starts_with("http://") {
        Command::new("curl")
            .args(["-fsSL", "--max-time", "6", &repo_url])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok())
    } else {
        None
    };
    let candidates = ["store-repo-example/catalog.json", "../store-repo-example/catalog.json"];
    let mut catalog: Value = remote_catalog.unwrap_or_else(|| {
        candidates.iter()
            .find_map(|p| fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| json!({ "name": "Aether Cloud Store", "version": "1.0.0", "items": [] }))
    });

    // Marca artículos que ya existen localmente por SHA-256
    if let Some(items) = catalog.get_mut("items").and_then(|v| v.as_array_mut()) {
        for item in items {
            let h = item.get("sha256").and_then(|v| v.as_str()).unwrap_or("");
            let is_dup = !h.is_empty() && state.db.find_by_hash(h).is_some();
            if let Some(obj) = item.as_object_mut() {
                obj.insert("duplicate".into(), json!(is_dup));
            }
        }
    }

    Json(json!({
        "repo_url": repo_url,
        "catalog": catalog,
    }))
}


pub async fn sddm_repos() -> impl IntoResponse {
    let candidates = [
        "store-repo-example/sddm-catalog.json",
        "../store-repo-example/sddm-catalog.json",
    ];
    for p in candidates {
        if let Ok(text) = fs::read_to_string(p) {
            if let Ok(val) = serde_json::from_str::<Value>(&text) {
                return Json(val);
            }
        }
    }
    Json(json!({ "name": "GitHub SDDM Themes Directory", "count": 0, "items": [] }))
}

// ---- Salud de biblioteca & Autostart (Aether v3.1.0.0) ----

pub async fn check_missing_files(State(state): State<AppState>) -> impl IntoResponse {
    let items = state.db.list_wallpapers("", "all", "", "all", "newest", None);
    let mut missing: Vec<Value> = Vec::new();
    for w in items {
        if w.file_path.trim().is_empty() || w.kind == "plugin" { continue; }
        if !StdPath::new(&w.file_path).exists() {
            missing.push(json!({
                "id": w.id,
                "title": w.title,
                "file_path": w.file_path,
                "kind": w.kind,
            }));
        }
    }
    Json(json!({ "ok": true, "missing_count": missing.len(), "items": missing }))
}

pub async fn prune_missing_files(State(state): State<AppState>) -> impl IntoResponse {
    let items = state.db.list_wallpapers("", "all", "", "all", "newest", None);
    let mut removed = 0usize;
    for w in items {
        if w.file_path.trim().is_empty() || w.kind == "plugin" { continue; }
        if !StdPath::new(&w.file_path).exists() {
            if state.db.delete_wallpaper(w.id).is_some() {
                removed += 1;
            }
        }
    }
    Json(json!({ "ok": true, "removed": removed }))
}

fn autostart_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/autostart/aether.desktop")
}

pub async fn get_autostart() -> impl IntoResponse {
    let p = autostart_path();
    Json(json!({ "enabled": p.is_file(), "path": p.to_string_lossy() }))
}

pub async fn set_autostart(Json(payload): Json<Value>) -> impl IntoResponse {
    let enable = payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    let p = autostart_path();
    if enable {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let cwd = std::env::current_dir().map(|d| d.to_string_lossy().to_string()).unwrap_or_else(|_| ".".into());
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Aether\nComment=Wallpaper manager for Linux\nExec={cwd}/run.sh\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        match fs::write(&p, entry) {
            Ok(_) => Json(json!({ "ok": true, "enabled": true, "path": p.to_string_lossy() })).into_response(),
            Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response(),
        }
    } else {
        if p.exists() { let _ = fs::remove_file(&p); }
        Json(json!({ "ok": true, "enabled": false, "path": p.to_string_lossy() })).into_response()
    }
}

// ---- Quick Effects para imágenes estáticas (Aether v3.3.0.0 — Paso 2 de 5) ----
pub async fn apply_quick_effect(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    let Some(wp) = state.db.get_wallpaper(id) else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "Fondo no encontrado" }))).into_response();
    };
    if wp.kind != "static" || !StdPath::new(&wp.file_path).is_file() {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Quick Effects aplica solo a imágenes estáticas en disco." }))).into_response();
    }
    let effect = payload.get("effect").and_then(|v| v.as_str()).unwrap_or("none").to_lowercase();
    let monitor = payload.get("monitor").and_then(|v| v.as_str()).unwrap_or("default");
    let settings = state.db.get_settings();

    let vf = match effect.as_str() {
        "none" | "original" => "",
        "blur" => "gblur=sigma=8",
        "vignette" => "vignette=PI/4",
        "dim" => "eq=brightness=-0.18:saturation=0.92",
        "warm" => "colorbalance=rs=.10:gs=.02:bs=-.10",
        "cool" => "colorbalance=rs=-.08:gs=.02:bs=.12",
        "bw" => "hue=s=0,eq=contrast=1.12",
        _ => return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Efecto no válido" }))).into_response(),
    };

    let target_path = if vf.is_empty() {
        wp.file_path.clone()
    } else {
        let out_dir = state.db.thumbs_dir.join("effects");
        let _ = fs::create_dir_all(&out_dir);
        let out_file = out_dir.join(format!("wp_{}_{}.png", wp.id, effect));
        let ok = Command::new("ffmpeg")
            .args(["-y", "-i"])
            .arg(&wp.file_path)
            .args(["-vf", vf, "-frames:v", "1"])
            .arg(&out_file)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !ok {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "No se pudo renderizar el efecto (verificá que ffmpeg esté instalado)." }))).into_response();
        }
        out_file.to_string_lossy().to_string()
    };

    let mut temp_wp = wp.clone();
    temp_wp.file_path = target_path.clone();
    match state.engine.apply_static(&temp_wp, monitor, &settings) {
        Ok(backend) => {
            let _ = wallpin_core::hooks::run_post_apply_hooks(&target_path, &settings);
            Json(json!({ "ok": true, "effect": effect, "backend": backend, "path": target_path })).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

// ---- Reportes de derechos de autor / takedown (Aether v3.6.0.0 — Paso 5 de 5) ----
pub async fn submit_report(State(state): State<AppState>, Json(payload): Json<Value>) -> impl IntoResponse {
    let wp_id = payload.get("wallpaper_id").and_then(|v| v.as_i64()).unwrap_or(0);
    let reason = payload.get("reason").and_then(|v| v.as_str()).unwrap_or("copyright").trim();
    let details = payload.get("details").and_then(|v| v.as_str()).unwrap_or("").trim();
    let report_file = state.db.data_dir.join("reports.jsonl");
    let line = json!({
        "wallpaper_id": wp_id,
        "reason": reason,
        "details": details,
        "ts": chrono_free_ts(),
    });
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&report_file) {
        use std::io::Write;
        let _ = writeln!(f, "{}", line);
    }
    Json(json!({ "ok": true, "saved": true, "file": report_file.to_string_lossy() })).into_response()
}

fn chrono_free_ts() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
