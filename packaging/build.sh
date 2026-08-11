#!/usr/bin/env bash
# Orquestador manual/CI de los builds empaquetados (módulo 7). No forma
# parte del loop de desarrollo (`npm run tauri dev`) y nunca se ejecuta
# automáticamente: es responsabilidad de quien corte una release.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

target="${1:-all}"

build_arch() {
  echo "==> Construyendo paquete Arch (.pkg.tar.zst)"
  podman build -f packaging/arch/Containerfile -t furina-build-arch .
  mkdir -p dist/arch
  podman run --rm -v "$REPO_ROOT/dist/arch:/build/packaging/arch:Z" furina-build-arch
}

build_debian() {
  echo "==> Construyendo paquete Debian/Ubuntu (.deb)"
  podman build -f packaging/debian/Containerfile -t furina-build-debian .
  mkdir -p dist/debian
  podman run --rm -v "$REPO_ROOT/dist/debian:/build/src-tauri/target/release/bundle/deb:Z" furina-build-debian
}

build_fedora() {
  echo "==> Construyendo paquete Fedora (.rpm)"
  podman build -f packaging/fedora/Containerfile -t furina-build-fedora .
  mkdir -p dist/fedora
  podman run --rm -v "$REPO_ROOT/dist/fedora:/build/src-tauri/target/release/bundle/rpm:Z" furina-build-fedora
}

case "$target" in
  arch) build_arch ;;
  debian) build_debian ;;
  fedora) build_fedora ;;
  all)
    build_arch
    build_debian
    build_fedora
    ;;
  *)
    echo "uso: $0 [arch|debian|fedora|all]" >&2
    exit 1
    ;;
esac
