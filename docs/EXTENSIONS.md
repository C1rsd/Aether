# Extensiones de Aether

Aether distingue tres tipos de paquetes para no confundir temas, fuentes y plugins ejecutables.

## `theme`: tema de interfaz

```json
{
  "id": "aether-nord-theme",
  "name": "Tema Nord Frost (UI)",
  "version": "1.0.0",
  "entry": "theme.css",
  "kind": "theme",
  "tags": ["theme", "ui"]
}
```

El entry debe ser un CSS válido incluido en el ZIP. Un theme se registra en Plugins & Temas y no crea un wallpaper.

## `source`: extensión de fuente

```json
{
  "id": "ejemplo-source",
  "name": "Fuente de ejemplo",
  "version": "0.1.0",
  "entry": "source.json",
  "kind": "source",
  "tags": ["source", "web"]
}
```

`source.json` puede describir un catálogo JSON, hosts permitidos y rutas de búsqueda. Esta base permite construir extensiones tipo Mihon/Aniyomi sin ejecutar código automáticamente. La búsqueda e importación desde fuentes externas todavía forma parte del roadmap de producto.

## `plugin`: plugin ejecutable

```json
{
  "id": "ejemplo-plugin",
  "name": "Plugin de ejemplo",
  "version": "1.0.0",
  "entry": "run.sh",
  "kind": "plugin",
  "tags": ["plugin"]
}
```

Este tipo puede crear un wallpaper asociado y ejecutar su entry al aplicar el fondo. Por eso requiere revisión de seguridad: no instales ZIP de terceros sin inspeccionar su código.

## Reglas comunes

- `id` se normaliza a un componente de ruta seguro.
- `entry` no puede ser absoluto ni contener `..` o separadores de directorios no permitidos.
- Los themes y sources no se agregan a la galería como fondos.
- Los assets de plugins desactivados no se sirven.
- Los errores de SQLite se devuelven en lugar de informarse como instalación exitosa.
