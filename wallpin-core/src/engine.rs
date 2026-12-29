use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
};

use crate::{
    db::{PluginRecord, Wallpaper},
    desktop::{detect_session, has_bin},
};

#[derive(Debug, Clone, Serialize)]
pub struct ActiveProc {
    pub wallpaper_id: i64,
    pub title: String,
    pub kind: String,
    pub monitor: String,
    pub pid: u32,
    pub command: String,
    #[serde(default)]
    pub paused: bool,
}

pub struct EngineManager {
    inner: Mutex<HashMap<String, (Child, ActiveProc)>>,
}

impl EngineManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn stop(&self, monitor: &str) {
        let mut map = self.inner.lock().unwrap();
        if monitor == "all" {
            for (_, (mut child, _)) in map.drain() {
                let _ = child.kill();
                let _ = child.wait();
            }
        } else {
            for key in [monitor, "span"] {
                if let Some((mut child, _)) = map.remove(key) {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }

    pub fn set_paused(&self, monitor: &str, paused: bool) -> Result<usize, String> {
        let sig = if paused { "-STOP" } else { "-CONT" };
        let mut map = self.inner.lock().unwrap();
        let mut affected = 0usize;
        for (key, (_child, meta)) in map.iter_mut() {
            if monitor != "all" && monitor != "default" && key != monitor && key != "span" {
                continue;
            }
            if meta.pid == 0 || meta.kind == "static" {
                continue;
            }
            if meta.paused == paused {
                continue;
            }
            let ok = Command::new("kill")
                .args([sig, &meta.pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                meta.paused = paused;
                affected += 1;
            }
        }
        Ok(affected)
    }

    pub fn running(&self) -> HashMap<String, ActiveProc> {
        let mut map = self.inner.lock().unwrap();
        let mut alive = HashMap::new();
        map.retain(|k, (child, meta)| match child.try_wait() {
            Ok(None) => {
                alive.insert(k.clone(), meta.clone());
                true
            }
            _ => false,
        });
        alive
    }

    pub fn apply_animated(
        &self,
        wp: &Wallpaper,
        monitor: &str,
        span_monitors: Option<Vec<String>>,
        settings: &HashMap<String, Value>,
        overrides: &HashMap<String, Value>,
    ) -> Result<ActiveProc, String> {
        let bin = get_str(overrides, settings, "engine_bin", "linux-wallpaperengine");
        // Fallback nativo con mpvpaper en Wayland para videos si linux-wallpaperengine no está instalado
        if !has_bin(&bin) && wp.kind == "video" && has_bin("mpvpaper") && Path::new(&wp.file_path).is_file() {
            let output_target = if monitor == "default" || monitor == "all" { "*" } else { monitor };
            let silent = get_bool(overrides, settings, "silent", true);
            let mpv_opts = if silent { "no-audio loop hwdec=auto" } else { "loop hwdec=auto" };
            let mut c = Command::new("mpvpaper");
            c.args(["-o", mpv_opts, output_target, &wp.file_path])
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let cmd_str = format!("{c:?}");
            self.stop(monitor);
            let child = c.spawn().map_err(|e| format!("Error al iniciar mpvpaper: {e}"))?;
            let meta = ActiveProc {
                wallpaper_id: wp.id,
                title: wp.title.clone(),
                kind: wp.kind.clone(),
                monitor: monitor.to_string(),
                pid: child.id(),
                command: cmd_str,
                paused: false,
            };
            self.inner.lock().unwrap().insert(monitor.to_string(), (child, meta.clone()));
            return Ok(meta);
        }
        if !has_bin(&bin) {
            return Err(format!(
                "No se encontró '{bin}' (ni 'mpvpaper' para video). Instalalo en Arch con: yay -S linux-wallpaperengine-git o yay -S mpvpaper"
            ));
        }

        let target = if !wp.file_path.is_empty() && Path::new(&wp.file_path).exists() {
            wp.file_path.clone()
        } else if !wp.workshop_id.is_empty() {
            wp.workshop_id.clone()
        } else {
            wp.file_path.clone()
        };

        let mut cmd = Command::new(&bin);
        let assets = get_str(overrides, settings, "assets_dir", "");
        if !assets.is_empty() {
            cmd.args(["--assets-dir", &assets]);
        }

        if get_bool(overrides, settings, "silent", true) {
            cmd.arg("--silent");
        } else {
            let vol = get_i64(overrides, settings, "volume", 50).clamp(0, 100);
            cmd.args(["--volume", &vol.to_string()]);
        }

        let power = crate::power::detect_power();
        let battery_eco = get_bool(overrides, settings, "battery_eco", true);
        let mut fps = get_i64(overrides, settings, "fps", 30);
        if power.on_battery && battery_eco {
            let bfps = get_i64(overrides, settings, "battery_fps", 15).max(1);
            fps = fps.min(bfps);
        }
        if fps > 0 {
            cmd.args(["--fps", &fps.to_string()]);
        }

        let hwdec = get_str(overrides, settings, "hwdec", "auto");
        if ["auto", "nvdec-copy", "no"].contains(&hwdec.as_str()) {
            cmd.args(["--hwdec", &hwdec]);
        }

        let scaling = get_str(overrides, settings, "scaling", "fill");
        if ["stretch", "fit", "fill", "default"].contains(&scaling.as_str()) {
            cmd.args(["--scaling", &scaling]);
        }

        let clamping = get_str(overrides, settings, "clamping", "clamp");
        if ["clamp", "border", "repeat"].contains(&clamping.as_str()) {
            cmd.args(["--clamping", &clamping]);
        }

        if get_bool(overrides, settings, "disable_mouse", false) {
            cmd.arg("--disable-mouse");
        }
        if get_bool(overrides, settings, "disable_parallax", false) || (power.on_battery && battery_eco) {
            cmd.arg("--disable-parallax");
        }
        if get_bool(overrides, settings, "no_audio_processing", false) || (power.on_battery && battery_eco) {
            cmd.arg("--no-audio-processing");
        }
        if get_bool(overrides, settings, "no_fullscreen_pause", false) {
            cmd.arg("--no-fullscreen-pause");
        }

        let key = if let Some(list) = span_monitors.filter(|l| l.len() > 1) {
            cmd.args(["--screen-span", &list.join(","), "--bg", &target]);
            "span".to_string()
        } else if !monitor.is_empty() && monitor != "default" && monitor != "all" {
            cmd.args(["--screen-root", monitor, "--bg", &target]);
            monitor.to_string()
        } else {
            cmd.arg(&target);
            "default".to_string()
        };

        if get_bool(overrides, settings, "nvidia_gl_fix", false) {
            cmd.env("__GL_THREADED_OPTIMIZATIONS", "0");
        }

        let cmd_str = format!("{cmd:?}");
        self.stop(&key);
        let child = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Error al lanzar {bin}: {e}"))?;

        let meta = ActiveProc {
            wallpaper_id: wp.id,
            title: wp.title.clone(),
            kind: wp.kind.clone(),
            monitor: key.clone(),
            pid: child.id(),
            command: cmd_str,
            paused: false,
        };
        self.inner.lock().unwrap().insert(key, (child, meta.clone()));
        Ok(meta)
    }

    pub fn apply_plugin(
        &self,
        wp: &Wallpaper,
        plugin: &PluginRecord,
        monitor: &str,
        settings: &HashMap<String, Value>,
    ) -> Result<ActiveProc, String> {
        let entry = plugin.entry.trim();
        let entry_path = Path::new(&plugin.dir_path).join(entry);
        let bin = if entry_path.is_file() {
            entry_path.to_string_lossy().to_string()
        } else if has_bin(entry) {
            entry.to_string()
        } else {
            return Err(format!("Ejecutable del plugin no encontrado: {entry}"));
        };

        let mut cmd = Command::new(&bin);
        cmd.current_dir(&plugin.dir_path);
        for a in &plugin.args {
            cmd.arg(a);
        }
        cmd.env("WALLPIN_MONITOR", monitor);
        cmd.env("WALLPIN_WALLPAPER_ID", wp.id.to_string());
        cmd.env("WALLPIN_PORT", env::var("WALLPIN_PORT").unwrap_or_else(|_| "4782".into()));
        let dl_raw = get_str(&HashMap::new(), settings, "download_dir", "");
        let dl_dir = if !dl_raw.trim().is_empty() {
            let trimmed = dl_raw.trim();
            if let Some(rest) = trimmed.strip_prefix("~/") {
                env::var("HOME").map(|h| format!("{h}/{rest}")).unwrap_or_else(|_| trimmed.to_string())
            } else {
                trimmed.to_string()
            }
        } else {
            env::var("HOME")
                .map(|h| format!("{h}/Pictures/WallPin"))
                .unwrap_or_else(|_| ".".to_string())
        };
        let _ = fs::create_dir_all(&dl_dir);
        cmd.env("WALLPIN_DOWNLOAD_DIR", &dl_dir);
        cmd.stdout(Stdio::null()).stderr(Stdio::null());

        let cmd_str = format!("{cmd:?}");
        self.stop(monitor);
        let child = cmd
            .spawn()
            .map_err(|e| format!("Error al ejecutar plugin '{}': {e}", plugin.name))?;

        let meta = ActiveProc {
            wallpaper_id: wp.id,
            title: wp.title.clone(),
            kind: "plugin".into(),
            monitor: monitor.to_string(),
            pid: child.id(),
            command: cmd_str,
            paused: false,
        };
        self.inner
            .lock()
            .unwrap()
            .insert(monitor.to_string(), (child, meta.clone()));
        Ok(meta)
    }

    pub fn apply_static(
        &self,
        wp: &Wallpaper,
        monitor: &str,
        settings: &HashMap<String, Value>,
    ) -> Result<String, String> {
        let path = Path::new(&wp.file_path);
        if !path.is_file() {
            return Err("El archivo de imagen no existe en disco.".into());
        }
        let path_str = path.to_string_lossy().to_string();
        self.stop(monitor);

        let session = detect_session();
        let preferred = get_str(&HashMap::new(), settings, "static_backend", "auto");
        let mut candidates = Vec::new();
        if preferred != "auto" && !preferred.is_empty() {
            candidates.push(preferred);
        }
        if session.desktop == "kde" {
            candidates.push("plasma-apply-wallpaperimage".into());
        } else if session.desktop == "gnome" {
            candidates.push("gsettings".into());
        } else if session.session_type == "wayland" {
            candidates.extend(["awww".into(), "swww".into(), "swaybg".into()]);
        } else {
            candidates.push("feh".into());
        }

        for b in candidates {
            if !has_bin(&b) {
                continue;
            }
            let status = match b.as_str() {
                "awww" | "swww" => {
                    let mut c = Command::new(&b);
                    c.args(["img", &path_str, "--transition-type", "fade"]);
                    if monitor != "default" && monitor != "all" {
                        c.args(["--outputs", monitor]);
                    }
                    c.status()
                }
                "swaybg" => {
                    let mut c = Command::new("swaybg");
                    c.args(["-i", &path_str, "-m", "fill"]);
                    if monitor != "default" && monitor != "all" {
                        c.args(["-o", monitor]);
                    }
                    let child = c
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|e| e.to_string())?;
                    self.inner.lock().unwrap().insert(
                        monitor.to_string(),
                        (
                            child,
                            ActiveProc {
                                wallpaper_id: wp.id,
                                title: wp.title.clone(),
                                kind: "static".into(),
                                monitor: monitor.to_string(),
                                pid: 0,
                                command: "swaybg".into(),
                                paused: false,
                            },
                        ),
                    );
                    return Ok("swaybg".into());
                }
                "plasma-apply-wallpaperimage" => Command::new(&b).arg(&path_str).status(),
                "gsettings" => {
                    let uri = format!("file://{path_str}");
                    let _ = Command::new("gsettings")
                        .args(["set", "org.gnome.desktop.background", "picture-uri-dark", &uri])
                        .status();
                    Command::new("gsettings")
                        .args(["set", "org.gnome.desktop.background", "picture-uri", &uri])
                        .status()
                }
                "feh" => Command::new("feh").args(["--bg-fill", &path_str]).status(),
                _ => continue,
            };

            if status.map(|s| s.success()).unwrap_or(false) {
                return Ok(b);
            }
        }

        Err("No se encontró un backend estático compatible (instalá swww, swaybg o feh).".into())
    }
}

/// Detecta si el escritorio activo tiene ventanas cubriendo el fondo en Arch Linux
/// (soporta Hyprland, Sway/i3, Niri y entornos X11 como KDE/XFCE/Cinnamon/MATE/bspwm/dwm).
pub fn is_desktop_busy() -> (bool, String) {
    // 1. Hyprland
    if env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok() && has_bin("hyprctl") {
        if let Ok(out) = Command::new("hyprctl").args(["activeworkspace", "-j"]).output() {
            if out.status.success() {
                if let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) {
                    let wins = v.get("windows").and_then(|x| x.as_i64()).unwrap_or(0);
                    return (wins > 0, "hyprland".into());
                }
            }
        }
    }
    // 2. Sway / i3
    if (env::var("SWAYSOCK").is_ok() && has_bin("swaymsg")) || (env::var("I3SOCK").is_ok() && has_bin("i3-msg")) {
        let tool = if env::var("SWAYSOCK").is_ok() && has_bin("swaymsg") { "swaymsg" } else { "i3-msg" };
        if let Ok(out) = Command::new(tool).args(["-t", "get_workspaces"]).output() {
            if out.status.success() {
                if let Ok(arr) = serde_json::from_slice::<Value>(&out.stdout) {
                    if let Some(ws) = arr.as_array().and_then(|list| list.iter().find(|w| w.get("focused").and_then(|f| f.as_bool()).unwrap_or(false))) {
                        let rep = ws.get("representation").and_then(|r| r.as_str()).unwrap_or("");
                        return (!rep.is_empty(), tool.into());
                    }
                }
            }
        }
    }
    // 3. Niri
    if env::var("NIRI_SOCKET").is_ok() && has_bin("niri") {
        if let Ok(out) = Command::new("niri").args(["msg", "--json", "focused-window"]).output() {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return (!txt.is_empty() && txt != "null", "niri".into());
            }
        }
    }
    // 4. X11 genérico (KDE X11, XFCE, Cinnamon, MATE, bspwm, Openbox, dwm)
    if env::var("DISPLAY").is_ok() && has_bin("xdotool") {
        if let Ok(out) = Command::new("xdotool").args(["getactivewindow"]).output() {
            if out.status.success() {
                let win_id = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !win_id.is_empty() && win_id != "0" {
                    let name = Command::new("xdotool").args(["getwindowname", &win_id]).output()
                        .ok()
                        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_lowercase())
                        .unwrap_or_default();
                    let is_desktop = name.is_empty() || name.contains("desktop") || name.contains("escritorio") || name.contains("plasma");
                    return (!is_desktop, "x11".into());
                }
                return (false, "x11".into());
            }
        }
    }
    (false, "generic".into())
}

