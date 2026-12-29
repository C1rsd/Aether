use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ResolutionPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub width: u32,
    pub height: u32,
    pub aspect: &'static str,
    pub category: &'static str,
    pub notes: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResolutionMatch {
    pub status: &'static str, // exact | downscaled | upscaled | cropped | unknown
    pub label: &'static str,
}

pub fn resolution_catalog() -> Vec<ResolutionPreset> {
    vec![
        // ---- Clásicas / Laptops viejas y compactas ----
        ResolutionPreset { id: "800x600", label: "800×600 (SVGA)", width: 800, height: 600, aspect: "4:3", category: "Clásicas y Laptops Viejas", notes: "Monitores CRT y paneles legacy" },
        ResolutionPreset { id: "1024x768", label: "1024×768 (XGA)", width: 1024, height: 768, aspect: "4:3", category: "Clásicas y Laptops Viejas", notes: "Laptops clásicas e iPad 4:3" },
        ResolutionPreset { id: "1280x720", label: "1280×720 (HD 720p)", width: 1280, height: 720, aspect: "16:9", category: "Clásicas y Laptops Viejas", notes: "HD estándar / pantallas compactas" },
        ResolutionPreset { id: "1280x800", label: "1280×800 (WXGA)", width: 1280, height: 800, aspect: "16:10", category: "Clásicas y Laptops Viejas", notes: "MacBook 13\" antiguas / Steam Deck" },
        ResolutionPreset { id: "1280x1024", label: "1280×1024 (SXGA)", width: 1280, height: 1024, aspect: "5:4", category: "Clásicas y Laptops Viejas", notes: "Monitores cuadrados de oficina" },
        ResolutionPreset { id: "1360x768", label: "1360×768 (HD TV)", width: 1360, height: 768, aspect: "16:9", category: "Clásicas y Laptops Viejas", notes: "Televisores y monitores HD antiguos" },
        ResolutionPreset { id: "1366x768", label: "1366×768 — MacBook Air 11\" (2013)", width: 1366, height: 768, aspect: "16:9", category: "Clásicas y Laptops Viejas", notes: "MacBook Air 11\" 2010–2015, netbooks y laptops HD" },
        ResolutionPreset { id: "1400x1050", label: "1400×1050 (SXGA+)", width: 1400, height: 1050, aspect: "4:3", category: "Clásicas y Laptops Viejas", notes: "ThinkPad clásicos 4:3" },
        ResolutionPreset { id: "1440x900", label: "1440×900 (WXGA+)", width: 1440, height: 900, aspect: "16:10", category: "Clásicas y Laptops Viejas", notes: "MacBook Air 13\" (2013–2017)" },
        ResolutionPreset { id: "1600x900", label: "1600×900 (HD+)", width: 1600, height: 900, aspect: "16:9", category: "Clásicas y Laptops Viejas", notes: "Laptops 15\"/17\" de gama media" },
        ResolutionPreset { id: "1680x1050", label: "1680×1050 (WSXGA+)", width: 1680, height: 1050, aspect: "16:10", category: "Clásicas y Laptops Viejas", notes: "Monitores panorámicos clásicos" },

        // ---- Estándar y Modernas (16:9 / 16:10 / 3:2) ----
        ResolutionPreset { id: "1920x1080", label: "1920×1080 (Full HD)", width: 1920, height: 1080, aspect: "16:9", category: "Estándar y Modernas", notes: "Estándar actual en laptops y monitores" },
        ResolutionPreset { id: "1920x1200", label: "1920×1200 (WUXGA)", width: 1920, height: 1200, aspect: "16:10", category: "Estándar y Modernas", notes: "Laptops 14\"/16\" productividad" },
        ResolutionPreset { id: "2160x1440", label: "2160×1440 (3:2)", width: 2160, height: 1440, aspect: "3:2", category: "Estándar y Modernas", notes: "Huawei MateBook / laptops 3:2" },
        ResolutionPreset { id: "2256x1504", label: "2256×1504 (Framework / Surface)", width: 2256, height: 1504, aspect: "3:2", category: "Estándar y Modernas", notes: "Framework Laptop 13 y Surface Laptop" },
        ResolutionPreset { id: "2400x1600", label: "2400×1600 (3:2)", width: 2400, height: 1600, aspect: "3:2", category: "Estándar y Modernas", notes: "Surface Laptop Studio" },
        ResolutionPreset { id: "2560x1440", label: "2560×1440 (2K QHD)", width: 2560, height: 1440, aspect: "16:9", category: "Estándar y Modernas", notes: "Monitores gaming y diseño 27\"" },
        ResolutionPreset { id: "2560x1600", label: "2560×1600 (WQXGA / Retina 13\")", width: 2560, height: 1600, aspect: "16:10", category: "Estándar y Modernas", notes: "MacBook Pro/Air Retina 13\"" },
        ResolutionPreset { id: "2560x1664", label: "2560×1664 (MacBook Air 13\" M2/M3)", width: 2560, height: 1664, aspect: "16:10", category: "Estándar y Modernas", notes: "Liquid Retina 13.6\"" },
        ResolutionPreset { id: "2736x1824", label: "2736×1824 (Surface Pro)", width: 2736, height: 1824, aspect: "3:2", category: "Estándar y Modernas", notes: "Tablets/2-en-1 Windows" },
        ResolutionPreset { id: "2880x1620", label: "2880×1620 (3K 16:9)", width: 2880, height: 1620, aspect: "16:9", category: "Estándar y Modernas", notes: "Paneles OLED compactos" },
        ResolutionPreset { id: "2880x1800", label: "2880×1800 (Retina 15\" / 2.8K)", width: 2880, height: 1800, aspect: "16:10", category: "Estándar y Modernas", notes: "MacBook Pro 15\" y Zenbook OLED" },
        ResolutionPreset { id: "2880x1864", label: "2880×1864 (MacBook Air 15\" M2/M3)", width: 2880, height: 1864, aspect: "16:10", category: "Estándar y Modernas", notes: "Liquid Retina 15.3\"" },
        ResolutionPreset { id: "3024x1964", label: "3024×1964 (MacBook Pro 14\")", width: 3024, height: 1964, aspect: "14:9", category: "Estándar y Modernas", notes: "Liquid Retina XDR 14\"" },
        ResolutionPreset { id: "3072x1920", label: "3072×1920 (MacBook Pro 16\" Intel)", width: 3072, height: 1920, aspect: "16:10", category: "Estándar y Modernas", notes: "MacBook Pro 16\" (2019)" },
        ResolutionPreset { id: "3200x1800", label: "3200×1800 (QHD+)", width: 3200, height: 1800, aspect: "16:9", category: "Estándar y Modernas", notes: "Dell XPS / Yoga QHD+" },
        ResolutionPreset { id: "3456x2234", label: "3456×2234 (MacBook Pro 16\" XDR)", width: 3456, height: 2234, aspect: "16:10", category: "Estándar y Modernas", notes: "Liquid Retina XDR 16\"" },
        ResolutionPreset { id: "3840x2160", label: "3840×2160 (4K UHD)", width: 3840, height: 2160, aspect: "16:9", category: "Estándar y Modernas", notes: "Monitores y TVs 4K" },
        ResolutionPreset { id: "3840x2400", label: "3840×2400 (UHD+ 16:10)", width: 3840, height: 2400, aspect: "16:10", category: "Estándar y Modernas", notes: "XPS 15/17 4K+" },
        ResolutionPreset { id: "4096x2160", label: "4096×2160 (DCI 4K)", width: 4096, height: 2160, aspect: "17:9", category: "Estándar y Modernas", notes: "Monitores de cine y color" },

        // ---- Especiales, Ultrawide, 5K y 6K ----
        ResolutionPreset { id: "2560x1080", label: "2560×1080 (WFHD 21:9)", width: 2560, height: 1080, aspect: "21:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Ultrawide 29\"–34\"" },
        ResolutionPreset { id: "3440x1440", label: "3440×1440 (UWQHD 21:9)", width: 3440, height: 1440, aspect: "21:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Ultrawide curvo 34\"" },
        ResolutionPreset { id: "3840x1600", label: "3840×1600 (UWQHD+)", width: 3840, height: 1600, aspect: "24:10", category: "Especiales, Ultrawide y 5K/6K", notes: "Ultrawide 38\" profesional" },
        ResolutionPreset { id: "3840x1080", label: "3840×1080 (DFHD 32:9)", width: 3840, height: 1080, aspect: "32:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Super Ultrawide / Dual 1080p" },
        ResolutionPreset { id: "5120x1440", label: "5120×1440 (DQHD 32:9)", width: 5120, height: 1440, aspect: "32:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Samsung Odyssey G9 / Dual 1440p" },
        ResolutionPreset { id: "5120x2160", label: "5120×2160 (5K2K 21:9)", width: 5120, height: 2160, aspect: "21:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Ultrawide 5K creativo" },
        ResolutionPreset { id: "4480x2520", label: "4480×2520 (iMac 24\" 4.5K)", width: 4480, height: 2520, aspect: "16:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Retina 4.5K" },
        ResolutionPreset { id: "5120x2880", label: "5120×2880 (5K Retina)", width: 5120, height: 2880, aspect: "16:9", category: "Especiales, Ultrawide y 5K/6K", notes: "iMac 27\" / Studio Display" },
        ResolutionPreset { id: "6016x3384", label: "6016×3384 (6K Pro Display)", width: 6016, height: 3384, aspect: "16:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Apple Pro Display XDR" },
        ResolutionPreset { id: "7680x2160", label: "7680×2160 (Dual 4K 32:9)", width: 7680, height: 2160, aspect: "32:9", category: "Especiales, Ultrawide y 5K/6K", notes: "Odyssey Neo G9 57\" / Dual 4K" },

        // ---- Verticales y Multi-Monitor Span ----
        ResolutionPreset { id: "1080x1920", label: "1080×1920 (Vertical FHD)", width: 1080, height: 1920, aspect: "9:16", category: "Verticales y Span", notes: "Monitor secundario en retrato" },
        ResolutionPreset { id: "1440x2560", label: "1440×2560 (Vertical 2K)", width: 1440, height: 2560, aspect: "9:16", category: "Verticales y Span", notes: "Monitor 2K vertical" },
        ResolutionPreset { id: "2160x3840", label: "2160×3840 (Vertical 4K)", width: 2160, height: 3840, aspect: "9:16", category: "Verticales y Span", notes: "Monitor 4K vertical" },
        ResolutionPreset { id: "5760x1080", label: "5760×1080 (Triple FHD Span)", width: 5760, height: 1080, aspect: "48:9", category: "Verticales y Span", notes: "Tres monitores 1080p extendidos" },
        ResolutionPreset { id: "7680x1440", label: "7680×1440 (Triple 2K Span)", width: 7680, height: 1440, aspect: "48:9", category: "Verticales y Span", notes: "Tres monitores 1440p extendidos" },
    ]
}

pub fn parse_wh(res: &str) -> Option<(u32, u32)> {
    let cleaned = res.trim().to_lowercase().replace('×', "x");
    let (w, h) = cleaned.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

pub fn match_resolution(wp_res: &str, target_w: u32, target_h: u32) -> ResolutionMatch {
    let Some((w, h)) = parse_wh(wp_res) else {
        return ResolutionMatch { status: "unknown", label: "Sin res." };
    };
    if target_w == 0 || target_h == 0 {
        return ResolutionMatch { status: "unknown", label: "Sin monitor" };
    }
    if w == target_w && h == target_h {
        return ResolutionMatch { status: "exact", label: "Exacto" };
    }
    let wp_ratio = w as f64 / h as f64;
    let tg_ratio = target_w as f64 / target_h as f64;
    let ratio_diff = (wp_ratio - tg_ratio).abs() / tg_ratio;
    if ratio_diff > 0.12 {
        return ResolutionMatch { status: "cropped", label: "Recortado" };
    }
    if w >= target_w && h >= target_h {
        ResolutionMatch { status: "downscaled", label: "Superior" }
    } else {
        ResolutionMatch { status: "upscaled", label: "Reescalado" }
    }
}
