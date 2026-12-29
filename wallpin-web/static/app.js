const state = {
  view: "explore",
  kind: "all",
  tag: "",
  q: "",
  sort: "recent",
  orientation: "all",
  rating: "all",
  resolution: "all",
  excludeTags: "",
  minScore: 0,
  resolutions: [],
  playlists: [],
  boardId: null,
  system: null,
  boards: [],
  items: [],
  allItems: [],
  showLocal: localStorage.getItem("aether_show_local") === "1",
  selected: null,
  activeWallpaper: null,
  user: null,
  token: localStorage.getItem("wallpin_token") || "",
};

const el = (id) => document.getElementById(id);

function toast(msg, isError = false) {
  const n = document.createElement("div");
  n.className = `toast${isError ? " error" : ""}`;
  n.textContent = msg;
  el("toastContainer").appendChild(n);
  setTimeout(() => n.remove(), 3400);
}

async function api(url, opts = {}) {
  const headers = { ...(opts.headers || {}) };
  if (state.token) headers["Authorization"] = `Bearer ${state.token}`;
  const res = await fetch(url, { ...opts, headers });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(data.error || `Error HTTP ${res.status}`);
  return data;
}

function escapeHtml(text) {
  const d = document.createElement("div");
  d.textContent = text ?? "";
  return d.innerHTML;
}

function displayTitle(wp) {
  const original = wp?.title || "Sin título";
  if (wp?.source !== "local") return original;
  const sourcePath = String(wp?.file_path || original);
  let name = (sourcePath.split(/[\\/]/).pop() || original)
    .replace(/\.[^.]+$/, "")
    .replace(/uhdpaper\.com/gi, "")
    .replace(/[_-]+/g, " ")
    .replace(/\b\d+x\d+\b/gi, " ")
    .replace(/\b\d{3,4}(?:p|k)\b/gi, " ")
    .replace(/\b\d{10,}\b/g, " ")
    .replace(/\b\d{3,}\b/g, " ")
    .replace(/\S*@\S*/g, " ")
    .replace(/^(ddg|4kwall|wallhaven)\b/gi, "")
    .replace(/\s+/g, " ")
    .trim();
  name = name.replace(/^[\s@#-]+|[\s@#-]+$/g, "");
  if (name.length < 3 || /^\d+$/.test(name) || /^ddg$/i.test(name)) {
    const parts = sourcePath.split(/[\\/]/).filter(Boolean);
    const folder = parts.length > 1 ? parts[parts.length - 2] : "Local";
    return `${folder} · Fondo local`;
  }
  return name;
}

function kindMeta(kind) {
  if (kind === "static") return { label: tr("kind_static", "Estático"), cls: "" };
  if (kind === "video") return { label: tr("kind_video", "Video"), cls: "" };
  if (kind === "animated") return { label: tr("kind_animated", "Animado"), cls: "" };
  if (kind === "scene") return { label: tr("kind_scene", "Escena WE"), cls: "" };
  if (kind === "plugin") return { label: tr("kind_plugin", "Plugin"), cls: "plugin" };
  return { label: tr("kind_live", "Live"), cls: "" };
}

function updateAccountUI() {
  if (state.user) {
    el("avatarInitial").textContent = (state.user.display_name || state.user.username || "U")[0].toUpperCase();
    el("accountLabel").textContent = state.user.display_name || state.user.username;
    el("authLoggedOut").hidden = true;
    el("authLoggedIn").hidden = false;
    el("profileName").textContent = state.user.display_name;
    el("profileUsername").textContent = `@${state.user.username}`;
    el("profileBio").textContent = state.user.bio || "Sin biografía.";
  } else {
    el("avatarInitial").textContent = "?";
    el("accountLabel").textContent = tr("top_login", "Entrar");
    el("authLoggedOut").hidden = false;
    el("authLoggedIn").hidden = true;
  }
}

async function loadMe() {
  if (!state.token) return updateAccountUI();
  try {
    const { user } = await api("/api/auth/me");
    state.user = user;
    if (!user) { state.token = ""; localStorage.removeItem("wallpin_token"); }
  } catch (_) {}
  updateAccountUI();
}

const tr = (key, fallback) => window.t ? window.t(key) : fallback;

function selectionColorForKind(kind) {
  return ({ static: "#83aaff", video: "#b69dff", scene: "#7ef0c2", plugin: "#88c0d0" })[kind] || "#83aaff";
}

function updateSelectionTheme(wp) {
  const hero = el("heroBanner");
  document.body.classList.toggle("has-selection", Boolean(wp));
  if (hero) {
    hero.classList.toggle("has-selection", Boolean(wp));
    if (wp?.thumb_url) {
      const safeUrl = encodeURI(String(wp.thumb_url)).replace(/"/g, "%22");
      hero.style.setProperty("--hero-image", `url("${safeUrl}")`);
    } else {
      hero.style.removeProperty("--hero-image");
    }
  }
  document.documentElement.style.setProperty("--selection-accent", selectionColorForKind(wp?.kind));
  if (!wp?.thumb_url) return;

  const img = new Image();
  img.onload = () => {
    if (state.selected?.id !== wp.id) return;
    try {
      const canvas = document.createElement("canvas");
      canvas.width = 8;
      canvas.height = 8;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(img, 0, 0, 8, 8);
      const data = ctx.getImageData(0, 0, 8, 8).data;
      let r = 0, g = 0, b = 0, count = 0;
      for (let i = 0; i < data.length; i += 4) {
        if (data[i + 3] < 128) continue;
        r += data[i]; g += data[i + 1]; b += data[i + 2]; count += 1;
      }
      if (!count) return;
      r = Math.round(r / count); g = Math.round(g / count); b = Math.round(b / count);
      const boost = Math.max(0, 150 - Math.max(r, g, b));
      const color = `rgb(${Math.min(255, r + boost)}, ${Math.min(255, g + boost)}, ${Math.min(255, b + boost)})`;
      document.documentElement.style.setProperty("--selection-accent", color);
    } catch (_) {}
  };
  img.src = wp.thumb_url;
}

function setSelected(wp) {
  state.selected = wp;
  el("nowSelectedTitle").textContent = wp ? displayTitle(wp) : tr("no_selection", "Ningún fondo seleccionado");
  el("nowSelectedMeta").textContent = wp
    ? `${kindMeta(wp.kind).label}${wp.resolution ? " · " + wp.resolution : ""}${wp.file_size_human ? " · " + wp.file_size_human : ""}`
    : tr("preview_mode", "Modo preview");
  el("nowApplyBtn").disabled = !wp;
  document.querySelectorAll(".pin-card").forEach((c) => {
    c.classList.toggle("selected", wp && Number(c.dataset.id) === wp.id);
  });
  updateSelectionTheme(wp);
}

function populateMonitors(monitors) {
  [el("monitorSelect"), el("detailMonitor")].forEach((sel) => {
    const prev = sel.value;
    sel.innerHTML = "";
    const list = monitors || [];
    list.forEach((m, index) => {
      const o = document.createElement("option");
      const label = m.primary || list.length === 1 ? tr("my_monitor", "Mi monitor") : `Pantalla ${index + 1}`;
      o.value = m.name;
      o.textContent = `${label} · ${m.width}×${m.height}`;
      o.title = m.name;
      sel.appendChild(o);
    });
    if (prev && [...sel.options].some((x) => x.value === prev)) sel.value = prev;
  });
  el("spanWrap").hidden = !monitors || monitors.length < 2;
}

function parseWH(res) {
  if (!res) return null;
  const m = String(res).toLowerCase().replace("×", "x").match(/^(\d+)\s*x\s*(\d+)$/);
  return m ? [Number(m[1]), Number(m[2])] : null;
}

function getTargetMonitorWH() {
  const sel = el("monitorSelect")?.value;
  const mons = state.system?.monitors || [];
  const mon = mons.find((m) => m.name === sel) || mons.find((m) => m.primary) || mons[0];
  return mon ? [mon.width, mon.height] : [1920, 1080];
}

function computeResMatch(wpRes) {
  const wh = parseWH(wpRes);
  const [tw, th] = getTargetMonitorWH();
  if (!wh || !tw || !th) return null;
  const [w, h] = wh;
  if (w === tw && h === th) return { cls: "exact", label: tr("res_exact", "Exacto") };
  const diff = Math.abs(w / h - tw / th) / (tw / th);
  if (diff > 0.12) return { cls: "cropped", label: tr("res_cropped", "Recortado") };
  return w >= tw && h >= th
    ? { cls: "downscaled", label: tr("res_downscaled", "Superior") }
    : { cls: "upscaled", label: tr("res_upscaled", "Reescalado") };
}

async function loadResolutions() {
  try {
    const { items } = await api("/api/resolutions");
    state.resolutions = items || [];
    const sel = el("resolutionFilter");
    if (!sel) return;
    sel.innerHTML = `<option value="all">${tr("filter_all", "Todas")}</option>`;
    const groups = {};
    state.resolutions.forEach((r) => {
      (groups[r.category] = groups[r.category] || []).push(r);
    });
    Object.entries(groups).forEach(([cat, list]) => {
      const og = document.createElement("optgroup");
      og.label = cat;
      list.forEach((r) => {
        const o = document.createElement("option");
        o.value = r.id;
        o.textContent = r.label;
        og.appendChild(o);
      });
      sel.appendChild(og);
    });
  } catch (_) {}
}

function updatePowerUI() {
  const p = state.system?.power;
  const lbl = el("powerStatusLabel");
  if (lbl && p) {
    const pct = p.capacity_pct != null ? ` ${p.capacity_pct}%` : "";
    lbl.textContent = p.on_battery ? `Batería${pct} (Eco)` : `AC${pct} (${p.status})`;
  }
  const activePreset = state.system?.settings?.perf_preset || "balanced";
  document.querySelectorAll("#presetPills button").forEach((b) => {
    b.classList.toggle("active", b.dataset.preset === activePreset);
  });
}

function switchSddmTab(tab) {
  document.querySelectorAll("[data-sddm-tab]").forEach((button) => {
    button.classList.toggle("active", button.dataset.sddmTab === tab);
  });
  if (el("sddmLocalPane")) el("sddmLocalPane").hidden = tab !== "local";
  if (el("sddmReposPane")) el("sddmReposPane").hidden = tab !== "repos";
  if (tab === "repos") loadSddmRepos();
  else updateSddmUI();
}

function updateSddmUI() {
  const s = state.system?.sddm;
  const status = el("sddmStatusText");
  if (!status || !s) return;
  const parts = [s.has_sddm ? "SDDM detectado" : "SDDM no instalado"];
  if (s.config_active) parts.push("Tema activo en /etc/sddm.conf.d");
  if (s.staged_wallpaper_title) parts.push(`Preparado: ${s.staged_wallpaper_title}`);
  status.textContent = parts.join(" · ");
  const badges = el("sddmLocalStatus");
  if (badges) {
    badges.innerHTML = [
      `<span class="${s.has_sddm ? "ok" : ""}">${s.has_sddm ? "SDDM listo" : "SDDM ausente"}</span>`,
      `<span class="${s.system_theme_installed ? "ok" : ""}">${s.system_theme_installed ? "Tema instalado" : "Tema no instalado"}</span>`,
      `<span class="${s.config_active ? "ok" : ""}">${s.config_active ? "Config activo" : "Config inactivo"}</span>`,
    ].join("");
  }
  const disabled = !state.selected;
  if (el("sddmPrepareBtn")) el("sddmPrepareBtn").disabled = disabled;
  if (el("sddmApplyLocalBtn")) el("sddmApplyLocalBtn").disabled = disabled;
}

async function applyPowerPreset(preset) {
  try {
    const res = await api("/api/power/preset", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ preset }),
    });
    if (state.system) state.system.settings = res.settings;
    updatePowerUI();
    toast(`Perfil '${preset}' aplicado`);
  } catch (err) { toast(err.message, true); }
}

