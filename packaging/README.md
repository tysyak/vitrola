# Empaquetado reproducible (módulo 7)

Genera los instalables de Vitrola (`.deb`, `.rpm`, `.pkg.tar.zst` y, aparte,
`.AppImage`) dentro de contenedores aislados, sin tocar herramientas del
sistema del desarrollador. No forma parte del loop de desarrollo normal
(`npm run tauri dev`): es responsabilidad de quien corte una release.

Funciona con **Podman** (el motor recomendado en este proyecto) o con
**Docker**, indistintamente.

## Requisitos previos

- Podman o Docker instalado.
  - Podman: no requiere `sudo`, corre rootless por defecto.
  - Docker: en la mayoría de distros necesitas `sudo` o que tu usuario esté
    en el grupo `docker` (`sudo usermod -aG docker $USER`, luego reiniciar
    sesión).
- Espacio en disco libre: cada imagen intermedia pesa ~5-6 GB (toolchain +
  dependencias del sistema + Rust compilado en modo release). Ten al menos
  20 GB libres para los tres targets.
- Estar parado en la raíz del repo (o dejar que el script se mueva ahí
  solo, ya lo hace).

## Uso rápido (el script)

```bash
./packaging/build.sh arch       # solo el paquete de Arch
./packaging/build.sh debian     # solo el .deb
./packaging/build.sh fedora     # solo el .rpm
./packaging/build.sh appimage   # solo el .AppImage (no entra en "all")
./packaging/build.sh all        # arch + debian + fedora (por defecto si no pasas target)
```

`appimage` queda fuera de `all` a propósito: es un target aparte que se pide
explícitamente cuando hace falta.

El script:

1. Detecta automáticamente si tienes `podman` o `docker` en el `PATH`
   (prioriza `podman`).
2. Construye la imagen de esa distro (`<engine> build -f packaging/<distro>/Containerfile -t vitrola-build-<distro> .`).
3. Corre un contenedor de esa imagen montando `dist/<distro>/` como
   `/output` dentro del contenedor; el `CMD` de cada `Containerfile` copia
   ahí el paquete recién construido.

Resultado final:

```
dist/
├── arch/      vitrola-0.1.0-1-x86_64.pkg.tar.zst (+ vitrola-debug-...)
├── debian/    vitrola_0.1.0_amd64.deb
├── fedora/    vitrola-0.1.0-1.x86_64.rpm
└── appimage/  vitrola_0.1.0_amd64.AppImage
```

### Forzar el motor de contenedores

Si tienes ambos instalados y quieres forzar uno en particular:

```bash
CONTAINER_ENGINE=docker ./packaging/build.sh all
CONTAINER_ENGINE=podman ./packaging/build.sh all
```

## Paso a paso manual — Podman

Si prefieres no usar el script (por ejemplo para depurar un build que
falló), estos son los comandos equivalentes. Ejemplo con Debian; para
Fedora/Arch cambia `debian` por `fedora`/`arch` en las rutas y nombres.

```bash
# 1. Párate en la raíz del repo
cd /ruta/a/vitrola

# 2. Construye la imagen (compila el binario + empaqueta el bundle DENTRO
#    de la imagen; puede tardar varios minutos la primera vez)
podman build -f packaging/debian/Containerfile -t vitrola-build-debian .

# 3. Crea el directorio de salida en el host
mkdir -p dist/debian

# 4. Corre un contenedor de esa imagen, montando dist/debian como /output.
#    El CMD del Containerfile copia el .deb ahí y el contenedor termina.
podman run --rm -v "$(pwd)/dist/debian:/output:Z" vitrola-build-debian

# 5. Verifica el resultado
ls -la dist/debian/
```

Notas:
- El sufijo `:Z` en el `-v` le pide a Podman relabelear el directorio para
  SELinux; en sistemas sin SELinux es un no-op inofensivo.
- Como Podman rootless remapea UIDs, si alguna vez necesitas borrar a mano
  archivos que quedaron con un owner "raro" dentro de un volumen montado,
  usa `podman unshare rm -rf <ruta>` en vez de `rm -rf` directo — actúas
  dentro del mismo namespace de usuario que usan los contenedores.

## Paso a paso manual — Docker

Los mismos cinco pasos, solo cambiando el binario (y probablemente
anteponiendo `sudo` según cómo tengas configurado Docker):

```bash
cd /ruta/a/vitrola

docker build -f packaging/debian/Containerfile -t vitrola-build-debian .

mkdir -p dist/debian

docker run --rm -v "$(pwd)/dist/debian:/output:Z" vitrola-build-debian

ls -la dist/debian/
```

