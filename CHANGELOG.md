# Changelog

Todos los cambios notables de este proyecto se documentan en este
archivo.

El formato está basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/),
y este proyecto sigue [Versionado Semántico](https://semver.org/lang/es/).

## [0.5.0] - 2026-12-03

Un mismo teléfono es un solo dispositivo: Vitrola lo usa por ADB cuando
lo detecta y por MTP cuando no, sin registrarlo dos veces. Corrige los
casos en que un dispositivo registrado quedaba con "no se encontró el
dispositivo" sin forma de recuperarlo.

### Añadido

- Botón **Escanear biblioteca** (en Canciones y en Dispositivos):
  vuelve a recorrer las carpetas ya importadas y la ruta base de
  descargas, sin pedir carpeta, para recoger canciones nuevas o
  cambiadas. Las carpetas importadas se recuerdan en `app_settings`.
- `Makefile` con las tareas habituales: `make dev`, `make install`
  (compila en local y lo instala con pacman), `make verify`, los
  paquetes de release y la limpieza. `make` lista todas.

### Cambiado

- Dispositivos muestra una sola lista de **teléfonos detectados**, con
  las vías disponibles (ADB/MTP), en vez de una lista MTP y otra ADB en
  las que el mismo teléfono aparecía dos veces. El registro y el
  explorador de carpetas usan ADB si está y si no MTP.
- La pestaña de cada dispositivo muestra por dónde está conectado ahora
  ("Vía ADB", "Vía MTP" o "Desconectado").
- Antes de sincronizar o escanear el teléfono, si hay ADB disponible se
  cambia a ADB aunque la conexión abierta fuera MTP.
- La salida del build del frontend pasa de `dist/` a `dist/web/`.

### Corregido

- **El mismo teléfono se registraba dos veces** al cambiar de modo USB:
  reporta un serial por MTP y otro por ADB, y la lista MTP no lo leía,
  así que nunca se lo reconocía como registrado. El segundo registro
  además pisaba el marcador de identidad del primero, que quedaba
  inalcanzable. Ahora se reconoce por ids USB y por marcador, y
  registrar un teléfono ya registrado devuelve el registro existente.
- **Un registro cuyo marcador quedó huérfano** (el teléfono traía el de
  un registro borrado) no se encontraba nunca. Ahora un marcador que no
  es de nadie cae a comparar el número de serie y se reescribe.
- Al pasar de usar el teléfono como registrado a como recién detectado
  (cada refresco de la vista), la sesión MTP se cerraba sin respetar la
  espera de re-enumeración y la reapertura fallaba con "No such
  device". Ahora además se reutiliza la conexión abierta.
- El build del frontend vaciaba `dist/`, donde también viven los
  paquetes de release.

## [0.4.0] - 2026-09-24

La sincronización con Android de 0.3.0 no funcionaba contra hardware
real, por ninguno de los dos transportes. Esta versión la arregla de
raíz: la conexión con el teléfono pasa a ser una sola y persistente, en
vez de abrirse y cerrarse en cada operación.

### Cambiado

- La conexión con el dispositivo vive en un hilo propio
  (`sync::session`) que la abre una vez y la reutiliza, siguiendo el
  mismo patrón que el cliente de MPD. Abrir y cerrar el teléfono en
  cada operación es lo que rompía el bus USB: cerrar una sesión MTP
  hace que el dispositivo se re-enumere, y abrir otra antes de que
  vuelva falla con `PTP_ERROR_IO`, ante lo cual libmtp resetea el USB y
  tumba también el ADB en curso.
- El marcador de identidad de dispositivo pasa de `.vitrola-device` a
  `vitrola-device.txt`. **Hay que volver a registrar los dispositivos
  dados de alta con versiones anteriores.**
- Los dispositivos MTP se listan a partir de los descriptores USB, sin
  abrir una sesión PTP. El nombre que se muestra ahora es el del
  descriptor ("Armor 28 Ultra") en vez del genérico de la base de datos
  de libmtp ("MT65xx/67xx (MTP + ADB mode)").

### Corregido

- **El alta de un dispositivo por MTP fallaba siempre** con un error de
  comunicación opaco, justo después de haber explorado sus carpetas sin
  problemas: Android rechaza por MTP la creación de archivos cuyo
  nombre empieza con punto, y el marcador de identidad era uno de
  ellos. Por ADB funcionaba, porque escribe directo al sistema de
  archivos.
- **Re-sincronizar una pista cuyo hash cambió fallaba por MTP**, que es
  justamente el propósito del motor delta: MTP no sobrescribe, y subir
  a una ruta existente devuelve `PTP General Error`. Ahora se borra el
  archivo anterior antes de subir. Lo mismo rompía volver a registrar
  un dispositivo.
- Listar los dispositivos MTP abría una sesión por dispositivo solo
  para leer su nombre, y la vista de Dispositivos lo hace en cada
  refresco. Esa era la causa raíz de que la segunda acción del usuario
  —cualquiera— dejara el teléfono inservible hasta desconectar el
  cable.
- `pull_file` de MTP buscaba el archivo por nombre en la raíz del
  storage, ignorando su carpeta, de modo que leer el marcador de un
  dispositivo registrado fallaba siempre y MTP nunca llegaba a
  reconocer un teléfono ya dado de alta.
- El arbitraje de transporte descartaba los errores de cada candidato y
  reportaba siempre "no se encontró el dispositivo". Ahora propaga el
  error real; en particular, un servidor `adb` del sistema ocupando la
  interfaz USB (Android Studio, Flutter o scrcpy lo levantan solos)
  tiene su propio mensaje con el comando para liberarla.

### Añadido

- Tests de integración contra un teléfono real (`#[ignore]`, como los
  que ya existían) que cubren lo que antes no se verificaba: enumerar y
  operar repetidas veces por cada transporte, subir dos veces al mismo
  destino, bajar un archivo de una subcarpeta, y el camino completo de
  alta, reconocimiento por marcador y sincronización.

## [0.3.0] - 2026-08-18

Sincronización real con Android por MTP y ADB (module 2), unificada:
un mismo teléfono se reconoce sin importar con cuál de los dos se
sincronice.

### Añadido

- Implementación real de MTP vía `libmtp` (antes stub): push/pull,
  exploración/creación de carpetas y detección de número de serie.
- Implementación real de ADB vía `adb_client` (antes stub) — Rust puro
  sobre `rusb`, sin invocar el binario `adb` como proceso externo.
- Marcador de identidad de dispositivo: un archivo oculto en la raíz de
  la carpeta sincronizada permite reconocer el mismo teléfono sea cual
  sea el transporte (MTP o ADB) disponible en cada sincronización, sin
  duplicar el historial.
- Dashboard de dispositivos con una pestaña por dispositivo registrado
  (antes, una grilla angosta apilaba todos), progreso real de
  sincronización/escaneo, y "adoptar" música que ya estaba en el
  teléfono antes de usar Vitrola (se marca como sincronizada sin
  volver a subirla).
- Perfil de conversión por dispositivo (module 3): transcodifica a
  MP3/AAC/Opus con bitrate configurable solo cuando el origen es de
  mayor calidad que el perfil — nunca sube la calidad de una pista.
- Botón para desregistrar un dispositivo, con confirmación.

### Corregido

- Colgado real de sincronización MTP a mitad de un lote (confirmado
  con `gdb`): `update_storage` se pedía de nuevo en cada archivo en
  vez de una sola vez al abrir el dispositivo.
- Un tag de artista mal formado con un salto de línea embebido rompía
  el protocolo de ADB a mitad de un push; el saneador de rutas
  (`path_router::sanitize`) ahora descarta también caracteres de
  control, no solo `/ \ : * ? " < > |`.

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