async function loadPlaylists() {
  try {
    const { items } = await api("/api/playlists");
    state.playlists = items || [];
    const list = el("playlistsList");
    if (!list) return;
    list.innerHTML = "";
    if (!state.playlists.length) {
      list.innerHTML = '<p class="muted-small">Creá tu primera playlist para rotar fondos.</p>';
      return;
    }
    state.playlists.forEach((pl) => {
      const card = document.createElement("div");
      card.className = "playlist-card";
      card.innerHTML = `<div><strong>${escapeHtml(pl.name)}</strong><div class="muted-small">${pl.item_count} fondos · cada ${pl.interval_min} min</div></div>
        <div style="display:flex;gap:6px;">
          <button class="btn-outline" type="button" data-next="${pl.id}">Siguiente</button>
          <button class="btn-outline" type="button" data-del="${pl.id}">×</button>
        </div>`;
      card.querySelector("[data-next]").onclick = async () => {
        try {
          const { wallpaper } = await api(`/api/playlists/${pl.id}/next`, { method: "POST" });
          await quickApply(wallpaper.id);
        } catch (err) { toast(err.message, true); }
      };
      card.querySelector("[data-del]").onclick = async () => {
        try {
          await api(`/api/playlists/${pl.id}`, { method: "DELETE" });
          loadPlaylists();
        } catch (err) { toast(err.message, true); }
      };
      list.appendChild(card);
    });
  } catch (_) {}
}

async function applyToSddm(id) {
  try {
    const res = await api(`/api/sddm/apply/${id}`, { method: "POST" });
    if (state.system && res.status) state.system.sddm = res.status;
    updateSddmUI();
    toast(res.message || "Tema SDDM instalado");
  } catch (err) {
    toast(err.message, true);
  }
}

async function prepareSddm(id) {
  try {
    const res = await api(`/api/sddm/prepare/${id}`, { method: "POST" });
    if (state.system && res.status) state.system.sddm = res.status;
    updateSddmUI();
    toast(res.message || "Tema SDDM preparado");
  } catch (err) {
    toast(err.message, true);
  }
}

let storeType = "all";
let storeCache = [];

function renderStore() {
  const grid = el("storeGrid");
  if (!grid) return;
  grid.innerHTML = "";
  const items = storeCache.filter((it) => storeType === "all" || it.kind === storeType);
  if (!items.length) {
    grid.innerHTML = '<p class="muted-small">Sin elementos en esta categoría.</p>';
    return;
  }
  items.forEach((it) => {
    const card = document.createElement("article");
    card.className = "plugin-card";
    card.innerHTML = `
      <div class="plugin-meta">
        <span>${escapeHtml((it.kind || "static").toUpperCase())} · ${escapeHtml(it.resolution || "")}</span>
        ${it.duplicate ? '<span class="dup-pill">Duplicado</span>' : `<span class="score-pill">◆ ${Number(it.score_avg || 0).toFixed(1)}</span>`}
      </div>
      <h4>${escapeHtml(it.title)}</h4>
      <p>${escapeHtml(it.description || "")}</p>
      <div class="plugin-actions">
        <span class="muted-small" style="margin:0 auto 0 0;">${escapeHtml(it.author || "Comunidad")} · ${escapeHtml(it.size_human || "")}</span>
        <a class="${it.duplicate ? "btn-outline" : "btn-light"}" href="${escapeHtml(it.url || "#")}" target="_blank" rel="noopener" style="padding:5px 10px;font-size:0.74rem;text-decoration:none;">${it.duplicate ? "Ya lo tenés" : "Descargar"}</a>
      </div>`;
    grid.appendChild(card);
  });
}

async function loadStore() {
  try {
    const res = await api("/api/store/catalog");
    storeCache = res.catalog?.items || [];
    const sub = el("storeSubtitle");
    if (sub) sub.textContent = res.repo_url
      ? `Conectado a: ${res.repo_url}`
      : "Mostrando catálogo de ejemplo local (configurá tu URL JSON en Settings → Tienda Cloud).";
    renderStore();
  } catch (err) { toast(err.message, true); }
}

async function loadCreators() {
  const grid = el("creatorsGrid");
  if (!grid) return;
  try {
    const { items } = await api("/api/creators");
    grid.innerHTML = "";
    if (!items || !items.length) {
      grid.innerHTML = '<p class="muted-small">Todavía no hay creadores con fondos subidos.</p>';
      return;
    }
    items.forEach((c, idx) => {
      const card = document.createElement("article");
      card.className = "creator-card";
      const init = (c.name || "C")[0].toUpperCase();
      const tops = (c.top_wallpapers || [])
        .map((w) => `<img src="${w.thumb_url}" alt="${escapeHtml(w.title)}" title="${escapeHtml(w.title)} (◆ ${Number(w.score_avg || 0).toFixed(1)})" data-open-wp="${w.id}" loading="lazy" />`)
        .join("");
      card.innerHTML = `
        <div class="creator-head">
          <div class="creator-avatar">${escapeHtml(init)}</div>
          <div>
            <div style="font-weight:600;">#${idx + 1} ${escapeHtml(c.name)}</div>
            <div class="muted-small" style="margin:0;">${escapeHtml(c.bio || "Creador en AETHER × WallPin")}</div>
          </div>
        </div>
        <div class="creator-stats">
          <span>◆ ${Number(c.avg_score || 0).toFixed(1)} (${c.total_votes} votos)</span>
          <span>♥ ${c.total_likes}</span>
          <span>${c.uploads} fondos</span>
          <span>${c.total_downloads} aplicados</span>
        </div>
        ${tops ? `<div class="creator-tops">${tops}</div>` : ""}`;
      card.querySelectorAll("[data-open-wp]").forEach((img) => {
        img.onclick = () => openDetail(Number(img.dataset.openWp));
      });
      grid.appendChild(card);
    });
  } catch (err) { toast(err.message, true); }
}

let sddmReposCache = [];
let sddmQtFilter = "all";
let sddmRepoSearch = "";

function renderSddmRepos() {
  const grid = el("sddmReposGrid");
  if (!grid) return;
  grid.innerHTML = "";
  const items = sddmReposCache.filter((r) => {
    if (sddmQtFilter === "Qt6" && r.qt !== "Qt6") return false;
    if (sddmQtFilter === "Qt5" && r.qt !== "Qt5") return false;
    if (sddmQtFilter === "animated" && !r.animated) return false;
    if (sddmRepoSearch) {
      const hay = `${r.name} ${r.author} ${r.note} ${(r.tags || []).join(" ")}`.toLowerCase();
      if (!hay.includes(sddmRepoSearch)) return false;
    }
    return true;
  });
  if (!items.length) {
    grid.innerHTML = '<p class="muted-small">Sin temas SDDM con ese filtro.</p>';
    return;
  }
  items.forEach((r) => {
    const card = document.createElement("article");
    card.className = "plugin-card";
    card.innerHTML = `
      <div class="plugin-meta">
        <span>${escapeHtml(r.qt)}${r.animated ? " · Animado" : ""}</span>
        <span>${escapeHtml(r.author)}</span>
      </div>
      <h4>${escapeHtml(r.name)}</h4>
      <p>${escapeHtml(r.note)}</p>
      <div class="plugin-actions">
        <a class="btn-outline" href="${escapeHtml(r.repo_url)}" target="_blank" rel="noopener" style="padding:5px 9px;font-size:0.74rem;text-decoration:none;">GitHub</a>
        <button class="btn-light" type="button" data-copy-cmd="1" style="padding:5px 9px;font-size:0.74rem;">Copiar comando</button>
      </div>`;
    card.querySelector("[data-copy-cmd]").onclick = async () => {
      try {
        await navigator.clipboard.writeText(r.install_cmd);
        toast(`Comando copiado para ${r.name}`);
      } catch (_) {
        prompt("Copiá el comando:", r.install_cmd);
      }
    };
    grid.appendChild(card);
  });
}

async function loadSddmRepos() {
  try {
    const res = await api("/api/sddm/repos");
    sddmReposCache = res.items || [];
    renderSddmRepos();
  } catch (_) {}
}

async function loadSystem() {
  const sys = await api("/api/system");
  state.system = sys;
  const engineLabel = el("engineLabel");
  if (engineLabel) {
    const localBackend = ["awww", "swaybg", "swww", "mpvpaper"].find((tool) => sys.tools?.[tool]);
    engineLabel.textContent = localBackend ? `Motor local · ${localBackend}` : "Galería local · sin Wallpaper Engine";
  }
  el("sessionLabel").textContent = `${sys.session?.desktop || "linux"} · ${sys.session?.session_type || ""}`;
  populateMonitors(sys.monitors || []);
  updatePowerUI();
  updateSddmUI();
  el("stopAllBtn").hidden = Object.keys(sys.running || {}).length === 0;
  const notice = el("engineNotice");
  if (!sys.tools?.["linux-wallpaperengine"]) {
    const hasFallback = sys.tools?.mpvpaper || sys.tools?.awww || sys.tools?.swaybg;
    notice.hidden = hasFallback;
    if (!hasFallback) {
      notice.hidden = false;
      notice.textContent = "Agregá imágenes o videos desde tu galería para comenzar.";
    }
  } else {
    notice.hidden = true;
  }
  const settings = sys.settings || {};
  if (settings.language && settings.language !== getCurrentLang()) applyLanguage(settings.language);
  if (typeof settings.ui_theme_plugin === "string") {
    if (settings.ui_theme_plugin) localStorage.setItem("wallpin_ui_theme_plugin", settings.ui_theme_plugin);
    else localStorage.removeItem("wallpin_ui_theme_plugin");
  }
  if (settings.ui_accent && !settings.ui_theme_plugin) {
    document.documentElement.style.setProperty("--accent", settings.ui_accent);
    localStorage.setItem("wallpin_ui_accent", settings.ui_accent);
  }
}

