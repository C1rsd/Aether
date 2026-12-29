# Despliegue de Aether Cloud (Cloudflare Workers + R2 + D1)

1. Instalá Wrangler: `npm i -g wrangler && wrangler login`
2. Creá la base D1: `wrangler d1 create aether-db` (pegá el `database_id` en `wrangler.toml`)
3. Aplicá el esquema: `wrangler d1 execute aether-db --remote --file=schema.sql`
4. Creá el bucket R2: `wrangler r2 bucket create aether-wallpapers`
5. Desplegá el Worker: `wrangler deploy`

Luego pegá `https://tu-worker.workers.dev/v1/feed` en **Aether → Ajustes → URL Tienda Cloud**.
