# Changelog

Todos los cambios notables de este proyecto se documentan en este
archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/),
y este proyecto sigue [Versionado Semántico](https://semver.org/lang/es/).

## [0.2.0] - 2026-08-15

Control remoto de MPD (module 12): sección paralela y autocontenida
para controlar un servidor MPD externo, sin duplicar su biblioteca ni
su cola en SQLite.

### Añadido

- Protocolo propio de MPD sobre `TcpStream` (`src-tauri/src/mpd/`), en
  un hilo dedicado con reconexión automática y push de estado vía el
  comando `idle` (eventos `vitrola://mpd-*`) en vez de polling.
- Transporte completo, volumen, aleatorio/repetir y cola en vivo
  (reproducir/quitar/vaciar), con paginado real en vez de cargar la
  cola entera de una.
- Búsqueda de MPD en su propia pestaña, con "agregar a la cola" y
  "reproducir ya" (sin vaciar la cola actual).
- Navegación por Álbumes y Artistas de MPD, agrupando en una sola
  tarjeta los álbumes con pistas acreditadas a distintos artistas
  (compilaciones, colaboraciones).
- Carátulas de MPD (embebida o de carpeta, `readpicture`/`albumart`)
  cacheadas en disco.
- Botón para mezclar toda la biblioteca de MPD en la cola en un solo
  comando (`add ""` + `shuffle`).
- Reproducir con un botón sobre la miniatura en las filas de canción de
  MPD, igual que en biblioteca local/YouTube.
- Barra superior unificada: muestra el reproductor local o MPD según
  cuál esté sonando, con un distintivo "MPD", y exclusión mutua entre
  ambos (reproducir uno pausa el otro).

### Corregido

- Deadlock de mutex que congelaba toda la ventana sin excepción al
  conectar con una configuración de MPD guardada: un `if let` sobre
  `state.db()` extendía la vida del `MutexGuard` a todo su cuerpo
  (extensión de temporales de Rust), que volvía a pedir el mismo lock
  en el mismo hilo. Se audita y convierte a `async` el resto de los
  comandos síncronos que tocaban la base de datos, ya que corren sobre
  el hilo principal de GTK/ventana.
- Bugs de escala encontrados contra una biblioteca MPD real (1832
  canciones): clave duplicada en la grilla de álbumes, agotamiento de
  conexiones de MPD por carátulas sin límite de concurrencia, y
  payloads de eventos de cola demasiado grandes para el WebView.
- La carátula de "sonando ahora" de MPD no se actualizaba al cambiar de
  canción sin recargar la pantalla (resolución de carátula atada a
  `onMount` en vez de reactiva al `uri`).

## [0.1.0] - 2026-08-12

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
