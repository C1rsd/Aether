mod api;

use std::{collections::HashMap, fs, net::SocketAddr, path::PathBuf, sync::Arc};

use axum::{
    extract::DefaultBodyLimit,
    routing::{delete, get, post},
    Router,
};
use tower_http::{cors::CorsLayer, services::ServeDir};
use wallpin_core::{
    db::{Database, PluginRecord, WallpaperExtra},
    default_data_dir,
    engine::EngineManager,
};
use serde_json::json;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub engine: Arc<EngineManager>,
    pub static_dir: PathBuf,
}

fn ensure_bundled_nord_theme(db: &Database) {
    const ID: &str = "aether-nord-theme";
    let settings = db.get_settings();
    if settings.get("bundled_nord_registered").and_then(|v| v.as_bool()).unwrap_or(false) {
        return;
    }
    if db.get_plugin(ID).is_some() {
        let mut updates = HashMap::new();
        updates.insert("bundled_nord_registered".into(), json!(true));
        let _ = db.update_settings(updates);
        return;
    }
    let dir = db.plugins_dir.join(ID);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let manifest_text = include_str!("../../plugins-example/aether-nord-theme/plugin.json");
    let css = include_str!("../../plugins-example/aether-nord-theme/theme.css");
    if fs::write(dir.join("plugin.json"), manifest_text).is_err()
        || fs::write(dir.join("theme.css"), css).is_err()
    {
        return;
    }
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(manifest_text) else {
        return;
    };
    let record = PluginRecord {
        id: ID.into(),
        name: "Tema Nord Frost (UI)".into(),
        version: "1.0.0".into(),
        author: "AETHER × WallPin".into(),
        description: "Plugin de personalización de interfaz con paleta Nord ártica y bordes suaves.".into(),
        entry: "theme.css".into(),
        args: vec![],
        manifest_json: manifest,
        dir_path: dir.to_string_lossy().to_string(),
        enabled: true,
    };
    if db.upsert_plugin(&record).is_ok() {
        let mut updates = HashMap::new();
        updates.insert("bundled_nord_registered".into(), json!(true));
        let _ = db.update_settings(updates);
    }
}

fn ensure_demo_wallpapers(db: &Database) {
    let settings = db.get_settings();
    if settings.get("demo_seeded").and_then(|v| v.as_bool()).unwrap_or(false) {
        return;
    }
    let samples: [(&str, &str, &[u8]); 3] = [
        ("aurora.png", "Aurora Aether", &include_bytes!("../static/demo/aurora.png")[..]),
        ("dunes.png", "Dunas Nord", &include_bytes!("../static/demo/dunes.png")[..]),
        ("mono.png", "Mono Orbital", &include_bytes!("../static/demo/mono.png")[..]),
    ];
    let existing = db.list_wallpapers("", "all", "", "", "recent", None);
    for (file_name, title, bytes) in samples {
        if existing.iter().any(|wp| wp.title == title && wp.source == "demo") {
            continue;
        }
        let path = db.uploads_dir.join(format!("demo-{file_name}"));
        if fs::write(&path, bytes).is_err() {
            continue;
        }
        let path_string = path.to_string_lossy().to_string();
        let extra = WallpaperExtra {
            resolution: "1600x900".into(),
            aspect_ratio: "16:9".into(),
            orientation: "landscape".into(),
            format: "PNG".into(),
            file_size: bytes.len() as i64,
            rating: "everyone".into(),
            ..Default::default()
        };
        let tags = vec!["demo".into(), "example".into()];
        let _ = db.insert_wallpaper_full(
            title,
            "Fondo de ejemplo original incluido con Aether.",
            "Aether Demo",
            "static",
            "demo",
            "",
            "",
            &path_string,
            &path_string,
            &tags,
            extra,
        );
    }
    let mut updates = HashMap::new();
    updates.insert("demo_seeded".into(), json!(true));
    let _ = db.update_settings(updates);
}

