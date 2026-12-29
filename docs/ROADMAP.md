# Aether — Roadmap

Este documento separa las **funciones de producto** de los **ajustes técnicos** para que el proyecto sea más fácil de entender y priorizar.

## Funciones de producto

### 1. Galería de fondos
- Subir imágenes y videos estáticos o animados.
- Indexar carpetas locales sin copiar los archivos originales.
- Mostrar novedades en el home y separar “Mi biblioteca” de los fondos de pruebas.
- Detectar duplicados por SHA-256 y por URL de fuente, y marcarlos visualmente.
- Preview animada al pasar el mouse, pausando y reiniciando al retirarlo.

### 2. Extensiones tipo Mihon / Aniyomi
- Registrar extensiones de fuentes con `plugin.json`.
- Distinguir `theme`, `source` y `plugin` sin ejecutar códigos innecesarios.
- Buscar e importar contenido desde fuentes externas con atribución y enlaces originales.
- Permitir habilitar, deshabilitar y actualizar extensiones desde la interfaz.

### 3. SDDM
- **Mi SDDM local:** preparar, probar e instalar el tema generado desde un fondo de la galería.
- **Repositorios SDDM:** explorar repositorios externos de GitHub y copiar sus instrucciones de instalación.
- Mantener ambos flujos separados para que no parezcan lo mismo.

### 4. Descargas y bibliotecas
- Configurar carpetas de descarga y escaneo desde Ajustes.
- Evitar duplicados y mostrar el origen de cada fondo.
- Facilitar la importación de catálogos públicos sin ejecutar plugins de terceros.

## Ajustes técnicos y mejoras

1. Home más rápido: priorizar novedades y cargar menos imágenes al entrar.
2. Preview de video: pausar, reiniciar y cancelar reproducciones pendientes al salir del hover.
3. Traducción completa de la interfaz y sincronización entre servidor y navegador.
4. Paginación o carga progresiva para bibliotecas grandes.
5. Validación de rutas, permisos y errores de SQLite en plugins y SDDM.
6. Autenticación y control de acceso antes de exponer el servidor fuera de localhost.
7. Pruebas de compilación, APIs, galería, plugins y SDDM antes de cada publicación.

## Estado actual

La base incluye Rust + Axum + SQLite, galería web, themes UI, escáner local recursivo, previews, playlists y preparación SDDM. El siguiente paso de producto es completar las extensiones de fuentes y la importación segura de catálogos; el siguiente paso técnico es mejorar carga, paginación y pruebas.
