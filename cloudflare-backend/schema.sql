-- Aether Cloud (Cloudflare D1)
CREATE TABLE IF NOT EXISTS wallpapers (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN ('static','video','scene','sddm')),
  file_url TEXT NOT NULL,
  thumb_url TEXT DEFAULT '',
  resolution TEXT DEFAULT '',
  quality_tier TEXT DEFAULT 'auto',
  format TEXT DEFAULT '',
  file_size INTEGER NOT NULL DEFAULT 0,
  sha256 TEXT UNIQUE,
  author TEXT NOT NULL DEFAULT 'Comunidad',
  author_url TEXT DEFAULT '',
  source_url TEXT DEFAULT '',
  license TEXT NOT NULL DEFAULT 'CC BY 4.0',
  is_original INTEGER NOT NULL DEFAULT 0,
  tags TEXT DEFAULT '[]',
  score_sum INTEGER NOT NULL DEFAULT 0,
  score_votes INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'active',
  created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS reports (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  wallpaper_id TEXT NOT NULL,
  reason TEXT NOT NULL,
  contact_email TEXT DEFAULT '',
  details TEXT DEFAULT '',
  created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_wp_sha256 ON wallpapers(sha256);
CREATE INDEX IF NOT EXISTS idx_wp_status ON wallpapers(status);
