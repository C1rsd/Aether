use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[derive(Debug, Clone, Default, Serialize)]
pub struct MediaMetadata {
    pub resolution: String,
    pub aspect_ratio: String,
    pub orientation: String,
    pub file_size: u64,
    pub format: String,
    pub fps: f64,
    pub duration_sec: f64,
    pub codec: String,
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn classify_aspect(width: u64, height: u64) -> (String, String) {
    if width == 0 || height == 0 {
        return ("16:9".into(), "landscape".into());
    }
    let ratio = width as f64 / height as f64;
    if ratio >= 2.15 {
        ("21:9".into(), "ultrawide".into())
    } else if ratio >= 1.55 {
        ("16:9".into(), "landscape".into())
    } else if ratio >= 1.2 {
        ("4:3".into(), "landscape".into())
    } else if ratio >= 0.85 {
        ("1:1".into(), "square".into())
    } else {
        ("9:16".into(), "portrait".into())
    }
}

pub fn dir_size(path: &Path) -> u64 {
    if path.is_file() {
        return fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            total += if p.is_dir() {
                dir_size(&p)
            } else {
                fs::metadata(&p).map(|m| m.len()).unwrap_or(0)
            };
        }
    }
    total
}

/// Extrae metadatos técnicos de imágenes, videos o GIF usando ffprobe (si está disponible).
pub fn inspect_media(path: &Path) -> MediaMetadata {
    let mut meta = MediaMetadata {
        file_size: dir_size(path),
        format: path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_uppercase(),
        aspect_ratio: "16:9".into(),
        orientation: "landscape".into(),
        ..Default::default()
    };

    if !path.is_file() {
        return meta;
    }

    let output = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_streams",
            "-show_format",
        ])
        .arg(path)
        .output();

    let Ok(out) = output else { return meta };
    if !out.status.success() {
        return meta;
    }
    let Ok(val) = serde_json::from_slice::<Value>(&out.stdout) else {
        return meta;
    };

    if let Some(dur) = val
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
    {
        meta.duration_sec = (dur * 10.0).round() / 10.0;
    }

    if let Some(streams) = val.get("streams").and_then(|s| s.as_array()) {
        if let Some(vs) = streams
            .iter()
            .find(|s| s.get("codec_type").and_then(|t| t.as_str()) == Some("video"))
        {
            let w = vs.get("width").and_then(|x| x.as_u64()).unwrap_or(0);
            let h = vs.get("height").and_then(|x| x.as_u64()).unwrap_or(0);
            if w > 0 && h > 0 {
                meta.resolution = format!("{w}×{h}");
                let (ar, ori) = classify_aspect(w, h);
                meta.aspect_ratio = ar;
                meta.orientation = ori;
            }
            if let Some(c) = vs.get("codec_name").and_then(|x| x.as_str()) {
                meta.codec = c.to_uppercase();
            }
            if let Some(fps_str) = vs.get("avg_frame_rate").and_then(|x| x.as_str()) {
                if let Some((num, den)) = fps_str.split_once('/') {
                    if let (Ok(n), Ok(d)) = (num.parse::<f64>(), den.parse::<f64>()) {
                        if d > 0.0 && n > 0.0 {
                            meta.fps = ((n / d) * 10.0).round() / 10.0;
                        }
                    }
                }
            }
        }
    }

    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    if ["png", "jpg", "jpeg", "webp", "bmp"].contains(&extension.as_str()) {
        meta.fps = 0.0;
        meta.duration_sec = 0.0;
    }
    meta
}