async function loadTags() {
  const { items } = await api("/api/tags");
  const c = el("dynamicTagChips");
  c.innerHTML = "";
  const technicalTags = new Set(["local", "static", "video", "animated", "demo", "example", "plugin"]);
  const visibleTags = items.filter((tag) => !technicalTags.has(tag.name)).slice(0, 8);
  if (state.tag) {
    const activeTag = items.find((t) => t.name === state.tag);
    if (activeTag && !visibleTags.some((t) => t.name === activeTag.name)) visibleTags.push(activeTag);
  }
  visibleTags.forEach((t) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = `chip${state.tag === t.name ? " active" : ""}`;
    b.textContent = `#${t.name} (${t.count})`;
    b.onclick = () => { state.tag = state.tag === t.name ? "" : t.name; loadTags(); loadWallpapers(); };
    c.appendChild(b);
  });
}

async function loadBoards() {
  const { items } = await api("/api/boards");
  state.boards = items;
  const list = el("boardsList");
  list.innerHTML = "";
  items.forEach((b) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `board-pill${state.boardId === b.id ? " active" : ""}`;
    btn.textContent = `${b.name} (${b.item_count})`;
    btn.onclick = () => { state.boardId = b.id; loadBoards(); loadWallpapers(); };
    list.appendChild(btn);
  });
}

let pluginFilterType = "all";
let pluginSearch = "";
let allPluginsCache = [];

async function applyCustomThemePlugin(pluginId, options = {}) {
  const persist = options.persist !== false;
  const silent = options.silent === true;
  let link = document.getElementById("wallpinCustomThemeLink");
  if (!pluginId) {
    if (link) link.remove();
    localStorage.removeItem("wallpin_ui_theme_plugin");
    if (persist) {
      await api("/api/settings", {
        method: "PUT", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ui_theme_plugin: "" }),
      }).catch(() => {});
    }
    return true;
  }

  const plugin = allPluginsCache.find((p) => p.id === pluginId);
  if (!plugin || !plugin.enabled) {
    if (!silent) toast(tr("theme_error", "No se pudo cargar el tema"), true);
    return false;
  }
  const entry = plugin.manifest_json?.entry || plugin.entry || "theme.css";
  if (!link) {
    link = document.createElement("link");
    link.id = "wallpinCustomThemeLink";
    link.rel = "stylesheet";
    document.head.appendChild(link);
  }
  document.documentElement.style.removeProperty("--accent");
  localStorage.removeItem("wallpin_ui_accent");
  localStorage.setItem("wallpin_ui_theme_plugin", pluginId);

  return new Promise((resolve) => {
    link.onload = async () => {
      if (persist) {
        await api("/api/settings", {
          method: "PUT", headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ ui_theme_plugin: pluginId }),
        }).catch(() => {});
      }
      if (!silent) toast(tr("theme_applied", "Tema aplicado"));
      resolve(true);
    };
    link.onerror = () => {
      link.remove();
      localStorage.removeItem("wallpin_ui_theme_plugin");
      if (!silent) toast(tr("theme_error", "No se pudo cargar el tema"), true);
      resolve(false);
    };
    link.href = `/api/plugins/${encodeURIComponent(pluginId)}/asset/${encodeURIComponent(entry)}?t=${Date.now()}`;
  });
}

function applyAccentColor(hex) {
  if (!hex) return;
  document.documentElement.style.setProperty("--accent", hex);
  localStorage.setItem("wallpin_ui_accent", hex);
  api("/api/settings", {
    method: "PUT", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ ui_accent: hex }),
  }).catch(() => {});
}

function renderPlugins() {
  const grid = el("pluginsGrid");
  if (!grid) return;
  grid.innerHTML = "";
  const items = allPluginsCache.filter((p) => {
    const kind = (p.manifest_json?.kind || "plugin").toLowerCase();
    const tags = (p.manifest_json?.tags || []).map((t) => String(t).toLowerCase());
    if (pluginFilterType === "web" && !tags.includes("web")) return false;
    if (pluginFilterType === "theme" && kind !== "theme" && !tags.includes("theme")) return false;
    if (pluginFilterType === "source" && kind !== "source" && !tags.includes("source")) return false;
    if (pluginFilterType === "motor" && (kind === "theme" || kind === "source" || tags.includes("web") || tags.includes("source"))) return false;
    if (pluginSearch) {
      const hay = `${p.name} ${p.author} ${p.description} ${p.id}`.toLowerCase();
      if (!hay.includes(pluginSearch)) return false;
    }
    return true;
  });
  if (!items.length) {
    grid.innerHTML = `<p class="muted-small">No hay plugins que coincidan con este filtro.</p>`;
    return;
  }
  items.forEach((p) => {
    const kind = (p.manifest_json?.kind || "plugin").toLowerCase();
    const tags = (p.manifest_json?.tags || []).map((tag) => String(tag).toLowerCase());
    const isTheme = kind === "theme";
    const isSource = kind === "source" || tags.includes("source");
    const card = document.createElement("article");
    card.className = `plugin-card${p.enabled ? "" : " disabled"}`;
    card.innerHTML = `
      <div class="plugin-meta">
        <span>v${escapeHtml(p.version)} · ${isTheme ? "Tema UI" : isSource ? "Fuente" : "Extensión"}</span>
        <span class="plugin-status-pill ${p.enabled ? "on" : "off"}">${p.enabled ? "Activo" : "Off"}</span>
      </div>
      <h4>${escapeHtml(p.name)}</h4>
      <p>${escapeHtml(p.description || "Sin descripción.")}</p>
      <div class="plugin-actions">
        <span class="muted-small" style="margin:0 auto 0 0;">por ${escapeHtml(p.author)}</span>
        ${isTheme ? `<button class="btn-light" data-apply-theme="${escapeHtml(p.id)}" type="button" style="padding:5px 10px;font-size:0.74rem;">Aplicar tema</button>` : ""}
        <button class="btn-outline" data-toggle-plugin="${escapeHtml(p.id)}" type="button" style="padding:5px 9px;font-size:0.74rem;">${p.enabled ? "Desactivar" : "Activar"}</button>
        <button class="btn-outline" data-del-plugin="${escapeHtml(p.id)}" type="button" style="padding:5px 9px;font-size:0.74rem;">Quitar</button>
      </div>`;
    const tbtn = card.querySelector("[data-apply-theme]");
    if (tbtn) tbtn.onclick = async () => { await applyCustomThemePlugin(p.id); };
    card.querySelector("[data-toggle-plugin]").onclick = async () => {
      try {
        const res = await api(`/api/plugins/${encodeURIComponent(p.id)}/toggle`, { method: "POST" });
        if (!res.enabled && localStorage.getItem("wallpin_ui_theme_plugin") === p.id) {
          await applyCustomThemePlugin("", { silent: true });
        }
        toast(res.enabled ? `Plugin "${p.name}" activado` : `Plugin "${p.name}" desactivado`);
        loadPlugins();
      } catch (err) { toast(err.message, true); }
    };
    card.querySelector("[data-del-plugin]").onclick = async () => {
      if (!confirm(`¿Quitar plugin "${p.name}"?`)) return;
      await api(`/api/plugins/${encodeURIComponent(p.id)}`, { method: "DELETE" });
      if (localStorage.getItem("wallpin_ui_theme_plugin") === p.id) {
        await applyCustomThemePlugin("", { silent: true });
      }
      toast("Plugin eliminado.");
      loadPlugins();
      loadWallpapers();
    };
    grid.appendChild(card);
  });
}

async function loadPlugins() {
  const { items } = await api("/api/plugins");
  allPluginsCache = items || [];
  renderPlugins();
  const savedTheme = localStorage.getItem("wallpin_ui_theme_plugin");
  if (savedTheme) {
    const plugin = allPluginsCache.find((p) => p.id === savedTheme);
    if (plugin?.enabled) await applyCustomThemePlugin(savedTheme, { persist: false, silent: true });
    else await applyCustomThemePlugin("", { persist: false });
  }
}

async function loadWallpapers() {
  const params = new URLSearchParams();
  if (state.q) params.set("q", state.q);
  if (state.kind !== "all") params.set("kind", state.kind);
  if (state.tag) params.set("tag", state.tag);
  if (state.sort) params.set("sort", state.sort);
  if (state.orientation !== "all") params.set("orientation", state.orientation);
  if (state.rating !== "all") params.set("rating", state.rating);
  if (state.resolution !== "all") params.set("resolution", state.resolution);
  if (state.excludeTags.trim()) params.set("exclude_tags", state.excludeTags.trim());
  if (state.minScore > 0) params.set("min_score", String(state.minScore));
  if (state.view === "workshop") params.set("source", "workshop");
  if (state.view === "boards" && state.boardId) params.set("board_id", String(state.boardId));

  const { items } = await api(`/api/wallpapers?${params.toString()}`);
  state.allItems = items;
  const isHome = state.view === "explore";
  const visibleItems = isHome && !state.showLocal
    ? items.filter((wp) => wp.source !== "local" && wp.source !== "demo")
    : items;
  state.items = visibleItems;
  updateLibraryToggle();
  renderGrid(visibleItems);
  if (state.selected && !visibleItems.some((wp) => wp.id === state.selected.id)) {
    setSelected(null);
  } else if (!state.selected && visibleItems.length) {
    setSelected(visibleItems[0]);
  }
}

function updateLibraryToggle() {
  const button = el("libraryToggleBtn");
  if (!button) return;
  button.classList.toggle("active", state.showLocal);
  button.setAttribute("aria-pressed", String(state.showLocal));
  button.textContent = state.showLocal ? "Ver novedades" : "Mi biblioteca";
}

