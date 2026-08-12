# Changelog

Todos los cambios notables de este proyecto se documentan en este
archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/),
y este proyecto sigue [Versionado Semántico](https://semver.org/lang/es/).

## [0.1.0] - 2026-08-12

> El proyecto se desarrolló bajo el nombre de trabajo "Furina" y se
> renombró a **Vitrola** antes de esta primera versión, para no
> depender de una marca de terceros (el personaje de Genshin Impact que
> inspiró el nombre original). El logo no cambia: siempre fue un diseño
> propio sin relación con esa IP.

Primera versión empaquetada del proyecto: biblioteca musical local con
reproducción Hi-Fi, sincronización con Android y builds reproducibles
para Arch, Debian/Ubuntu y Fedora.

### Añadido

- Scaffold del proyecto (Tauri v2 + Svelte/TypeScript + Vite).
- Motor de esquema y migraciones SQLite (`rusqlite_migration`) y capa de
  queries para biblioteca, dispositivos y registro de sincronización.
- `AppError` unificado con códigos de estado constantes para el IPC
  (el backend nunca envía texto localizado; el frontend traduce).
- Auto-descubrimiento de biblioteca musical (importer): escaneo de la
  jerarquía `Artista/Álbum/Pista`, fallback de metadatos por nombre de
  carpeta, detección de carátulas externas y barra de progreso real.
- Motor de plantillas y saneamiento de rutas (path router) configurable
  vía `config.toml`.
- Internacionalización con `svelte-i18n` (español por defecto) y
  persistencia de idioma/tema en `app_settings`.
- Tagging API real con `lofty` y detección USB real con `rusb`.
- Transcodificación al vuelo vía `ffmpeg` con caché en `~/.cache/`.
- Motor de audio Hi-Fi (`symphonia` + `cpal`): decodificación en
  streaming, seek, seguimiento de posición y salida bit-perfect.
- Reproducción desde la UI, visualizador de espectro, controles
  clásicos y cola de reproducción.
- Integración MPRIS (D-Bus) con carátula.
- Vistas de Biblioteca, Dispositivos y Ajustes, con agregación completa
  de comandos Tauri y `AppState`.
- Sincronización delta real (comparación de hashes) más stubs de
  udev/ADB/MTP para las siguientes iteraciones.
- Agrupación de álbumes y artistas por título, cálculo robusto de
  duración y control de volumen.
- Sidebar y barra superior de reproducción, grillas de álbum/artista.
- Branding: logo de la app (ícono de escritorio, iOS y Android).
- Empaquetado reproducible para Arch (`.pkg.tar.zst`), Debian/Ubuntu
  (`.deb`) y Fedora (`.rpm`) vía Podman o Docker (`packaging/build.sh`),
  con documentación paso a paso en `packaging/README.md`.
- Licencia MIT (`LICENSE`).

### Corregido

- La reproducción no arrancaba desde la UI (canvas roto y falta de
  feedback durante la carga).
- La cola de reproducción quedaba escondida; se movió al menú principal.
- Condición de carrera en la integración MPRIS.
- Pipeline de empaquetado, que nunca había corrido de punta a punta:
  Node desactualizado en la imagen de Debian (vía NodeSource ahora),
  flag inválido de `tauri-cli` en el `PKGBUILD` de Arch, símbolos de
  `sqlite3` sin resolver por los `CFLAGS`/`LDFLAGS` de hardening que
  inyecta `makepkg` sobre `libsqlite3-sys` (feature `bundled`), y
  extracción de artefactos rota en las tres distros por un bind-mount
  que tapaba el paquete recién construido antes de poder copiarlo.
