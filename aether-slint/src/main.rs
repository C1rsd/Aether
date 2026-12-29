use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ModelRc, VecModel};
use wallpin_core::{
    db::Database,
    default_data_dir,
    desktop::{detect_monitors, detect_session},
    engine::{scan_steam_workshop, EngineManager},
};

slint::include_modules!();

fn build_cards(db: &Database, query: &str, kind: &str) -> Vec<CardItem> {
    let items = db.list_wallpapers(query, kind, "", "all", "recent", None);
    if items.is_empty() {
        return vec![
            CardItem {
                id: -1,
                title: "NEBULA / AFTERGLOW".into(),
                creator: "demo · subí o escaneá Workshop".into(),
                category: "SPACE / ABSTRACT".into(),
                badge: "DEMO".into(),
                symbol: "✧".into(),
                palette: slint::Color::from_rgb_u8(53, 73, 104),
                accent: slint::Color::from_rgb_u8(178, 200, 233),
            },
            CardItem {
                id: -2,
                title: "SILENT HORIZON".into(),
                creator: "demo · estático o animado".into(),
                category: "NATURE / AMBIENT".into(),
                badge: "DEMO".into(),
                symbol: "◌".into(),
                palette: slint::Color::from_rgb_u8(64, 92, 88),
                accent: slint::Color::from_rgb_u8(181, 201, 169),
            },
            CardItem {
                id: -3,
                title: "CHROMA / DRIFT".into(),
                creator: "demo · plugin compatible".into(),
                category: "PLUGIN / 3D".into(),
                badge: "PLUGIN".into(),
                symbol: "◈".into(),
                palette: slint::Color::from_rgb_u8(80, 61, 100),
                accent: slint::Color::from_rgb_u8(209, 166, 233),
            },
        ];
    }

    let palettes = [
        ((53, 73, 104), (178, 200, 233), "✧"),
        ((64, 92, 88), (181, 201, 169), "◌"),
        ((80, 61, 100), (209, 166, 233), "◈"),
        ((46, 62, 89), (131, 170, 255), "✦"),
    ];

    items
        .into_iter()
        .enumerate()
        .map(|(idx, wp)| {
            let ((r, g, b), (ar, ag, ab), sym) = palettes[idx % palettes.len()];
            let badge = match wp.kind.as_str() {
                "static" => "ESTÉTICO",
                "plugin" => "PLUGIN",
                "video" => "VIDEO",
                "scene" => "ESCENA WE",
                _ => "LIVE",
            };
            CardItem {
                id: wp.id as i32,
                title: wp.title.into(),
                creator: format!("por {}", wp.author).into(),
                category: wp.kind.to_uppercase().into(),
                badge: badge.into(),
                symbol: sym.into(),
                palette: slint::Color::from_rgb_u8(r, g, b),
                accent: slint::Color::from_rgb_u8(ar, ag, ab),
            }
        })
        .collect()
}

fn main() -> Result<(), slint::PlatformError> {
    let data_dir = default_data_dir();
    let db = Arc::new(Database::new(data_dir).expect("No se pudo abrir SQLite de WallPin"));
    let engine = Arc::new(EngineManager::new());

    let session = detect_session();
    let monitors = detect_monitors();
    let default_monitor = monitors
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "default".into());

    let ui = MainWindow::new()?;
    ui.set_session_label(format!("{} · {} · {}", session.desktop, session.session_type, default_monitor).into());
    ui.set_active_monitor(default_monitor.clone().into());
    ui.set_status_message("Motor listo · v2.3.1.0".into());

    let initial_cards = Rc::new(VecModel::from(build_cards(&db, "", "all")));
    ui.set_cards(ModelRc::from(initial_cards.clone()));
    if let Some(first) = initial_cards.row_data(0) {
        ui.set_selected_id(first.id);
        ui.set_selected_wallpaper(first.title);
    }

    // Buscar en vivo
    {
        let db = db.clone();
        let ui_weak = ui.as_weak();
        ui.on_search_changed(move |q| {
            if let Some(ui) = ui_weak.upgrade() {
                let kind = ui.get_active_filter().to_string();
                let cards = Rc::new(VecModel::from(build_cards(&db, &q, &kind)));
                ui.set_cards(ModelRc::from(cards));
            }
        });
    }

    // Filtrar por tipo
    {
        let db = db.clone();
        let ui_weak = ui.as_weak();
        ui.on_filter_changed(move |kind| {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_active_filter(kind.clone());
                let q = ui.get_search_query().to_string();
                let cards = Rc::new(VecModel::from(build_cards(&db, &q, &kind)));
                ui.set_cards(ModelRc::from(cards));
            }
        });
    }

    // Aplicar fondo real usando wallpin-core (motores locales / escenas WE opcionales / plugin)
    {
        let db = db.clone();
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        let monitor = default_monitor.clone();
        ui.on_apply_wallpaper(move |id| {
            let Some(ui) = ui_weak.upgrade() else { return };
            if id <= 0 {
                ui.set_status_message("Tarjeta de demo: escaneá Steam Workshop o subí un fondo desde la versión Web.".into());
                return;
            }
            let Some(wp) = db.get_wallpaper(id as i64) else {
                ui.set_status_message("No se encontró el fondo en SQLite.".into());
                return;
            };
            let settings = db.get_settings();
            let result = if wp.kind == "static" {
                engine
                    .apply_static(&wp, &monitor, &settings)
                    .map(|b| format!("Aplicado en {monitor} con {b}"))
            } else if wp.kind == "plugin" {
                match db.get_plugin(&wp.plugin_id) {
                    Some(p) => engine
                        .apply_plugin(&wp, &p, &monitor)
                        .map(|m| format!("Plugin '{}' activo (PID {})", p.name, m.pid)),
                    None => Err("Plugin asociado no encontrado.".into()),
                }
            } else {
                engine
                    .apply_animated(&wp, &monitor, None, &settings, &HashMap::new())
                    .map(|m| format!("Motor animado activo en {} (PID {})", m.monitor, m.pid))
            };

            match result {
                Ok(msg) => {
                    db.increment_downloads(id as i64);
                    ui.set_status_message(msg.into());
                }
                Err(err) => ui.set_status_message(err.into()),
            }
        });
    }

    // Escanear Steam Workshop local
    {
        let db = db.clone();
        let ui_weak = ui.as_weak();
        ui.on_scan_workshop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let items = scan_steam_workshop();
            let found = items.len();
            let mut imported = 0usize;
            for (wid, title, desc, kind, dir, preview, tags) in items {
                if db.exists_workshop(&wid) {
                    continue;
                }
                if db
                    .insert_wallpaper(
                        &title,
                        &desc,
                        "Steam Workshop",
                        &kind,
                        "workshop",
                        &wid,
                        "",
                        &dir,
                        &preview,
                        &tags,
                        "",
                        "16:9",
                    )
                    .is_ok()
                {
                    imported += 1;
                }
            }
            let cards = Rc::new(VecModel::from(build_cards(&db, "", "all")));
            ui.set_cards(ModelRc::from(cards));
            ui.set_status_message(format!("Workshop: {found} encontrados, {imported} nuevos importados.").into());
        });
    }

    // Detener motor
    {
        let engine = engine.clone();
        let ui_weak = ui.as_weak();
        ui.on_stop_engine(move || {
            engine.stop("all");
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_status_message("Motor detenido.".into());
            }
        });
    }

    ui.run()
}