function renderGrid(items) {
  const grid = el("masonryGrid");
  const showGrid = ["explore", "boards", "workshop"].includes(state.view);
  grid.hidden = !showGrid;
  grid.innerHTML = "";
  el("emptyState").hidden = !showGrid || items.length > 0;
  items.forEach((wp) => {
    const card = document.createElement("article");
    card.className = `pin-card${state.selected?.id === wp.id ? " selected" : ""}`;
    card.dataset.id = wp.id;
    const km = kindMeta(wp.kind);
    const isVideo = wp.kind === "video" && !wp.file_url.endsWith(".gif");
    const fpsChip = wp.kind !== "static" && wp.fps > 0 ? `${Math.round(wp.fps)} FPS` : (wp.kind !== "static" && wp.duration_sec > 0 ? `${wp.duration_sec}s` : "");
    const resMatch = computeResMatch(wp.resolution);
    const isDuplicate = (wp.tags || []).includes("duplicado");

    const pills = [
      wp.format,
      wp.resolution,
      wp.file_size_human !== "0 B" ? wp.file_size_human : "",
    ].filter(Boolean);

    card.innerHTML = `
      <div class="pin-media">
        <img src="${escapeHtml(wp.thumb_url)}" alt="${escapeHtml(wp.title)}" loading="lazy" decoding="async" />
        ${isVideo ? `<video data-src="${escapeHtml(wp.file_url)}" muted loop playsinline preload="none"></video>` : ""}
        <span class="pin-badge ${km.cls}">${escapeHtml(km.label)}</span>
        ${fpsChip ? `<span class="pin-fps">${escapeHtml(fpsChip)}</span>` : ""}
        ${resMatch ? `<span class="res-badge ${resMatch.cls}">${escapeHtml(resMatch.label)}</span>` : ""}
        <div class="pin-overlay">
          <div class="overlay-row">
            <button class="overlay-like" data-like="${wp.id}" type="button">${wp.is_liked ? "♥" : "♡"} ${wp.likes}</button>
            <button class="overlay-apply" data-apply="${wp.id}" type="button">${tr("apply", "Aplicar")}</button>
          </div>
        </div>
      </div>
      <div class="pin-meta">
        <h3 class="pin-title">${escapeHtml(displayTitle(wp))}</h3>
        <div class="pin-sub"><span>${escapeHtml(wp.author || "Comunidad")}</span><span>${escapeHtml(wp.rating || "everyone")}</span></div>
        ${isDuplicate ? '<span class="duplicate-pill">Duplicado</span>' : ""}
        ${pills.length ? `<div class="pin-tech">${pills.map((p) => `<span class="tech-pill">${escapeHtml(p)}</span>`).join("")}</div>` : ""}
      </div>`;

    const image = card.querySelector(".pin-media img");
    if (image) {
      const markLoaded = () => image.classList.add("loaded");
      if (image.complete && image.naturalWidth > 0) markLoaded();
      else image.addEventListener("load", markLoaded, { once: true });
      image.addEventListener("error", () => image.classList.add("error"), { once: true });
    }

    if (isVideo) {
      const vid = card.querySelector("video");
      let previewActive = false;
      const stopPreview = () => {
        previewActive = false;
        vid.pause();
        try { vid.currentTime = 0; } catch (_) {}
        vid.classList.remove("ready");
      };
      card.addEventListener("mouseenter", () => {
        previewActive = true;
        if (!vid.src) vid.src = vid.dataset.src;
        vid.play().then(() => {
          if (previewActive) vid.classList.add("ready");
        }).catch(() => {});
      });
      card.addEventListener("mouseleave", stopPreview);
      card.addEventListener("click", stopPreview);
    }

    card.addEventListener("click", (ev) => {
      setSelected(wp);
      if (ev.target.closest("[data-apply]")) { ev.stopPropagation(); quickApply(wp.id); return; }
      if (ev.target.closest("[data-like]")) { ev.stopPropagation(); toggleLike(wp.id); return; }
      openDetail(wp.id);
    });
    grid.appendChild(card);
  });
}

async function quickApply(id) {
  const monitor = el("monitorSelect").value || "default";
  try {
    const res = await api(`/api/wallpapers/${id}/apply`, {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ monitor }),
    });
    toast(`Aplicado en ${monitor} (${res.backend})`);
    loadSystem();
  } catch (err) { toast(err.message, true); }
}

async function toggleLike(id) {
  const updated = await api(`/api/wallpapers/${id}/like`, { method: "POST" });
  if (state.activeWallpaper?.id === id) el("likeCount").textContent = updated.likes;
  loadWallpapers();
}

function specBox(label, val) {
  return `<div class="spec-box"><div class="spec-label">${escapeHtml(label)}</div><div class="spec-value">${escapeHtml(val || "—")}</div></div>`;
}

const RESONANCE_LABELS = ["", "Bruma", "Chispa", "Órbita", "Pulso", "Eclipse"];

function renderResonance(wp) {
  const avg = Number(wp?.score_avg || 0);
  const votes = Number(wp?.score_votes || 0);
  const lit = Math.round(avg);
  document.querySelectorAll("#diamondRateRow button").forEach((b) => {
    b.classList.toggle("lit", Number(b.dataset.score) <= lit);
  });
  const meta = el("diamondRateMeta");
  if (meta) {
    meta.textContent = votes > 0
      ? `${avg.toFixed(1)}◆ ${RESONANCE_LABELS[lit] || ""} · ${votes} voto${votes === 1 ? "" : "s"}`
      : "Sin votos todavía";
  }
}

async function loadRelated(id) {
  const wrap = el("relatedWrap");
  const strip = el("relatedStrip");
  if (!wrap || !strip) return;
  try {
    const { items } = await api(`/api/wallpapers/${id}/related`);
    strip.innerHTML = "";
    if (!items || !items.length) { wrap.hidden = true; return; }
    wrap.hidden = false;
    items.slice(0, 6).forEach((rw) => {
      const div = document.createElement("div");
      div.className = "related-item";
      div.title = rw.title;
      div.innerHTML = `<img src="${rw.thumb_url}" alt="${escapeHtml(rw.title)}" loading="lazy" />`;
      div.onclick = () => openDetail(rw.id);
      strip.appendChild(div);
    });
  } catch (_) { wrap.hidden = true; }
}

function renderQualityHTML(q) {
  if (!q) return "";
  const mons = (q.monitor_compat || [])
    .map((m) => `<span class="res-badge ${m.status}" style="position:static;">${escapeHtml(m.name)}: ${escapeHtml(m.label)}</span>`)
    .join("");
  const sddmTag = q.sddm_compat
    ? `<span class="q-pill ${q.sddm_compat.compatible ? "buena" : "baja"}">SDDM: ${q.sddm_compat.compatible ? "OK" : "No"}</span>`
    : "";
  const warns = (q.warnings || [])
    .map((w) => `<div class="q-warn">⚠ ${escapeHtml(w)}</div>`)
    .join("");
  return `<div class="q-tier-row"><span class="q-pill ${q.tier}">${escapeHtml(q.tier)} (${q.score}/100)</span>${sddmTag}</div>
    ${mons ? `<div class="q-compat-list">${mons}</div>` : ""}${warns}`;
}

function renderDetailPlaylists(wp) {
  const c = el("detailPlaylistChips");
  if (!c) return;
  c.innerHTML = "";
  const list = state.playlists || [];
  if (!list.length) { c.innerHTML = '<span class="muted-small">Sin playlists creadas.</span>'; return; }
  list.forEach((pl) => {
    const active = (pl.item_ids || []).includes(wp.id);
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `chip${active ? " active" : ""}`;
    btn.textContent = `${active ? "✓ " : "+ "}${pl.name}`;
    btn.onclick = async () => {
      try {
        const res = await api(`/api/playlists/${pl.id}/toggle`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ wallpaper_id: wp.id }),
        });
        toast(res.added ? `Agregado a "${pl.name}"` : `Quitado de "${pl.name}"`);
        await loadPlaylists();
        renderDetailPlaylists(wp);
      } catch (err) { toast(err.message, true); }
    };
    c.appendChild(btn);
  });
}

async function inspectUploadFile(file) {
  const box = el("uploadQualityBox");
  const prev = el("uploadPreviewWrap");
  const info = el("uploadQualityInfo");
  if (!box || !file) return;
  box.hidden = false;
  prev.innerHTML = "";
  info.innerHTML = '<span class="muted-small">Analizando calidad y compatibilidad...</span>';
  const ext = (file.name.split(".").pop() || "").toLowerCase();
  const isVid = ["mp4", "webm", "mov", "mkv"].includes(ext);
  const isImg = ["png", "jpg", "jpeg", "webp", "bmp", "gif"].includes(ext);
  const kind = isVid ? "video" : isImg ? "static" : "scene";
  const url = URL.createObjectURL(file);

  const runCheck = async (resStr) => {
    try {
      const report = await api("/api/quality/check", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          resolution: resStr,
          kind,
          file_size: file.size,
          format: ext.toUpperCase(),
        }),
      });
      info.innerHTML = `<div class="muted-small" style="margin:0;">${escapeHtml(resStr || "Resolución pendiente")} · ${(file.size / 1048576).toFixed(2)} MB · ${ext.toUpperCase()}</div>` + renderQualityHTML(report);
    } catch (err) { info.innerHTML = `<span class="q-warn">${escapeHtml(err.message)}</span>`; }
  };

  if (isImg) {
    const img = document.createElement("img");
    img.src = url;
    img.onload = () => runCheck(`${img.naturalWidth}x${img.naturalHeight}`);
    img.onerror = () => runCheck("");
    prev.appendChild(img);
  } else if (isVid) {
    const vid = document.createElement("video");
    vid.src = url; vid.muted = true; vid.playsInline = true; vid.loop = true;
    vid.onloadedmetadata = () => {
      runCheck(`${vid.videoWidth}x${vid.videoHeight}`);
      vid.play().catch(() => {});
    };
    vid.onerror = () => runCheck("");
    prev.appendChild(vid);
  } else {
    prev.innerHTML = '<div style="display:grid;place-items:center;height:100%;font-size:0.75rem;color:#83aaff;">WE / ZIP</div>';
    runCheck("");
  }
}

