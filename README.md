# Vitrola

Sistema de escritorio de alto rendimiento para gestión de bibliotecas musicales, decodificación Hi-Fi (bit-perfect) y sincronización bidireccional con Android.

**Stack:** Svelte + TypeScript (Vite, sin SvelteKit) · Rust · Tauri v2 · SQLite (`rusqlite`, modo WAL) · `symphonia`/`cpal` · `lofty` · FFmpeg.

## Capturas de pantalla

<p align="center">
  <img src="docs/screenshots/library.png" width="45%" alt="Canciones, con el buscador y la biblioteca importada" />
  <img src="docs/screenshots/albums.png" width="45%" alt="Grilla de Álbumes con carátulas" />
  <img src="docs/screenshots/youtube.png" width="45%" alt="Sección de YouTube con una URL analizada y la lista de descargados" />
  <img src="docs/screenshots/playlists.png" width="45%" alt="Una lista de reproducción con pistas locales y de YouTube mezcladas" />
  <img src="docs/screenshots/settings.png" width="45%" alt="Ajustes: tema, dispositivo de salida y editor de plantillas de rutas" />
</p>

## Requisitos

- Node.js 20+ y npm
- Rust estable (`rustup`) y las dependencias nativas de Tauri v2 para Linux (WebKit2GTK 4.1, GTK3, `libmtp`)
- `ffmpeg` (transcodificación) y `adb`/`pkexec` disponibles en el `PATH` si se va a probar sincronización/udev en el futuro

## Comandos clave

```bash
npm install          # dependencias del frontend
npm run tauri dev    # desarrollo con hot-reload (abre la ventana de escritorio)
npm run build        # build de producción del frontend (dist/)
npm run check        # type-check de TS/Svelte

cd src-tauri
cargo clippy -- -D warnings   # linter estricto
cargo test                    # unitarios + integración (ver nota de tests abajo)
```

## Estado de los módulos

Esta primera pasada del scaffold implementa de forma **real y funcional** todo lo que no depende de un dispositivo Android conectado ni de escritura privilegiada del sistema:

| Módulo (spec) | Estado |
|---|---|
| 4. Gestión de Estado (DB) / 11. Migraciones | ✅ Real — `rusqlite_migration`, PRAGMAs por conexión |
| 5. Motor de Audio (Hi-Fi Core) | ✅ Real — `symphonia` + `cpal`, hilo dedicado |
| 6. Edición de Metadatos (Tagging API) | ✅ Real — `lofty` + MusicBrainz/Cover Art Archive (rate limit 1 req/s) |
| 3. Transcodificación | ✅ Real — invocación async de `ffmpeg` + caché en `~/.cache/vitrola` |
| 8. Auto-Descubrimiento (Library Importer) | ✅ Real — escaneo, fallback a carpetas, blake3, batch insert |
| 9. Motor de Plantillas y Rutas | ✅ Real — `config.toml`, saneamiento por segmento |
| 10. i18n | ✅ Real — español por defecto, `svelte-i18n`, backend nunca envía strings localizados |
| 1. USB (detección) | ✅ Real — enumeración `rusb` (idVendor/idProduct) |
| 2. Sync Engine (delta) | ✅ Real — comparación de hashes contra `sync_ledger` |
| 1. USB (reglas udev) | 🚧 Stub — requiere escritura privilegiada real (`pkexec`/`udevadm`) |
| 2. Sync Engine (ADB/MTP) | 🚧 Stub — requiere un dispositivo Android conectado |
| 7. Empaquetado | 🚧 Esqueletos de Containerfile/PKGBUILD, no probados en CI todavía |

Los módulos marcados como stub devuelven códigos de error tipados (`ERR_SYNC_NOT_IMPLEMENTED`, `ERR_USB_NOT_IMPLEMENTED`) en vez de simular funcionalidad que no existe.

## Tests

```bash
cd src-tauri
cargo test                 # suite normal: no requiere red, dispositivo de audio ni ffmpeg
cargo test -- --ignored    # suite de integración: requiere ffmpeg del sistema y/o
                            # un dispositivo de audio real; los tests de red
                            # (MusicBrainz/Cover Art Archive) siguen sin correr salvo
                            # que se ejecuten explícitamente contra la API pública
```

## Empaquetado

Los Containerfiles bajo `packaging/` aíslan el build en Podman y no forman parte del loop de desarrollo:

```bash
packaging/build.sh arch     # .pkg.tar.zst vía PKGBUILD/makepkg
packaging/build.sh debian   # .deb vía cargo tauri build
packaging/build.sh fedora   # .rpm vía cargo tauri build
packaging/build.sh all
```

## Normativas de desarrollo

- Sin `panic!` en rutas alcanzables desde comandos Tauri: errores tipados vía `thiserror` (`src-tauri/src/error.rs`), con códigos constantes (`ERR_*`) que el frontend traduce — el backend nunca envía strings localizados.
- Operaciones de I/O (escaneo, transcodificación, decodificación de audio) corren en hilos dedicados o tareas de bloqueo, nunca en el hilo de IPC de Tauri.
- Commits atómicos, sin coautores.

## Licencia

MIT — ver [`LICENSE`](./LICENSE).