/// Revisa si alguna de las apps configuradas por el usuario (separadas por coma)
/// está corriendo en este momento para pausar automáticamente el fondo animado.
pub fn is_blocked_app_running(apps_csv: &str) -> Option<String> {
    let targets: Vec<String> = apps_csv
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if targets.is_empty() {
        return None;
    }
    let out = Command::new("ps").args(["-e", "-o", "comm="]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let procs = String::from_utf8_lossy(&out.stdout).to_lowercase();
    for line in procs.lines() {
        let name = line.trim();
        for t in &targets {
            if name == t.as_str() || name.contains(t.as_str()) {
                return Some(t.clone());
            }
        }
    }
    None
}

pub fn scan_steam_workshop() -> Vec<(String, String, String, String, String, String, Vec<String>)> {
    let home = PathBuf::from(env::var("HOME").unwrap_or_else(|_| ".".into()));
    let roots = [
        home.join(".local/share/Steam/steamapps/workshop/content/431960"),
        home.join(".steam/steam/steamapps/workshop/content/431960"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/workshop/content/431960"),
    ];

    let mut found = Vec::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(root) else { continue };
        for entry in entries.flatten() {
            let dir = entry.path();
            let pj = dir.join("project.json");
            if !pj.is_file() {
                continue;
            }
            let Ok(text) = fs::read_to_string(&pj) else { continue };
            let Ok(meta) = serde_json::from_str::<Value>(&text) else { continue };
            let wid = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
            let title = meta
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(&wid)
                .to_string();
            let desc = meta
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let wp_type = meta
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("scene")
                .to_lowercase();
            let preview = meta
                .get("preview")
                .and_then(|v| v.as_str())
                .map(|p| dir.join(p))
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let mut tags: Vec<String> = meta
                .get("tags")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
                        .collect()
                })
                .unwrap_or_default();
            tags.push(wp_type.clone());
            found.push((
                wid,
                title,
                desc,
                wp_type,
                dir.to_string_lossy().to_string(),
                preview,
                tags,
            ));
        }
    }
    found
}

fn get_str(a: &HashMap<String, Value>, b: &HashMap<String, Value>, k: &str, def: &str) -> String {
    a.get(k)
        .or_else(|| b.get(k))
        .and_then(|v| v.as_str())
        .unwrap_or(def)
        .to_string()
}

fn get_i64(a: &HashMap<String, Value>, b: &HashMap<String, Value>, k: &str, def: i64) -> i64 {
    a.get(k)
        .or_else(|| b.get(k))
        .and_then(|v| v.as_i64())
        .unwrap_or(def)
}

fn get_bool(a: &HashMap<String, Value>, b: &HashMap<String, Value>, k: &str, def: bool) -> bool {
    a.get(k)
        .or_else(|| b.get(k))
        .and_then(|v| v.as_bool())
        .unwrap_or(def)
}
