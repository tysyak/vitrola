#!/usr/bin/env bash
# Orquestador manual/CI de los builds empaquetados (módulo 7). No forma
# parte del loop de desarrollo (`npm run tauri dev`) y nunca se ejecuta
# automáticamente: es responsabilidad de quien corte una release.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

# Motor de contenedores: podman por defecto.
# Se puede forzar con `CONTAINER_ENGINE=docker ./packaging/build.sh` o cae
# a docker automáticamente si no hay podman instalado.
if [ -n "${CONTAINER_ENGINE:-}" ]; then
  ENGINE="$CONTAINER_ENGINE"
elif command -v podman >/dev/null 2>&1; then
  ENGINE="podman"
elif command -v docker >/dev/null 2>&1; then
  ENGINE="docker"
else
  echo "error: no se encontró 'podman' ni 'docker' en el PATH" >&2
  exit 1
fi

target="${1:-all}"

build_arch() {
  echo "==> Construyendo paquete Arch (.pkg.tar.zst) [$ENGINE]"
  "$ENGINE" build -f packaging/arch/Containerfile -t vitrola-build-arch .
  mkdir -p dist/arch
  "$ENGINE" run --rm -v "$REPO_ROOT/dist/arch:/output:Z" vitrola-build-arch
}

build_debian() {
  echo "==> Construyendo paquete Debian/Ubuntu (.deb) [$ENGINE]"
  "$ENGINE" build -f packaging/debian/Containerfile -t vitrola-build-debian .
  mkdir -p dist/debian
  "$ENGINE" run --rm -v "$REPO_ROOT/dist/debian:/output:Z" vitrola-build-debian
}

build_fedora() {
  echo "==> Construyendo paquete Fedora (.rpm) [$ENGINE]"
  "$ENGINE" build -f packaging/fedora/Containerfile -t vitrola-build-fedora .
  mkdir -p dist/fedora
  "$ENGINE" run --rm -v "$REPO_ROOT/dist/fedora:/output:Z" vitrola-build-fedora
}

build_appimage() {
  echo "==> Construyendo AppImage (.AppImage) [$ENGINE]"
  "$ENGINE" build -f packaging/appimage/Containerfile -t vitrola-build-appimage .
  mkdir -p dist/appimage
  "$ENGINE" run --rm -v "$REPO_ROOT/dist/appimage:/output:Z" vitrola-build-appimage
}

case "$target" in
  arch) build_arch ;;
  debian) build_debian ;;
  fedora) build_fedora ;;
  appimage) build_appimage ;;
  all)
    build_arch
    build_debian
    build_fedora
    ;;
  *)
    echo "uso: $0 [arch|debian|fedora|appimage|all]" >&2
    exit 1
    ;;
esac