Diferencias a tener en cuenta con Docker:
- Necesitas permisos de root (`sudo docker ...`) salvo que tu usuario esté
  en el grupo `docker`.
- El daemon de Docker corre como root real (no rootless como Podman por
  defecto), así que los archivos que aparezcan en `dist/<distro>/` van a
  quedar con el dueño de tu usuario normal igual, porque el `CMD` de cada
  imagen corre `cp` como root *dentro* del contenedor hacia un volumen
  bind-mount — Docker resuelve esto sin el remapeo de UIDs que tiene
  Podman rootless, así que no debería requerir pasos extra de limpieza de
  permisos.

## Qué hace cada `Containerfile`

| Distro   | Base                   | Paquete generado | Cómo compila                                 |
|----------|------------------------|------------------|-----------------------------------------------|
| Debian   | `ubuntu:22.04`         | `.deb`           | `npm run tauri build -- --bundles deb`         |
| Fedora   | `fedora:latest`        | `.rpm`           | `npm run tauri build -- --bundles rpm`         |
| Arch     | `archlinux:base-devel` | `.pkg.tar.zst`   | `makepkg -s` (usa `packaging/arch/PKGBUILD`)   |
| AppImage | `ubuntu:22.04`         | `.AppImage`      | `npm run tauri build -- --bundles appimage`    |

`AppImage` usa la misma base que Debian (Ubuntu 22.04) por la misma razón:
cuanto más vieja la glibc del sistema de build, más compatible es el
resultado hacia adelante en distros ajenas — que es justamente el punto de
un AppImage (correr en cualquier lado sin instalar nada).

Todos comparten el mismo mecanismo de salida: el paquete queda dentro de
la imagen al terminar el `build`, y el `CMD` (que corre al hacer `run`)
lo copia a `/output`, que es donde `build.sh` (o tus comandos manuales)
montan `dist/<distro>/` del host.

## Limpieza de artefactos

El directorio de compilación de Rust es, por lejos, lo que más ocupa: un
checkout con desarrollo activo llega sin esfuerzo a más de 20 GB, casi
todo en `src-tauri/target/debug` (las dependencias compiladas y el caché
de compilación incremental). Nada de eso está versionado.

```bash
npm run clean       # caché incremental de cargo + paquetes de versiones anteriores
npm run clean:all   # además, cargo clean completo y la salida de Vite
```

La diferencia entre los dos es cuánto tarda la siguiente compilación. El
caché incremental solo acelera recompilaciones parciales y se regenera
solo, así que borrarlo es casi gratis. `cargo clean` en cambio borra
también las dependencias compiladas, y la próxima compilación rehace el
árbol entero (tauri, webkit, symphonia...): varios minutos.

Dos cosas que ninguno de los dos toca a propósito:

- **Los paquetes de la versión actual** (la de `package.json`). Son el
  resultado de una release ya cortada y reconstruirlos lleva media hora;
  solo se borran los de versiones anteriores.
- **`dist/windows`**. Los instaladores `.exe`/`.msi` que hay ahí no
  tienen receta de build en este repo —no se generan con
  `packaging/build.sh`, que solo cubre Linux— así que borrarlos sería
  irreversible desde acá.

Las imágenes intermedias de los contenedores viven en el almacenamiento
de Podman/Docker, no en el repo, y se limpian aparte:

```bash
podman image prune -f          # capas huérfanas
podman rmi vitrola-build-arch vitrola-build-debian \
           vitrola-build-fedora vitrola-build-appimage
```

## Solución de problemas

- **"no space left on device" / el build tarda muchísimo copiando
  archivos**: revisa que exista `.containerignore` en la raíz del repo —
  sin él, `COPY . .` copia `target/` y `node_modules/` del host al
  contexto de build, que pueden pesar decenas de GB.
- **Error de linkeo con símbolos de `sqlite3` (solo en Arch)**: el
  `PKGBUILD` ya tiene `options=('!buildflags')` para evitar que los
  `CFLAGS`/`LDFLAGS` de hardening de `makepkg` rompan el link estático de
  `libsqlite3-sys` (feature `bundled`). Si lo tocas, no lo quites.
- **`cp: Permission denied` al extraer el paquete de Arch**: el
  `Containerfile` de Arch vuelve a `USER root` antes del `CMD` final
  porque `makepkg` corre como el usuario `builder`, que no puede escribir
  en el bind-mount de `/output`. Si agregas pasos nuevos después de
  `makepkg`, recuerda mantener ese `USER root`.