#[derive(Debug, Clone, Serialize)]
pub struct MonitorCompat {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub status: &'static str, // exact | downscaled | upscaled | cropped | unknown
    pub label: &'static str,
    pub fits_well: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SddmCompat {
    pub compatible: bool,
    pub mode: &'static str, // static | video+fallback | incompatible
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct QualityReport {
    pub tier: &'static str, // excelente | buena | aceptable | baja
    pub score: u8,
    pub is_good_quality: bool,
    pub warnings: Vec<String>,
    pub monitor_compat: Vec<MonitorCompat>,
    pub sddm_compat: SddmCompat,
}

pub fn evaluate_quality(
    resolution: &str,
    kind: &str,
    fps: f64,
    file_size: u64,
    format: &str,
    monitors: &[crate::desktop::MonitorInfo],
    has_qt_multimedia: bool,
) -> QualityReport {
    let mut score: i32 = 85;
    let mut warnings = Vec::new();
    let wh = crate::resolutions::parse_wh(resolution);

    if let Some((w, h)) = wh {
        let pixels = w as u64 * h as u64;
        if pixels >= 3840 * 2160 {
            score = 100;
        } else if pixels >= 2560 * 1440 {
            score = 95;
        } else if pixels >= 1920 * 1080 {
            score = 88;
        } else if pixels >= 1366 * 768 {
            score = 72;
            warnings.push(format!("Resolución {w}×{h}: ideal para laptops compactas (ej. Air 11\" 2013), puede verse suave en monitores 1080p/2K/4K."));
        } else if pixels >= 1024 * 600 {
            score = 52;
            warnings.push(format!("Resolución baja ({w}×{h}). Se recomienda al menos 1366×768 o 1920×1080."));
        } else {
            score = 30;
            warnings.push(format!("Muy baja resolución ({w}×{h}): se verá pixelado en la mayoría de pantallas."));
        }
    } else if kind == "static" || kind == "video" {
        score = 60;
        warnings.push("No se pudo detectar la resolución exacta (instalá ffprobe para inspección completa).".into());
    }

    if kind == "video" {
        if fps > 0.0 && fps < 20.0 {
            score -= 22;
            warnings.push(format!("FPS muy bajos ({fps:.0} FPS): la animación puede verse entrecortada."));
        } else if fps >= 59.0 {
            score = (score + 5).min(100);
        }
        if file_size > 200 * 1024 * 1024 {
            score -= 8;
            warnings.push("Archivo muy pesado (>200 MB): puede tardar en cargar o consumir más RAM.".into());
        }
    } else if kind == "static" && file_size > 0 && file_size < 45 * 1024 {
        score -= 20;
        warnings.push("Imagen demasiado liviana (<45 KB): posible alta compresión o baja calidad.".into());
    }

    let monitor_compat: Vec<MonitorCompat> = monitors
        .iter()
        .map(|m| {
            let mt = crate::resolutions::match_resolution(resolution, m.width, m.height);
            let fits_well = matches!(mt.status, "exact" | "downscaled");
            MonitorCompat {
                name: m.name.clone(),
                width: m.width,
                height: m.height,
                status: mt.status,
                label: mt.label,
                fits_well,
            }
        })
        .collect();

    if !monitor_compat.is_empty() && monitor_compat.iter().all(|m| m.status == "upscaled") {
        score -= 10;
        warnings.push("Es más pequeño que tus monitores actuales (tendrá que reescalarse).".into());
    } else if !monitor_compat.is_empty() && monitor_compat.iter().all(|m| m.status == "cropped") {
        score -= 8;
        warnings.push("La proporción no coincide con tus monitores (se recortarán bordes).".into());
    }

    let fmt_l = format.trim().to_lowercase();
    let sddm_compat = if kind == "static" || ["png", "jpg", "jpeg", "webp", "bmp"].contains(&fmt_l.as_str()) {
        SddmCompat {
            compatible: true,
            mode: "static",
            note: "100% compatible con SDDM (no requiere qt6-multimedia).".into(),
        }
    } else if kind == "video" || ["mp4", "webm", "mkv", "mov"].contains(&fmt_l.as_str()) {
        SddmCompat {
            compatible: true,
            mode: "video+fallback",
            note: if has_qt_multimedia {
                "Video compatible con SDDM (con fotograma de respaldo).".into()
            } else {
                "Usable en SDDM: instala qt6-multimedia para reproducir el video (se usará imagen fija como respaldo).".into()
            },
        }
    } else {
        SddmCompat {
            compatible: false,
            mode: "incompatible",
            note: "Las escenas WE/plugins complejos no corren directo en SDDM; exportá una imagen o video como respaldo.".into(),
        }
    };

    let final_score = score.clamp(0, 100) as u8;
    let tier = if final_score >= 88 {
        "excelente"
    } else if final_score >= 70 {
        "buena"
    } else if final_score >= 50 {
        "aceptable"
    } else {
        "baja"
    };

    QualityReport {
        tier,
        score: final_score,
        is_good_quality: final_score >= 70,
        warnings,
        monitor_compat,
        sddm_compat,
    }
}


/// Calcula el hash SHA-256 de un archivo local para detectar duplicados exactos.
pub fn compute_sha256(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}