async function openDetail(id) {
  const wp = await api(`/api/wallpapers/${id}`);
  state.activeWallpaper = wp;
  setSelected(wp);
  const media = el("detailMedia");
  media.innerHTML = wp.kind === "video" && !wp.file_url.endsWith(".gif")
    ? `<video src="${escapeHtml(wp.file_url)}" poster="${escapeHtml(wp.thumb_url)}" autoplay loop muted controls></video>`
    : `<img src="${escapeHtml(wp.thumb_url)}" alt="${escapeHtml(wp.title)}" />`;
  el("detailTitle").textContent = displayTitle(wp);
  el("detailAuthor").textContent = `Por ${wp.author || "Comunidad"} · ${kindMeta(wp.kind).label} · ${wp.rating || "everyone"}`;
  el("detailDesc").textContent = wp.description || "Sin descripción.";
  el("likeCount").textContent = wp.likes;
  const attrBadges = [];
  if (wp.is_original) attrBadges.push(`<span class="tag-badge" style="border-color:rgba(82,210,130,.5);color:#7cf0a7;">Obra original</span>`);
  if (wp.license) attrBadges.push(`<span class="tag-badge">${escapeHtml(wp.license)}</span>`);
  if (wp.quality_tier && wp.quality_tier !== "auto") attrBadges.push(`<span class="tag-badge">${escapeHtml(wp.quality_tier)}</span>`);
  if (wp.author_url) attrBadges.push(`<a class="tag-badge" href="${escapeHtml(wp.author_url)}" target="_blank" rel="noopener noreferrer">Redes del autor ↗</a>`);
  if (wp.source_url) attrBadges.push(`<a class="tag-badge" href="${escapeHtml(wp.source_url)}" target="_blank" rel="noopener noreferrer">Fuente ↗</a>`);
  el("detailBadges").innerHTML = [...attrBadges, ...(wp.tags || []).map((t) => `<span class="tag-badge">#${escapeHtml(t)}</span>`)].join("");

  el("detailSpecs").innerHTML = [
    specBox("Resolución", wp.resolution || wp.aspect_ratio),
    specBox("Formato", wp.format || wp.kind.toUpperCase()),
    specBox("Peso", wp.file_size_human),
    specBox("FPS", wp.fps > 0 ? `${wp.fps} FPS` : "Estático / N/A"),
    specBox("Duración", wp.duration_sec > 0 ? `${wp.duration_sec} s` : "—"),
    specBox("Códec", wp.codec || "—"),
  ].join("");

  const s = state.system?.settings || {};
  el("overrideFps").value = s.fps ?? 30;
  el("overrideScaling").value = s.scaling ?? "fill";
  el("overrideVolume").value = s.volume ?? 50;
  el("overrideSilent").checked = Boolean(s.silent);
  el("detailMonitor").value = el("monitorSelect").value || "default";
  el("animatedControls").hidden = wp.kind === "static";
  if (el("quickEffectsBar")) {
    el("quickEffectsBar").hidden = wp.kind !== "static";
    window._selectedQuickFx = "none";
    const imgEl = el("detailMedia")?.querySelector("img");
    if (imgEl) imgEl.style.filter = "";
    el("quickEffectChips")?.querySelectorAll(".chip").forEach((c) => c.classList.toggle("active", c.dataset.fx === "none"));
  }
  renderDetailBoards(wp);
  renderComments(wp.comments || []);
  renderResonance(wp);
  const dqb = el("detailQualityBox");
  if (dqb) { if (wp.quality) { dqb.hidden = false; dqb.innerHTML = renderQualityHTML(wp.quality); } else { dqb.hidden = true; } }
  loadPlaylists().then(() => renderDetailPlaylists(wp));
  loadRelated(wp.id);
  const prev = el("sddmPreviewCard");
  if (prev && wp.thumb_url) prev.style.backgroundImage = `linear-gradient(180deg, rgba(12,16,24,0.35), rgba(12,16,24,0.65)), url('${wp.thumb_url}')`;
  if (el("propsOutput")) el("propsOutput").textContent = "";
  el("detailModal").hidden = false;
}

function renderDetailBoards(wp) {
  const wrap = el("detailBoardChips");
  wrap.innerHTML = "";
  const set = new Set(wp.board_ids || []);
  state.boards.forEach((b) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `chip${set.has(b.id) ? " active" : ""}`;
    btn.textContent = b.name;
    btn.onclick = async () => {
      const r = await api(`/api/boards/${b.id}/toggle`, {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ wallpaper_id: wp.id }),
      });
      btn.classList.toggle("active", r.added);
      loadBoards();
    };
    wrap.appendChild(btn);
  });
}

function renderComments(comments) {
  el("commentsList").innerHTML = comments.length
    ? comments.map((c) => `<div class="comment-item"><strong>${escapeHtml(c.author)}</strong><span>${escapeHtml(c.body)}</span></div>`).join("")
    : `<span class="muted-small">Sin comentarios todavía.</span>`;
}

function renderStats() {
  const grid = el("statsCardsGrid");
  const box = el("statsBreakdownBox");
  if (!grid || !box) return;
  const items = state.items || [];
  const total = items.length;
  const statics = items.filter((w) => w.kind === "static").length;
  const animated = items.filter((w) => w.kind === "video").length;
  const scenes = items.filter((w) => w.kind === "scene" || w.kind === "plugin").length;
  const bytes = items.reduce((acc, w) => acc + (Number(w.file_size) || 0), 0);
  const mb = bytes / (1024 * 1024);
  const sizeLabel = mb >= 1024 ? `${(mb / 1024).toFixed(2)} GB` : `${mb.toFixed(1)} MB`;
  const rated = items.filter((w) => (Number(w.score_votes) || 0) > 0);
  const avgRes = rated.length
    ? (rated.reduce((a, w) => a + (Number(w.score_avg) || 0), 0) / rated.length).toFixed(1)
    : "—";
  const resCount = {};
  items.forEach((w) => {
    const r = (w.resolution || "").trim();
    if (r) resCount[r] = (resCount[r] || 0) + 1;
  });
  const topRes = Object.entries(resCount).sort((a, b) => b[1] - a[1])[0]?.[0] || "—";
  const pauseMode = (state.system?.settings?.smart_pause_mode || "pause").toUpperCase();

  const cards = [
    [window.t ? t("stats_total") : "Total", String(total)],
    [window.t ? t("stats_static") : "Estáticos", String(statics)],
    [window.t ? t("stats_animated") : "Animados", String(animated)],
    [window.t ? t("stats_scene") : "Escenas / Plugins", String(scenes)],
    [window.t ? t("stats_storage") : "Espacio", sizeLabel],
    [window.t ? t("stats_resonance") : "Resonancia", avgRes === "—" ? "—" : `${avgRes} ◆`],
    [window.t ? t("stats_top_res") : "Resolución", topRes],
    [window.t ? t("stats_pause") : "Pausa", pauseMode],
  ];
  grid.innerHTML = cards.map(([lbl, val]) => `
    <div style="background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.09);border-radius:14px;padding:14px;">
      <div style="font-size:12px;opacity:.72;margin-bottom:6px;">${escapeHtml(lbl)}</div>
      <div style="font-size:22px;font-weight:750;letter-spacing:-.02em;">${escapeHtml(val)}</div>
    </div>
  `).join("");

  const maxRes = Math.max(1, ...Object.values(resCount));
  const resBars = Object.entries(resCount)
    .sort((a, b) => b[1] - a[1])
    .slice(0, 6)
    .map(([res, cnt]) => `
      <div style="display:grid;grid-template-columns:105px 1fr 40px;align-items:center;gap:10px;margin:6px 0;font-size:12px;">
        <span style="opacity:.85;">${escapeHtml(res)}</span>
        <div style="height:8px;border-radius:99px;background:rgba(255,255,255,.08);overflow:hidden;">
          <div style="height:100%;width:${Math.round((cnt / maxRes) * 100)}%;border-radius:99px;background:linear-gradient(90deg,#83aaff,#7ef0c2);"></div>
        </div>
        <span style="text-align:right;opacity:.75;">${cnt}</span>
      </div>`).join("");

  const topItems = [...items].sort((a, b) => (b.score_avg || 0) - (a.score_avg || 0) || (b.likes || 0) - (a.likes || 0)).slice(0, 5);
  box.innerHTML = (resBars ? `<div style="font-size:13px;font-weight:650;margin-bottom:8px;">Distribución por resolución</div><div style="margin-bottom:16px;">${resBars}</div>` : "") +
    (topItems.length
      ? `<div style="font-size:13px;font-weight:650;margin-bottom:8px;">Top 5 por Resonancia ◆</div>` +
        topItems.map((w) => `<div style="display:flex;justify-content:space-between;padding:8px 10px;border-bottom:1px solid rgba(255,255,255,.06);font-size:13px;"><span>${escapeHtml(w.title)} <span style="opacity:.6;">· ${escapeHtml(w.resolution || w.kind)}</span></span><span style="color:#9ec0ff;">${(w.score_avg || 0).toFixed(1)} ◆</span></div>`).join("")
      : `<p class="muted-small">Todavía no hay fondos indexados para calcular estadísticas.</p>`);
}

function switchView(view) {
  const isSearch = view === "search";
  const actualView = isSearch ? "explore" : view;
  state.view = actualView;
  document.body.dataset.view = actualView;
  const showExplore = actualView === "explore";
  el("heroBanner").hidden = !showExplore;
  el("filterRow").hidden = !showExplore;
  document.querySelectorAll(".nav-btn[data-view]").forEach((b) => {
    b.classList.toggle("active", b.dataset.view === (isSearch ? "explore" : actualView));
  });

  el("boardsStrip").hidden = actualView !== "boards";
  el("playlistsPanel").hidden = !["boards", "playlists"].includes(actualView);
  el("workshopBanner").hidden = !["boards", "workshop"].includes(actualView);
  el("pluginsPanel").hidden = actualView !== "plugins";
  el("sddmPanel").hidden = actualView !== "sddm";
  el("storePanel").hidden = actualView !== "store";
  el("creatorsPanel").hidden = actualView !== "creators";
  el("statsPanel").hidden = actualView !== "stats";
  const showGrid = ["explore", "boards", "workshop"].includes(actualView);
  el("masonryGrid").hidden = !showGrid;
  el("emptyState").hidden = !showGrid || state.items.length > 0;

  if (isSearch) {
    const si = el("searchInput");
    if (si) { si.focus(); si.select(); }
  }
  if (actualView === "boards" || actualView === "playlists") loadPlaylists().then(syncDayNightUI);
  if (actualView === "sddm") {
    const activeTab = document.querySelector("[data-sddm-tab].active")?.dataset.sddmTab || "local";
    switchSddmTab(activeTab);
  }
  if (actualView === "store") loadStore();
  if (actualView === "creators") loadCreators();
  if (actualView === "plugins") loadPlugins();
  if (actualView === "stats") renderStats();
  if (actualView === "boards" && !state.boardId && state.boards.length) state.boardId = state.boards[0].id;
  loadBoards();
  loadWallpapers().then(() => { if (state.view === "stats") renderStats(); });
}

function openUpload(mode = "wallpaper") {
  const isP = mode === "plugin";
  el("modeWallpaperTab").classList.toggle("active", !isP);
  el("modePluginTab").classList.toggle("active", isP);
  el("uploadForm").hidden = isP;
  el("pluginForm").hidden = !isP;
  el("uploadModal").hidden = false;
}

