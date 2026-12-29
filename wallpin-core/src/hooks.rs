use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, path::Path, process::{Command, Stdio}};

use crate::desktop::has_bin;

#[derive(Debug, Clone, Serialize)]
pub struct HookResult {
    pub tool: String,
    pub ok: bool,
    pub message: String,
}

/// Ejecuta hooks post_apply (matugen, wallust, pywal o comando personalizado).
pub fn run_post_apply_hooks(wallpaper_path: &str, settings: &HashMap<String, Value>) -> Vec<HookResult> {
    let mut results = Vec::new();
    let mode = settings
        .get("theme_hook")
        .and_then(|v| v.as_str())
        .unwrap_or("none")
        .trim()
        .to_lowercase();

    if wallpaper_path.is_empty() || !Path::new(wallpaper_path).exists() {
        return results;
    }

    match mode.as_str() {
        "matugen" => {
            if has_bin("matugen") {
                let ok = Command::new("matugen")
                    .args(["image", wallpaper_path])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                results.push(HookResult { tool: "matugen".into(), ok, message: if ok { "Paleta Material You aplicada".into() } else { "matugen devolvió error".into() } });
            } else {
                results.push(HookResult { tool: "matugen".into(), ok: false, message: "matugen no está instalado".into() });
            }
        }
        "wallust" => {
            if has_bin("wallust") {
                let ok = Command::new("wallust")
                    .args(["run", wallpaper_path])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                results.push(HookResult { tool: "wallust".into(), ok, message: if ok { "Tema wallust aplicado".into() } else { "wallust devolvió error".into() } });
            } else {
                results.push(HookResult { tool: "wallust".into(), ok: false, message: "wallust no está instalado".into() });
            }
        }
        "pywal" => {
            if has_bin("wal") {
                let ok = Command::new("wal")
                    .args(["-i", wallpaper_path, "-n", "-q"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                results.push(HookResult { tool: "pywal".into(), ok, message: if ok { "Paleta pywal aplicada".into() } else { "pywal devolvió error".into() } });
            } else {
                results.push(HookResult { tool: "pywal".into(), ok: false, message: "pywal (wal) no está instalado".into() });
            }
        }
        _ => {}
    }

    let custom = settings
        .get("post_apply_cmd")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if !custom.is_empty() {
        let ok = Command::new("sh")
            .args(["-c", custom])
            .env("WALLPAPER", wallpaper_path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok();
        results.push(HookResult {
            tool: "custom".into(),
            ok,
            message: if ok { "Hook personalizado lanzado".into() } else { "Error al lanzar hook".into() },
        });
    }

    results
}

/// Consulta propiedades disponibles de una escena usando `linux-wallpaperengine --list-properties`.
pub fn list_we_properties(engine_bin: &str, target: &str) -> Result<String, String> {
    if !has_bin(engine_bin) {
        return Err(format!("No se encontró '{engine_bin}' en el sistema."));
    }
    let out = Command::new(engine_bin)
        .args(["--list-properties", target])
        .output()
        .map_err(|e| format!("Error ejecutando {engine_bin}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !stdout.is_empty() {
        Ok(stdout)
    } else if !stderr.is_empty() {
        Ok(stderr)
    } else {
        Ok("Este fondo no expone propiedades editables.".into())
    }
}