#[tokio::main]
async fn main() {
    let data_dir = default_data_dir();
    let static_dir = std::env::var("WALLPIN_STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("wallpin-web/static"));

    let db = Arc::new(Database::new(data_dir).expect("No se pudo inicializar SQLite"));
    ensure_bundled_nord_theme(&db);
    ensure_demo_wallpapers(&db);
    let engine = Arc::new(EngineManager::new());

    let state = AppState { db, engine, static_dir: static_dir.clone() };

    let app = Router::new()
        .route("/", get(api::index))
        .route("/api/health", get(api::health))
        .route("/api/system", get(api::system_info))
        .route("/api/resolutions", get(api::list_resolutions))
        .route("/api/quality/check", post(api::check_quality))
        .route("/api/power", get(api::power_info))
        .route("/api/power/preset", post(api::apply_power_preset))
        .route("/api/sddm/status", get(api::sddm_status))
        .route("/api/sddm/prepare/:id", post(api::sddm_prepare))
        .route("/api/sddm/apply/:id", post(api::sddm_apply))
        .route("/api/sddm/test", post(api::sddm_test))
        .route("/api/sddm/repos", get(api::sddm_repos))
        .route("/api/auth/register", post(api::auth_register))
        .route("/api/auth/login", post(api::auth_login))
        .route("/api/auth/logout", post(api::auth_logout))
        .route("/api/auth/me", get(api::auth_me))
        .route("/api/wallpapers", get(api::list_wallpapers).post(api::upload_wallpaper))
        .route("/api/wallpapers/random/apply", post(api::apply_random))
        .route("/api/wallpapers/:id", get(api::get_wallpaper).delete(api::delete_wallpaper))
        .route("/api/wallpapers/:id/like", post(api::toggle_like))
        .route("/api/wallpapers/:id/rate", post(api::rate_wallpaper))
        .route("/api/wallpapers/:id/related", get(api::related_wallpapers))
        .route("/api/wallpapers/:id/properties", get(api::wallpaper_properties))
        .route("/api/wallpapers/:id/comments", post(api::add_comment))
        .route("/api/wallpapers/:id/apply", post(api::apply_wallpaper))
        .route("/api/wallpapers/:id/effect", post(api::apply_quick_effect))
        .route("/api/media/thumb/:id", get(api::media_thumb))
        .route("/api/media/file/:id", get(api::media_file))
        .route("/api/engine/stop", post(api::stop_engine))
        .route("/api/engine/pause", post(api::pause_engine))
        .route("/api/engine/restore", post(api::restore_last))
        .route("/api/workshop/scan", post(api::scan_workshop))
        .route("/api/local/scan", post(api::scan_local_folders))
        .route("/api/local/check-missing", post(api::check_missing_files))
        .route("/api/local/prune-missing", post(api::prune_missing_files))
        .route("/api/system/autostart", get(api::get_autostart).post(api::set_autostart))
        .route("/api/creators", get(api::list_creators))
        .route("/api/creators/:name", get(api::get_creator))
        .route("/api/store/catalog", get(api::store_catalog))
        .route("/api/reports", post(api::submit_report))
        .route("/api/wallpapers/duplicate", get(api::check_duplicate))
        .route("/api/plugins", get(api::list_plugins))
        .route("/api/plugins/install", post(api::install_plugin))
        .route("/api/plugins/:id", delete(api::delete_plugin))
        .route("/api/plugins/:id/toggle", post(api::toggle_plugin))
        .route("/api/plugins/:id/asset/:name", get(api::plugin_asset))
        .route("/api/boards", get(api::list_boards).post(api::create_board))
        .route("/api/boards/:id/toggle", post(api::toggle_board_item))
        .route("/api/playlists", get(api::list_playlists).post(api::create_playlist))
        .route("/api/playlists/:id", delete(api::delete_playlist))
        .route("/api/playlists/:id/toggle", post(api::toggle_playlist_item))
        .route("/api/playlists/:id/next", post(api::next_playlist_wallpaper))
        .route("/api/tags", get(api::list_tags))
        .route("/api/settings", get(api::get_settings).put(api::update_settings))
        .route("/api/settings/export", get(api::export_settings))
        .nest_service("/static", ServeDir::new(static_dir))
        .layer(DefaultBodyLimit::max(512 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(state.clone());

    let host = std::env::var("WALLPIN_HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("WALLPIN_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(4782);
    let addr: SocketAddr = format!("{host}:{port}").parse().expect("Dirección inválida");
    println!("Aether v3.6.0.0 (Web) escuchando en http://{addr}");
    // Pausa inteligente multi-escritorio (Hyprland, Sway/i3, Niri, X11)
    let pause_state = state.clone();
    tokio::spawn(async move {
        let mut last_paused = false;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            let s = pause_state.db.get_settings();
            let mode = s.get("smart_pause_mode").and_then(|v| v.as_str()).unwrap_or("pause");
            if mode == "off" {
                if last_paused {
                    let _ = pause_state.engine.set_paused("all", false);
                    last_paused = false;
                }
                continue;
            }
            let running = pause_state.engine.running();
            let has_animated = running.values().any(|p| p.kind != "static" && p.pid > 0);
            if !has_animated {
                last_paused = false;
                continue;
            }
            let pause_apps = s.get("pause_apps").and_then(|v| v.as_str()).unwrap_or("");
            let app_busy = wallpin_core::engine::is_blocked_app_running(pause_apps).is_some();
            let (desk_busy, _desktop) = wallpin_core::engine::is_desktop_busy();
            let busy = app_busy || desk_busy;
            if busy && !last_paused {
                if mode == "static" {
                    if let Some(proc_meta) = running.values().find(|p| p.kind != "static") {
                        if let Some(wp) = pause_state.db.get_wallpaper(proc_meta.wallpaper_id) {
                            let _ = pause_state.engine.apply_static(&wp, &proc_meta.monitor, &s);
                        }
                    }
                } else {
                    let _ = pause_state.engine.set_paused("all", true);
                }
                last_paused = true;
            } else if !busy && last_paused {
                if mode == "pause" {
                    let _ = pause_state.engine.set_paused("all", false);
                }
                last_paused = false;
            }
        }
    });

    // Rotación automática de playlists en segundo plano
    let rot_state = state.clone();
    tokio::spawn(async move {
        let mut elapsed_sec: i64 = 0;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            elapsed_sec += 30;
            let settings = rot_state.db.get_settings();
            let enabled = settings.get("auto_rotate").and_then(|v| v.as_bool()).unwrap_or(false);
            let dn_enabled = settings.get("day_night_enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut pl_id = settings.get("active_playlist_id").and_then(|v| v.as_i64()).unwrap_or(0);
            if dn_enabled {
                let cur_hour: i64 = std::process::Command::new("date")
                    .arg("+%H")
                    .output()
                    .ok()
                    .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
                    .unwrap_or(12);
                let day_start = settings.get("day_start_hour").and_then(|v| v.as_i64()).unwrap_or(7).clamp(0, 23);
                let night_start = settings.get("night_start_hour").and_then(|v| v.as_i64()).unwrap_or(19).clamp(0, 23);
                let is_day = if day_start < night_start {
                    cur_hour >= day_start && cur_hour < night_start
                } else {
                    cur_hour >= day_start || cur_hour < night_start
                };
                let target_id = if is_day {
                    settings.get("day_playlist_id").and_then(|v| v.as_i64()).unwrap_or(0)
                } else {
                    settings.get("night_playlist_id").and_then(|v| v.as_i64()).unwrap_or(0)
                };
                if target_id > 0 {
                    pl_id = target_id;
                }
            }
            if (!enabled && !dn_enabled) || pl_id <= 0 {
                continue;
            }
            let iv_min = rot_state
                .db
                .list_playlists()
                .into_iter()
                .find(|p| p.id == pl_id)
                .map(|p| p.interval_min)
                .unwrap_or(30)
                .max(1);
            if elapsed_sec >= iv_min * 60 {
                elapsed_sec = 0;
                if let Some(wp) = rot_state.db.next_playlist_wallpaper(pl_id) {
                    let mon = settings.get("last_monitor").and_then(|v| v.as_str()).unwrap_or("default");
                    if wp.kind == "static" {
                        let _ = rot_state.engine.apply_static(&wp, mon, &settings);
                    } else {
                        let _ = rot_state.engine.apply_animated(&wp, mon, None, &settings, &std::collections::HashMap::new());
                    }
                    let _ = wallpin_core::hooks::run_post_apply_hooks(&wp.file_path, &settings);
                }
            }
        }
    });

    let listener = tokio::net::TcpListener::bind(addr).await.expect("No se pudo abrir el puerto");
    axum::serve(listener, app)
        .with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; })
        .await
        .expect("Error del servidor HTTP");
}