function openCommandPalette() {
  el("cmdModal").hidden = false;
  el("cmdInput").value = "";
  renderCmdResults("");
  setTimeout(() => el("cmdInput").focus(), 20);
}

function renderCmdResults(q) {
  const lower = q.toLowerCase();
  const actions = [
    { label: "Subir nuevo fondo", meta: "Acción", run: () => openUpload("wallpaper") },
    { label: "Instalar plugin (.zip)", meta: "Plugin", run: () => openUpload("plugin") },
    { label: "Abrir cuenta / perfil", meta: "Cuenta", run: () => { el("authModal").hidden = false; } },
    { label: "Escanear Steam Workshop", meta: "Workshop", run: () => scanWorkshop() },
    ...state.items.map((wp) => ({ label: wp.title, meta: `${kindMeta(wp.kind).label} · ${wp.resolution || ""}`, run: () => openDetail(wp.id) })),
  ].filter((a) => !lower || a.label.toLowerCase().includes(lower) || a.meta.toLowerCase().includes(lower));

  const box = el("cmdResults");
  box.innerHTML = "";
  actions.slice(0, 10).forEach((a) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "cmd-item";
    b.innerHTML = `${escapeHtml(a.label)}<span>${escapeHtml(a.meta)}</span>`;
    b.onclick = () => { el("cmdModal").hidden = true; a.run(); };
    box.appendChild(b);
  });
}

async function scanWorkshop() {
  const res = await api("/api/workshop/scan", { method: "POST" });
  toast(`Workshop: ${res.found} encontrados, ${res.imported} nuevos.`);
  loadTags();
  loadWallpapers();
}

const DEMO_WALLPAPERS = [
  { file: "aurora.png", title: "Aurora Aether", description: "Gradiente ártico original para probar fondos estáticos.", tags: "demo, aurora, minimal" },
  { file: "dunes.png", title: "Dunas Nord", description: "Ondas cálidas originales inspiradas en paisajes minimalistas.", tags: "demo, dunes, warm" },
  { file: "mono.png", title: "Mono Orbital", description: "Composición monocromática original con un orbit gradual.", tags: "demo, mono, geometric" },
];

async function importDemoWallpapers() {
  const button = el("emptyDemoBtn");
  if (button) { button.disabled = true; button.textContent = tr("demo_loading", "Agregando ejemplos..."); }
  let added = 0;
  try {
    for (const demo of DEMO_WALLPAPERS) {
      try {
        const response = await fetch(`/static/demo/${demo.file}`);
        if (!response.ok) continue;
        const blob = await response.blob();
        const fd = new FormData();
        fd.append("file", blob, demo.file);
        fd.append("title", demo.title);
        fd.append("description", demo.description);
        fd.append("author", "Aether Demo");
        fd.append("tags", demo.tags);
        fd.append("rating", "everyone");
        fd.append("license", "CC0 (Dominio público)");
        fd.append("is_original", "true");
        await api("/api/wallpapers", { method: "POST", body: fd });
        added += 1;
      } catch (_) {
        // Los duplicados se ignoran; el resto de los ejemplos continúa.
      }
    }
    toast(added ? tr("demo_done", "Ejemplos agregados a tu galería.") : "Los ejemplos ya están en tu galería.");
    await loadTags();
    await loadWallpapers();
  } finally {
    if (button) { button.disabled = false; button.textContent = tr("empty_demo", "Agregar ejemplos"); }
  }
}

function refreshLocalizedViews() {
  updateAccountUI();
  setSelected(state.selected || null);
  renderGrid(state.items);
  if (el("pluginsPanel") && !el("pluginsPanel").hidden) renderPlugins();
  if (el("sddmReposGrid") && !el("sddmPanel")?.hidden) renderSddmRepos();
  if (el("statsPanel") && !el("statsPanel").hidden) renderStats();
  updatePowerUI();
  updateSddmUI();
  renderCmdResults(el("cmdInput")?.value || "");
}

