# Aether

Aether es un gestor de fondos de pantalla para Linux con una galería web tipo Pinterest, soporte para imágenes y videos, temas de interfaz, extensiones y preparación de temas SDDM.

> **Licencia:** MIT. Repositorio: https://github.com/C1rsd/Aether

## ¿Qué incluye hoy?

- Galería web con masonry, búsqueda, tags, filtros y detalle de cada fondo.
- Subida de imágenes y videos y escaneo recursivo de carpetas locales sin copiar los originales.
- Detección de duplicados por SHA-256 y por URL de fuente.
- Preview de videos al pasar el mouse, con pausa y reinicio al retirarlo.
- Themes UI como Nord, cargados desde plugins y persistidos en los ajustes.
- Base para extensiones de fuentes (`kind: "source"`), separadas de los plugins ejecutables.
- SDDM local: preparar, probar e instalar un tema generado desde un fondo.
- Repositorios SDDM de GitHub en una pestaña separada.
- Playlists, efectos rápidos, perfiles de creadores y ajustes exportables.

El detalle de producto y las prioridades está en [docs/ROADMAP.md](docs/ROADMAP.md). El formato de extensiones está en [docs/EXTENSIONS.md](docs/EXTENSIONS.md).

## Requisitos

En Arch Linux:

```bash
sudo pacman -S --needed base-devel cmake pkgconf rustup ffmpeg
rustup default stable
```

Para aplicar fondos en el escritorio también necesitás un backend compatible, por ejemplo `awww`, `swaybg` o `mpvpaper`. **No hace falta comprar Wallpaper Engine.** Las escenas de Wallpaper Engine son una compatibilidad opcional y dependen de un motor compatible.

## Compilación y ejecución

```bash
chmod +x install.sh run.sh wallpin-cli.sh
./install.sh web
./run.sh web
```

Aether abre en `http://127.0.0.1:4782`.

`install.sh web` compila solamente `wallpin-web`. Si el instalador pide `sudo` para los paquetes de Arch y ya tenés las dependencias, podés compilar directamente:

```bash
cargo build --release -p wallpin-web
```

## Uso rápido

1. Entrá a **Inicio**: por defecto muestra novedades y fuentes web; usá **Mi biblioteca** para ver los fondos `local` de pruebas.
2. Subí un archivo desde **Publicar** o configurá carpetas en **Ajustes → Carpetas locales para escanear**.
3. Usá **Plugins & Temas** para aplicar temas UI o registrar extensiones de fuentes.
4. En **SDDM Login**, elegí **Mi SDDM local** para preparar un fondo o **Repositorios GitHub** para ver temas externos.
5. Los duplicados se marcan con la etiqueta `duplicado` cuando se detecta el mismo SHA-256.

## Arquitectura

| Componente | Tecnología |
|---|---|
| Servicio web y APIs | Rust + Axum |
| Núcleo de fondos y motor | Rust + `wallpin-core` |
| Base local | SQLite |
| Interfaz | HTML + CSS + JavaScript |
| Interfaz nativa opcional | Slint (`aether-slint`) |
| Backend cloud opcional | Cloudflare Workers, D1 y R2 |

## Extensiones y seguridad

Los paquetes ZIP se validan antes de registrarse. Los themes y las extensiones de fuente no se agregan como fondos ni se ejecutan como wallpapers. Los plugins ejecutables requieren revisión previa; Aether no debe exponer sus endpoints de instalación o aplicación a Internet sin autenticación.

Consulta [docs/EXTENSIONS.md](docs/EXTENSIONS.md) para los manifests `theme`, `source` y `plugin`.

## Desarrollo

```bash
cargo check -p wallpin-web
node --check wallpin-web/static/app.js
node --check wallpin-web/static/i18n.js
cargo build --release -p wallpin-web
```

## Licencia

MIT — ver [LICENSE](LICENSE).
