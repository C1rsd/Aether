use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Clone, Serialize)]
pub struct PowerInfo {
    pub on_battery: bool,
    pub status: String,
    pub capacity_pct: Option<u8>,
    pub device: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PerformancePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub fps: i64,
    pub battery_fps: i64,
    pub hwdec: &'static str,
    pub disable_parallax: bool,
    pub disable_mouse: bool,
    pub no_audio_processing: bool,
}

pub fn detect_power() -> PowerInfo {
    let base = Path::new("/sys/class/power_supply");
    if let Ok(entries) = fs::read_dir(base) {
        for entry in entries.flatten() {
            let path = entry.path();
            let ptype = fs::read_to_string(path.join("type"))
                .unwrap_or_default()
                .trim()
                .to_string();
            if ptype == "Battery" {
                let status = fs::read_to_string(path.join("status"))
                    .unwrap_or_else(|_| "Unknown".into())
                    .trim()
                    .to_string();
                let capacity_pct = fs::read_to_string(path.join("capacity"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u8>().ok());
                let on_battery = status.eq_ignore_ascii_case("Discharging");
                return PowerInfo {
                    on_battery,
                    status,
                    capacity_pct,
                    device: entry.file_name().to_string_lossy().to_string(),
                };
            }
        }
    }
    PowerInfo {
        on_battery: false,
        status: "AC".into(),
        capacity_pct: None,
        device: "desktop".into(),
    }
}

pub fn presets() -> Vec<PerformancePreset> {
    vec![
        PerformancePreset {
            id: "eco",
            name: "Eco (Laptop / Intel HD)",
            description: "Ideal para MacBook Air 2013 y equipos en batería: baja FPS, usa decodificación por hardware y desactiva parallax.",
            fps: 30,
            battery_fps: 15,
            hwdec: "auto",
            disable_parallax: true,
            disable_mouse: true,
            no_audio_processing: true,
        },
        PerformancePreset {
            id: "balanced",
            name: "Balanceado",
            description: "Buena fluidez con consumo moderado. Recomendado para uso diario.",
            fps: 60,
            battery_fps: 24,
            hwdec: "auto",
            disable_parallax: false,
            disable_mouse: false,
            no_audio_processing: false,
        },
        PerformancePreset {
            id: "ultra",
            name: "Ultra",
            description: "Calidad máxima y alta tasa de cuadros para escritorios o laptops conectadas.",
            fps: 120,
            battery_fps: 30,
            hwdec: "auto",
            disable_parallax: false,
            disable_mouse: false,
            no_audio_processing: false,
        },
    ]
}

pub fn preset_settings_map(id: &str) -> Option<HashMap<String, Value>> {
    let p = presets().into_iter().find(|x| x.id == id)?;
    let mut m = HashMap::new();
    m.insert("perf_preset".into(), json!(p.id));
    m.insert("fps".into(), json!(p.fps));
    m.insert("battery_fps".into(), json!(p.battery_fps));
    m.insert("hwdec".into(), json!(p.hwdec));
    m.insert("disable_parallax".into(), json!(p.disable_parallax));
    m.insert("disable_mouse".into(), json!(p.disable_mouse));
    m.insert("no_audio_processing".into(), json!(p.no_audio_processing));
    Some(m)
}