function bindEvents() {
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); openCommandPalette(); }
    else if (e.key === "Escape") document.querySelectorAll(".modal-backdrop").forEach((m) => { m.hidden = true; });
  });
  el("cmdInput").addEventListener("input", (e) => renderCmdResults(e.target.value));
  window.addEventListener("aether:languagechange", refreshLocalizedViews);
  if (el("advancedFiltersBtn")) {
    el("advancedFiltersBtn").onclick = () => document.body.classList.toggle("show-advanced");
  }
  if (el("libraryToggleBtn")) {
    el("libraryToggleBtn").onclick = () => {
      state.showLocal = !state.showLocal;
      localStorage.setItem("aether_show_local", state.showLocal ? "1" : "0");
      loadWallpapers();
    };
  }

  el("accountBtn").onclick = () => { el("authModal").hidden = false; };
  el("authLoginTab").onclick = () => {
    el("authLoginTab").classList.add("active"); el("authRegTab").classList.remove("active");
    el("loginForm").hidden = false; el("registerForm").hidden = true;
  };
  el("authRegTab").onclick = () => {
    el("authRegTab").classList.add("active"); el("authLoginTab").classList.remove("active");
    el("loginForm").hidden = true; el("registerForm").hidden = false;
  };
  el("loginForm").onsubmit = async (e) => {
    e.preventDefault();
    try {
      const res = await api("/api/auth/login", {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ username: el("loginUser").value, password: el("loginPass").value }),
      });
      state.user = res.user; state.token = res.token; localStorage.setItem("wallpin_token", res.token);
      updateAccountUI(); el("authModal").hidden = true; toast(`Bienvenido, ${res.user.display_name}`);
    } catch (err) { toast(err.message, true); }
  };
  el("registerForm").onsubmit = async (e) => {
    e.preventDefault();
    try {
      const res = await api("/api/auth/register", {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          username: el("regUser").value, display_name: el("regDisplay").value,
          password: el("regPass").value, bio: el("regBio").value,
        }),
      });
      state.user = res.user; state.token = res.token; localStorage.setItem("wallpin_token", res.token);
      updateAccountUI(); el("authModal").hidden = true; toast(`Cuenta creada: @${res.user.username}`);
    } catch (err) { toast(err.message, true); }
  };
  el("logoutBtn").onclick = async () => {
    await api("/api/auth/logout", { method: "POST" }).catch(() => {});
    state.user = null; state.token = ""; localStorage.removeItem("wallpin_token");
    updateAccountUI(); el("authModal").hidden = true; toast("Sesión cerrada.");
  };

  document.querySelectorAll(".nav-btn[data-view]").forEach((b) => b.onclick = () => switchView(b.dataset.view));
  document.querySelectorAll(".chip[data-kind]").forEach((btn) => {
    btn.onclick = () => {
      document.querySelectorAll(".chip[data-kind]").forEach((c) => c.classList.remove("active"));
      btn.classList.add("active"); state.kind = btn.dataset.kind; loadWallpapers();
    };
  });
  document.querySelectorAll("#detailModal .tab-btn").forEach((b) => {
    b.onclick = () => {
      document.querySelectorAll("#detailModal .tab-btn").forEach((x) => x.classList.toggle("active", x === b));
      document.querySelectorAll("#detailModal .tab-pane").forEach((p) => { p.hidden = p.dataset.pane !== b.dataset.tab; });
    };
  });

  let t;
  el("searchInput").addEventListener("input", (e) => {
    clearTimeout(t); t = setTimeout(() => { state.q = e.target.value.trim(); loadWallpapers(); }, 160);
  });
  el("sortSelect").onchange = (e) => { state.sort = e.target.value; loadWallpapers(); };
  el("orientationFilter").onchange = (e) => { state.orientation = e.target.value; loadWallpapers(); };
  el("ratingFilter").onchange = (e) => { state.rating = e.target.value; loadWallpapers(); };
  if (el("resolutionFilter")) el("resolutionFilter").onchange = (e) => { state.resolution = e.target.value; loadWallpapers(); };
  document.querySelectorAll("#diamondRateRow button").forEach((btn) => {
    btn.onclick = async () => {
      if (!state.selected) return;
      try {
        const updated = await api(`/api/wallpapers/${state.selected.id}/rate`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ score: Number(btn.dataset.score) }),
        });
        state.selected = updated;
        renderResonance(updated);
        toast(`Calificado con ${btn.dataset.score}◆ ${RESONANCE_LABELS[Number(btn.dataset.score)]}`);
        loadWallpapers();
      } catch (err) { toast(err.message, true); }
    };
  });
  if (el("minScoreFilter")) el("minScoreFilter").onchange = (e) => { state.minScore = Number(e.target.value) || 0; loadWallpapers(); };
  if (el("excludeTagsInput")) {
    let t;
    el("excludeTagsInput").oninput = (e) => {
      clearTimeout(t);
      t = setTimeout(() => { state.excludeTags = e.target.value; loadWallpapers(); }, 250);
    };
  }
  if (el("inspectPropsBtn")) el("inspectPropsBtn").onclick = async () => {
    if (!state.selected) return;
    const out = el("propsOutput");
    out.textContent = "Consultando...";
    try {
      const res = await api(`/api/wallpapers/${state.selected.id}/properties`);
      out.textContent = res.properties || "Sin propiedades";
    } catch (err) { out.textContent = err.message; }
  };
  if (el("myMonitorFilterBtn")) el("myMonitorFilterBtn").onclick = () => {
    const [w, h] = getTargetMonitorWH();
    const id = `${w}x${h}`;
    state.resolution = state.resolution === id ? "all" : id;
    if (el("resolutionFilter")) el("resolutionFilter").value = state.resolution;
    toast(state.resolution === "all" ? "Mostrando todas las resoluciones" : `Filtrando exacto para ${w}×${h}`);
    loadWallpapers();
  };
  document.querySelectorAll("#presetPills button").forEach((btn) => {
    btn.onclick = () => applyPowerPreset(btn.dataset.preset);
  });
  if (el("sddmApplyBtn")) el("sddmApplyBtn").onclick = () => { if (state.selected) applyToSddm(state.selected.id); };
  if (el("sddmPrepareBtn")) el("sddmPrepareBtn").onclick = () => { if (state.selected) prepareSddm(state.selected.id); };
  if (el("sddmApplyLocalBtn")) el("sddmApplyLocalBtn").onclick = () => { if (state.selected) applyToSddm(state.selected.id); };
  document.querySelectorAll("[data-sddm-tab]").forEach((button) => {
    button.onclick = () => switchSddmTab(button.dataset.sddmTab);
  });
  
  if (el("pluginSearchInput")) el("pluginSearchInput").oninput = (e) => { pluginSearch = e.target.value.trim().toLowerCase(); renderPlugins(); };
  document.querySelectorAll("#pluginTypeFilter button").forEach((btn) => {
    btn.onclick = () => {
      pluginFilterType = btn.dataset.ptype;
      document.querySelectorAll("#pluginTypeFilter button").forEach((b) => b.classList.toggle("active", b === btn));
      renderPlugins();
    };
  });
  document.querySelectorAll(".accent-swatches button[data-accent]").forEach((btn) => {
    btn.onclick = () => { applyAccentColor(btn.dataset.accent); toast(`Acento actualizado (${btn.dataset.accent})`); };
  });
  if (el("resetUiThemeBtn")) el("resetUiThemeBtn").onclick = async () => {
    await applyCustomThemePlugin("");
    localStorage.removeItem("wallpin_ui_accent");
    document.documentElement.style.removeProperty("--accent");
    await api("/api/settings", {
      method: "PUT", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ui_accent: "#83aaff" }),
    }).catch(() => {});
    toast("Interfaz restablecida al tema AETHER");
  };
  document.querySelectorAll("#sddmLayoutBar button").forEach((btn) => {
    btn.onclick = async () => {
      const layout = btn.dataset.layout;
      document.querySelectorAll("#sddmLayoutBar button").forEach((b) => b.classList.toggle("active", b === btn));
      const prev = el("sddmPreviewCard");
      if (prev) prev.className = `sddm-preview-card layout-${layout}`;
      try {
        await api("/api/settings", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ sddm_layout: layout }) });
        toast(`Plantilla SDDM: AETHER ${layout}`);
      } catch (err) { toast(err.message, true); }
    };
  });
  if (el("exportSettingsBtn")) el("exportSettingsBtn").onclick = async () => {
    try {
      const data = await api("/api/settings/export");
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = "aether-wallpin-settings.json";
      a.click();
      toast("Ajustes exportados");
    } catch (err) { toast(err.message, true); }
  };
  
  if (el("scanLocalBtn")) el("scanLocalBtn").onclick = async () => {
    try {
      const res = await api("/api/local/scan", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({}) });
      toast(`Indexados: ${res.imported} · Duplicados omitidos: ${res.duplicates_skipped}`);
      loadWallpapers();
      loadTags();
    } catch (err) { toast(err.message, true); }
  };
  document.querySelectorAll("#storeTypeFilter button").forEach((btn) => {
    btn.onclick = () => {
      storeType = btn.dataset.stype;
      document.querySelectorAll("#storeTypeFilter button").forEach((b) => b.classList.toggle("active", b === btn));
      renderStore();
    };
  });
  
  if (el("sddmRepoSearch")) el("sddmRepoSearch").oninput = (e) => { sddmRepoSearch = e.target.value.trim().toLowerCase(); renderSddmRepos(); };
  document.querySelectorAll("#sddmQtFilter button").forEach((btn) => {
    btn.onclick = () => {
      sddmQtFilter = btn.dataset.qt;
      document.querySelectorAll("#sddmQtFilter button").forEach((b) => b.classList.toggle("active", b === btn));
      renderSddmRepos();
    };
  });
  if (el("sddmTestBtn")) el("sddmTestBtn").onclick = async () => {
    try {
      const res = await api("/api/sddm/test", { method: "POST" });
      toast(res.message);
    } catch (err) { toast(err.message, true); }
  };
  if (el("newPlaylistBtn")) el("newPlaylistBtn").onclick = async () => {
    const name = prompt("Nombre de la nueva playlist:");
    if (!name) return;
    const iv = Number(prompt("Intervalo de rotación en minutos:", "30")) || 30;
    try {
      await api("/api/playlists", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name, interval_min: iv }),
      });
      loadPlaylists();
      toast("Playlist creada");
    } catch (err) { toast(err.message, true); }
  };

  ["openUploadBtn", "topUploadBtn", "heroUploadBtn", "emptyUploadBtn"].forEach((id) => el(id).onclick = () => openUpload("wallpaper"));
  ["heroPluginBtn", "openPluginUploadBtn"].forEach((id) => el(id).onclick = () => openUpload("plugin"));
  el("modeWallpaperTab").onclick = () => openUpload("wallpaper");
  el("modePluginTab").onclick = () => openUpload("plugin");
  el("scanWorkshopBtn").onclick = scanWorkshop;
  if (el("emptyDemoBtn")) el("emptyDemoBtn").onclick = importDemoWallpapers;
  el("emptyScanBtn").onclick = scanWorkshop;
  el("nowApplyBtn").onclick = () => state.selected && quickApply(state.selected.id);

  el("openSettingsBtn").onclick = () => {
    const s = state.system?.settings || {};
    el("setEngineBin").value = s.engine_bin || "linux-wallpaperengine";
    if (el("setDownloadDir")) el("setDownloadDir").value = s.download_dir || "";
    if (el("setLocalScanDirs")) el("setLocalScanDirs").value = s.local_scan_dirs || "";
    if (el("setStoreRepoUrl")) el("setStoreRepoUrl").value = s.store_repo_url || "";
    if (el("setPostApplyCmd")) el("setPostApplyCmd").value = s.post_apply_cmd || "";
    if (el("setSmartPauseMode")) el("setSmartPauseMode").value = s.smart_pause_mode || "pause";
    if (el("setPauseApps")) el("setPauseApps").value = s.pause_apps ?? "obs,blender,gamescope,lutris,wine";
    if (el("setLanguage")) el("setLanguage").value = s.language || (window.getCurrentLang ? getCurrentLang() : "es");
    el("setStaticBackend").value = s.static_backend || "auto";
    el("setAssetsDir").value = s.assets_dir || "";
    el("setFps").value = s.fps ?? 30;
    el("setHwdec").value = s.hwdec || "auto";
    el("setSilent").checked = Boolean(s.silent);
    el("setNvidiaFix").checked = Boolean(s.nvidia_gl_fix);
    el("setNoMouse").checked = Boolean(s.disable_mouse);
    el("setNoParallax").checked = Boolean(s.disable_parallax);
    el("settingsModal").hidden = false;
  };
  el("stopAllBtn").onclick = async () => {
    await api("/api/engine/stop", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ monitor: "all" }) });
    toast("Motor detenido."); loadSystem();
  };
  el("newBoardBtn").onclick = async () => {
    const name = prompt("Nombre del tablero:");
    if (!name?.trim()) return;
    const b = await api("/api/boards", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ name: name.trim() }) });
    state.boardId = b.id; await loadBoards(); loadWallpapers();
  };

  document.querySelectorAll("[data-close]").forEach((b) => b.onclick = () => { el(b.dataset.close).hidden = true; });
  document.querySelectorAll(".modal-backdrop").forEach((bd) => bd.addEventListener("click", (e) => { if (e.target === bd) bd.hidden = true; }));

  el("applyBtn").onclick = async () => {
    if (!state.activeWallpaper) return;
    const monitor = el("detailMonitor").value || "default";
    const span = el("spanCheckbox").checked ? (state.system?.monitors || []).map((m) => m.name) : null;
    try {
      const res = await api(`/api/wallpapers/${state.activeWallpaper.id}/apply`, {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          monitor, span_monitors: span,
          overrides: { fps: Number(el("overrideFps").value) || 30, scaling: el("overrideScaling").value, volume: Number(el("overrideVolume").value) || 0, silent: el("overrideSilent").checked },
        }),
      });
      toast(`Aplicado con ${res.backend}`); loadSystem();
    } catch (err) { toast(err.message, true); }
  };
  el("likeBtn").onclick = () => state.activeWallpaper && toggleLike(state.activeWallpaper.id);
  el("deleteBtn").onclick = async () => {
    if (!state.activeWallpaper || !confirm(`¿Eliminar "${state.activeWallpaper.title}"?`)) return;
    await api(`/api/wallpapers/${state.activeWallpaper.id}`, { method: "DELETE" });
    el("detailModal").hidden = true; loadWallpapers(); loadBoards();
  };
  el("commentForm").onsubmit = async (e) => {
    e.preventDefault();
    if (!state.activeWallpaper) return;
    await api(`/api/wallpapers/${state.activeWallpaper.id}/comments`, {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ body: el("commentBody").value.trim() }),
    });
    el("commentBody").value = "";
    renderComments((await api(`/api/wallpapers/${state.activeWallpaper.id}`)).comments || []);
  };
  el("uploadFile").onchange = () => {
    const f = el("uploadFile").files[0];
    if (f) {
      el("dropzoneLabel").textContent = `Seleccionado: ${f.name}`;
      if (!el("uploadTitle").value.trim()) el("uploadTitle").value = f.name.replace(/\.[^.]+$/, "");
    }
  };
  el("pluginFile").onchange = () => {
    const f = el("pluginFile").files[0];
    if (f) el("pluginDropzoneLabel").textContent = `Plugin listo: ${f.name}`;
  };
  el("uploadForm").onsubmit = async (e) => {
    e.preventDefault();
    const f = el("uploadFile").files[0];
    if (!f) return toast("Elegí un archivo.", true);
    const fd = new FormData();
    fd.append("file", f);
    if (el("uploadCopyrightOk") && !el("uploadCopyrightOk").checked) {
      return toast("Confirmá los derechos de autor o crédito válido antes de publicar.", true);
    }
    fd.append("title", el("uploadTitle").value.trim());
    fd.append("rating", el("uploadRating").value);
    fd.append("description", el("uploadDesc").value.trim());
    fd.append("tags", el("uploadTags").value.trim());
    if (el("uploadQualityTier")) fd.append("quality_tier", el("uploadQualityTier").value);
    if (el("uploadAuthor") && el("uploadAuthor").value.trim()) fd.append("author", el("uploadAuthor").value.trim());
    if (el("uploadAuthorUrl")) fd.append("author_url", el("uploadAuthorUrl").value.trim());
    if (el("uploadSourceUrl")) fd.append("source_url", el("uploadSourceUrl").value.trim());
    if (el("uploadLicense")) fd.append("license", el("uploadLicense").value);
    if (el("uploadIsOriginal")) fd.append("is_original", el("uploadIsOriginal").checked ? "true" : "false");
    if (el("uploadThumb").files[0]) fd.append("thumbnail", el("uploadThumb").files[0]);
    try {
      await api("/api/wallpapers", { method: "POST", body: fd });
      el("uploadForm").reset(); el("dropzoneLabel").textContent = "Arrastrá tu imagen, video o escena .zip aquí";
      el("uploadModal").hidden = true; toast("Fondo publicado con metadatos técnicos.");
      loadTags(); loadWallpapers();
    } catch (err) { toast(err.message, true); }
  };
  el("pluginForm").onsubmit = async (e) => {
    e.preventDefault();
    const f = el("pluginFile").files[0];
    if (!f) return toast("Elegí un .zip de plugin.", true);
    const fd = new FormData(); fd.append("file", f);
    try {
      const p = await api("/api/plugins/install", { method: "POST", body: fd });
      el("pluginForm").reset(); el("pluginDropzoneLabel").textContent = "Seleccioná el paquete .zip del plugin";
      el("uploadModal").hidden = true; toast(`Plugin "${p.name}" instalado.`);
      loadPlugins(); loadTags(); loadWallpapers();
    } catch (err) { toast(err.message, true); }
  };
  el("settingsForm").onsubmit = async (e) => {
    e.preventDefault();
    await api("/api/settings", {
      method: "PUT", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        engine_bin: el("setEngineBin").value.trim() || "linux-wallpaperengine",
        static_backend: el("setStaticBackend").value, assets_dir: el("setAssetsDir").value.trim(),
        fps: Number(el("setFps").value) || 30, hwdec: el("setHwdec").value,
        silent: el("setSilent").checked, nvidia_gl_fix: el("setNvidiaFix").checked,
        disable_mouse: el("setNoMouse").checked, disable_parallax: el("setNoParallax").checked,
      battery_eco: el("setBatteryEco") ? el("setBatteryEco").checked : true,
      sync_sddm: el("setSyncSddm") ? el("setSyncSddm").checked : false,
      auto_rotate: el("setAutoRotate") ? el("setAutoRotate").checked : false,
      theme_hook: el("setThemeHook") ? el("setThemeHook").value : "none",
      post_apply_cmd: el("setPostApplyCmd") ? el("setPostApplyCmd").value : "",
      store_repo_url: el("setStoreRepoUrl") ? el("setStoreRepoUrl").value.trim() : "",
      download_dir: el("setDownloadDir") ? el("setDownloadDir").value.trim() : "",
      local_scan_dirs: el("setLocalScanDirs") ? el("setLocalScanDirs").value.trim() : "",
      smart_pause_mode: el("setSmartPauseMode") ? el("setSmartPauseMode").value : "pause",
      pause_apps: el("setPauseApps") ? el("setPauseApps").value.trim() : "",
      language: el("setLanguage") ? el("setLanguage").value : "es",
      }),
    });
    if (el("setLanguage") && window.applyLanguage) applyLanguage(el("setLanguage").value);
    el("settingsModal").hidden = true; toast("Ajustes guardados."); loadSystem();
  };
}

