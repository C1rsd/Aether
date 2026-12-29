use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, env, process::Command};

#[derive(Debug, Clone, Serialize)]
pub struct SessionInfo {
    pub session_type: String,
    pub desktop: String,
    pub raw_desktop: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub primary: bool,
    pub source: String,
}

fn run_cmd(bin: &str, args: &[&str]) -> String {
    Command::new(bin)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn has_bin(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn detect_session() -> SessionInfo {
    let mut session_type = env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    if session_type.is_empty() {
        if env::var("WAYLAND_DISPLAY").is_ok() {
            session_type = "wayland".into();
        } else if env::var("DISPLAY").is_ok() {
            session_type = "x11".into();
        } else {
            session_type = "unknown".into();
        }
    }

    let raw_desktop = env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| env::var("DESKTOP_SESSION"))
        .or_else(|_| env::var("XDG_SESSION_DESKTOP"))
        .unwrap_or_else(|_| "unknown".into());
    let lower = raw_desktop.to_lowercase();

    let desktop = if env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok() || lower.contains("hyprland") {
        "hyprland"
    } else if env::var("SWAYSOCK").is_ok() || lower.contains("sway") {
        "sway"
    } else if env::var("NIRI_SOCKET").is_ok() || lower.contains("niri") {
        "niri"
    } else if lower.contains("kde") || lower.contains("plasma") {
        "kde"
    } else if lower.contains("gnome") {
        "gnome"
    } else if lower.contains("xfce") {
        "xfce"
    } else if lower.contains("i3") {
        "i3"
    } else if lower.contains("bspwm") {
        "bspwm"
    } else if lower.contains("river") {
        "river"
    } else {
        lower.split(':').next().unwrap_or("unknown")
    }
    .to_string();

    SessionInfo {
        session_type,
        desktop,
        raw_desktop,
    }
}

pub fn detect_monitors() -> Vec<MonitorInfo> {
    let info = detect_session();
    let mut monitors = Vec::new();

    if info.desktop == "hyprland" && has_bin("hyprctl") {
        let out = run_cmd("hyprctl", &["monitors", "-j"]);
        if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&out) {
            for m in arr {
                monitors.push(MonitorInfo {
                    name: m.get("name").and_then(|v| v.as_str()).unwrap_or("").into(),
                    width: m.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32,
                    height: m.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32,
                    refresh_rate: m.get("refreshRate").and_then(|v| v.as_f64()).unwrap_or(60.0).round() as u32,
                    primary: m.get("focused").and_then(|v| v.as_bool()).unwrap_or(false),
                    source: "hyprctl".into(),
                });
            }
        }
    }

    if monitors.is_empty() && info.desktop == "sway" && has_bin("swaymsg") {
        let out = run_cmd("swaymsg", &["-t", "get_outputs", "-r"]);
        if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&out) {
            for m in arr {
                if !m.get("active").and_then(|v| v.as_bool()).unwrap_or(true) {
                    continue;
                }
                let mode = m.get("current_mode");
                monitors.push(MonitorInfo {
                    name: m.get("name").and_then(|v| v.as_str()).unwrap_or("").into(),
                    width: mode.and_then(|x| x.get("width")).and_then(|v| v.as_u64()).unwrap_or(1920) as u32,
                    height: mode.and_then(|x| x.get("height")).and_then(|v| v.as_u64()).unwrap_or(1080) as u32,
                    refresh_rate: (mode.and_then(|x| x.get("refresh")).and_then(|v| v.as_f64()).unwrap_or(60000.0) / 1000.0).round() as u32,
                    primary: m.get("focused").and_then(|v| v.as_bool()).unwrap_or(false),
                    source: "swaymsg".into(),
                });
            }
        }
    }

    if monitors.is_empty() && info.session_type == "wayland" && has_bin("wlr-randr") {
        let out = run_cmd("wlr-randr", &[]);
        let mut cur_name: Option<String> = None;
        for line in out.lines() {
            if !line.starts_with(' ') && !line.is_empty() {
                cur_name = line.split_whitespace().next().map(|s| s.to_string());
            } else if line.contains("current") {
                if let Some(name) = cur_name.take() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if let Some((w, h)) = parts.first().and_then(|s| s.split_once('x')) {
                        if let (Ok(wv), Ok(hv)) = (w.parse::<u32>(), h.parse::<u32>()) {
                            let hz = parts
                                .iter()
                                .find_map(|p| p.parse::<f64>().ok())
                                .unwrap_or(60.0)
                                .round() as u32;
                            monitors.push(MonitorInfo {
                                name,
                                width: wv,
                                height: hv,
                                refresh_rate: hz,
                                primary: monitors.is_empty(),
                                source: "wlr-randr".into(),
                            });
                        }
                    }
                }
            }
        }
    }

    if monitors.is_empty() && has_bin("xrandr") {
        let out = run_cmd("xrandr", &["--query"]);
        for line in out.lines() {
            if line.contains(" connected") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if let Some(name) = parts.first() {
                    let mut width = 1920u32;
                    let mut height = 1080u32;
                    for token in &parts {
                        if let Some((wh, _)) = token.split_once('+') {
                            if let Some((w, h)) = wh.split_once('x') {
                                if let (Ok(wv), Ok(hv)) = (w.parse::<u32>(), h.parse::<u32>()) {
                                    width = wv;
                                    height = hv;
                                    break;
                                }
                            }
                        }
                    }
                    monitors.push(MonitorInfo {
                        name: (*name).into(),
                        width,
                        height,
                        refresh_rate: 60,
                        primary: line.contains("primary"),
                        source: "xrandr".into(),
                    });
                }
            }
        }
    }

    if monitors.is_empty() {
        monitors.push(MonitorInfo {
            name: "default".into(),
            width: 1920,
            height: 1080,
            refresh_rate: 60,
            primary: true,
            source: "fallback".into(),
        });
    }

    monitors
}

pub fn detect_tools() -> HashMap<String, bool> {
    let list = [
        "linux-wallpaperengine",
        "ffmpeg",
        "ffprobe",
        "swww",
        "swaybg",
        "hyprpaper",
        "plasma-apply-wallpaperimage",
        "gsettings",
        "feh",
        "xrandr",
        "wlr-randr",
        "hyprctl",
        "swaymsg",
        "niri",
        "sddm",
        "sddm-greeter-qt6",
        "pkexec",
        "matugen",
        "wallust",
        "wal",
    ];
    list.iter().map(|t| ((*t).to_string(), has_bin(t))).collect()
}
