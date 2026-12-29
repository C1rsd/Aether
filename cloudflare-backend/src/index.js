const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET,POST,OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type,Authorization",
};

function json(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", ...CORS },
  });
}

export default {
  async fetch(req, env) {
    if (req.method === "OPTIONS") return new Response(null, { status: 204, headers: CORS });
    const url = new URL(req.url);

    if (url.pathname === "/health") {
      return json({ ok: true, service: "aether-cloud-api", schema: "aether-feed/v1" });
    }

    if (url.pathname === "/v1/feed" && req.method === "GET") {
      const q = (url.searchParams.get("q") || "").trim();
      const kind = (url.searchParams.get("kind") || "").trim();
      const limit = Math.min(100, Math.max(1, Number(url.searchParams.get("limit") || 40)));
      let sql = "SELECT * FROM wallpapers WHERE status = 'active'";
      const binds = [];
      if (kind && kind !== "all") { sql += " AND kind = ?"; binds.push(kind); }
      if (q) { sql += " AND (title LIKE ? OR author LIKE ? OR tags LIKE ?)"; const lk = `%${q}%`; binds.push(lk, lk, lk); }
      sql += " ORDER BY created_at DESC LIMIT ?";
      binds.push(limit);
      const { results } = await env.AETHER_DB.prepare(sql).bind(...binds).all();
      const items = (results || []).map((r) => ({
        ...r,
        is_original: Boolean(r.is_original),
        tags: (() => { try { return JSON.parse(r.tags || "[]"); } catch { return []; } })(),
        resonance_avg: r.score_votes > 0 ? Math.round((r.score_sum / r.score_votes) * 10) / 10 : 0,
      }));
      return json({ name: "Aether Cloud", version: "1.0.0", items });
    }

    if (url.pathname === "/v1/report" && req.method === "POST") {
      const body = await req.json().catch(() => ({}));
      const wallpaperId = String(body.wallpaper_id || "").trim();
      const reason = String(body.reason || "copyright").trim().slice(0, 120);
      if (!wallpaperId) return json({ error: "Falta wallpaper_id" }, 400);
      await env.AETHER_DB.prepare(
        "INSERT INTO reports (wallpaper_id, reason, contact_email, details) VALUES (?, ?, ?, ?)"
      ).bind(
        wallpaperId,
        reason,
        String(body.contact_email || "").slice(0, 160),
        String(body.details || "").slice(0, 1000)
      ).run();
      return json({ ok: true, message: "Reporte registrado para revisión." }, 201);
    }

    return json({ error: "Not found" }, 404);
  },
};