(async function init() {
  bindEvents();
  const initialParams = new URLSearchParams(window.location.search);
  if (initialParams.get("tag")) state.tag = initialParams.get("tag");
  if (initialParams.get("kind") && ["all", "static", "animated", "video", "scene", "plugin"].includes(initialParams.get("kind"))) {
    state.kind = initialParams.get("kind");
  }
  if (initialParams.get("q")) {
    state.q = initialParams.get("q");
    if (el("searchInput")) el("searchInput").value = state.q;
  }
  document.querySelectorAll(".chip[data-kind]").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.kind === state.kind);
  });
  if (el("langSelect")) {
    el("langSelect").onchange = async (e) => {
      const lang = e.target.value;
      if (window.applyLanguage) applyLanguage(lang);
      try {
        await api("/api/settings", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ language: lang }) });
      } catch (_) {}
      if (state.view === "stats") renderStats();
    };
  }
  if (el("refreshStatsBtn")) el("refreshStatsBtn").onclick = () => loadWallpapers().then(renderStats);
  if (el("densityToggleBtn")) {
    const applyDensity = (compact) => {
      const g = document.querySelector(".masonry-grid");
      if (g) g.style.gridTemplateColumns = compact ? "repeat(auto-fill,minmax(170px,1fr))" : "";
      localStorage.setItem("aether_compact", compact ? "1" : "0");
    };
    applyDensity(localStorage.getItem("aether_compact") === "1");
    el("densityToggleBtn").onclick = () => applyDensity(localStorage.getItem("aether_compact") !== "1");
  }
  if (el("checkMissingBtn")) {
    el("checkMissingBtn").onclick = async () => {
      try {
        const res = await api("/api/local/check-missing", { method: "POST" });
        const pruneBtn = el("pruneMissingBtn");
        if (res.missing_count > 0) {
          toast(`Encontradas ${res.missing_count} rutas rotas.`, true);
          if (pruneBtn) { pruneBtn.hidden = false; pruneBtn.textContent = `Limpiar ${res.missing_count} rotas`; }
        } else {
          toast("Biblioteca sana: 0 rutas rotas.");
          if (pruneBtn) pruneBtn.hidden = true;
        }
      } catch (e) { toast(e.message, true); }
    };
  }
  if (el("pruneMissingBtn")) {
    el("pruneMissingBtn").onclick = async () => {
      try {
        const res = await api("/api/local/prune-missing", { method: "POST" });
        toast(`Se limpiaron ${res.removed} entradas rotas.`);
        el("pruneMissingBtn").hidden = true;
        loadWallpapers().then(renderStats);
      } catch (e) { toast(e.message, true); }
    };
  }
  if (el("importSettingsInput")) {
    el("importSettingsInput").onchange = async (e) => {
      const f = e.target.files[0];
      if (!f) return;
      try {
        const parsed = JSON.parse(await f.text());
        await api("/api/settings", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(parsed) });
        if (parsed.language && window.applyLanguage) applyLanguage(parsed.language);
        toast("Respaldo JSON importado correctamente.");
        loadSystem();
      } catch (err) { toast("JSON inválido: " + err.message, true); }
      e.target.value = "";
    };
  }
  if (el("setAutostart")) {
    api("/api/system/autostart").then((r) => { if (el("setAutostart")) el("setAutostart").checked = Boolean(r.enabled); }).catch(() => {});
    el("setAutostart").onchange = async (e) => {
      try {
        const r = await api("/api/system/autostart", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ enabled: e.target.checked }) });
        toast(r.enabled ? "Autostart activado en ~/.config/autostart/aether.desktop" : "Autostart desactivado.");
      } catch (err) { toast(err.message, true); }
    };
  }
  if (el("saveDayNightBtn")) {
    el("saveDayNightBtn").onclick = async () => {
      try {
        await api("/api/settings", {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            day_night_enabled: Boolean(el("dayNightEnabled")?.checked),
            day_playlist_id: Number(el("dayPlaylistSelect")?.value || 0),
            night_playlist_id: Number(el("nightPlaylistSelect")?.value || 0),
            day_start_hour: Math.max(0, Math.min(23, Number(el("dayStartHour")?.value ?? 7))),
            night_start_hour: Math.max(0, Math.min(23, Number(el("nightStartHour")?.value ?? 19))),
          }),
        });
        toast("Horario Día/Noche guardado.");
        await loadSystem();
        syncDayNightUI();
      } catch (err) { toast(err.message, true); }
    };
  }
  if (el("reportWallpaperBtn")) {
    el("reportWallpaperBtn").onclick = async () => {
      const wp = state.activeWallpaper;
      if (!wp) return;
      const reason = prompt("Motivo del reporte (copyright, sin crédito, contenido inapropiado):", "copyright");
      if (!reason) return;
      try {
        await api("/api/reports", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ wallpaper_id: wp.id, reason }) });
        toast("Reporte registrado para revisión.");
      } catch (err) { toast(err.message, true); }
    };
  }
  bindQuickEffects();
  bindSocialMotion();
  if (window.applyLanguage) applyLanguage(getCurrentLang());
  await loadMe();
  loadResolutions();
  await loadSystem();
  await Promise.all([loadBoards(), loadTags(), loadWallpapers(), loadPlugins()]);
})();

// Micro-interacción magnética inspirada en anime.js para íconos sociales
function bindSocialMotion() {
  if (window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  document.querySelectorAll(".social-row .social-icon").forEach((icon) => {
    icon.addEventListener("mousemove", (ev) => {
      const r = icon.getBoundingClientRect();
      const dx = (ev.clientX - (r.left + r.width / 2)) * 0.26;
      const dy = (ev.clientY - (r.top + r.height / 2)) * 0.26;
      icon.style.transform = `translate(${dx.toFixed(1)}px, ${(dy - 3).toFixed(1)}px) scale(1.14)`;
    });
    icon.addEventListener("mouseleave", () => {
      icon.style.transform = "";
    });
  });
}

function syncDayNightUI() {
  const s = state.system?.settings || {};
  const pls = state.playlists || [];
  const fillSel = (id, selectedVal) => {
    const sel = el(id);
    if (!sel) return;
    sel.innerHTML = `<option value="0">— Elegir —</option>` +
      pls.map((p) => `<option value="${p.id}">${escapeHtml(p.name)}</option>`).join("");
    sel.value = String(selectedVal || 0);
  };
  if (el("dayNightEnabled")) el("dayNightEnabled").checked = Boolean(s.day_night_enabled);
  if (el("dayStartHour")) el("dayStartHour").value = s.day_start_hour ?? 7;
  if (el("nightStartHour")) el("nightStartHour").value = s.night_start_hour ?? 19;
  fillSel("dayPlaylistSelect", s.day_playlist_id);
  fillSel("nightPlaylistSelect", s.night_playlist_id);
}

function bindQuickEffects() {
  const filters = {
    none: "",
    blur: "blur(5px)",
    vignette: "contrast(1.06) brightness(0.92)",
    dim: "brightness(0.76) saturate(0.92)",
    warm: "sepia(0.24) saturate(1.12)",
    cool: "hue-rotate(12deg) saturate(1.05) brightness(0.96)",
    bw: "grayscale(1) contrast(1.12)",
  };
  const chips = el("quickEffectChips");
  if (chips) {
    chips.querySelectorAll(".chip").forEach((btn) => {
      btn.onclick = () => {
        const fx = btn.dataset.fx || "none";
        window._selectedQuickFx = fx;
        chips.querySelectorAll(".chip").forEach((b) => b.classList.toggle("active", b === btn));
        const imgEl = el("detailMedia")?.querySelector("img");
        if (imgEl) imgEl.style.filter = filters[fx] || "";
      };
    });
  }
  if (el("applyQuickEffectBtn")) {
    el("applyQuickEffectBtn").onclick = async () => {
      const wp = state.activeWallpaper;
      if (!wp || wp.kind !== "static") return;
      const fx = window._selectedQuickFx || "none";
      const mon = el("detailMonitor")?.value || el("monitorSelect")?.value || "default";
      try {
        toast(`Aplicando efecto "${fx}"...`);
        await api(`/api/wallpapers/${wp.id}/effect`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ effect: fx, monitor: mon }),
        });
        toast(`Fondo aplicado con efecto "${fx}".`);
      } catch (err) { toast(err.message, true); }
    };
  }
}
