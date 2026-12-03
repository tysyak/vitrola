# Atajos de desarrollo de Vitrola. `make` (o `make help`) lista las tareas.
#
# Las tareas de instalación pasan siempre por pacman: la app se instala
# como paquete (`vitrola`), y copiar el binario a /usr/bin a mano dejaría
# a pacman con archivos que no sabe que cambiaron.

VERSION := $(shell sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)
PKGREL  := $(shell sed -n 's/^pkgrel=//p' packaging/arch/PKGBUILD)
ARCH_PKG := dist/arch/vitrola-$(VERSION)-$(PKGREL)-x86_64.pkg.tar.zst

# makepkg deja por defecto src/, pkg/ y el paquete junto al PKGBUILD (que
# está versionado); se redirigen a carpetas ya ignoradas por git.
MAKEPKG_ENV := BUILDDIR=$(CURDIR)/src-tauri/target/makepkg PKGDEST=$(CURDIR)/dist/arch

.DEFAULT_GOAL := help
.PHONY: help deps dev build web check lint test verify \
        install install-container uninstall \
        package-arch package-deb package-rpm package-appimage package-all \
        clean clean-all

help: ## Muestra esta ayuda
	@echo "Vitrola $(VERSION) — tareas disponibles:"
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-18s\033[0m %s\n", $$1, $$2}'

node_modules: package.json package-lock.json
	npm ci
	@touch node_modules

deps: node_modules ## Instala las dependencias de npm (solo si cambiaron)

# --- Desarrollo ---------------------------------------------------------

dev: node_modules ## Abre la app en modo desarrollo (hot-reload)
	npm run tauri dev

build: node_modules ## Compila el binario release en src-tauri/target/release/vitrola
	npm run tauri build -- --no-bundle

check: node_modules ## Revisa tipos del frontend (svelte-check + tsc)
	npm run check

lint: ## Linter de Rust (cargo clippy)
	cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets

test: ## Pruebas de Rust (las de hardware real quedan ignoradas)
	cargo test --manifest-path src-tauri/Cargo.toml

web: node_modules ## Compila el frontend con Vite (dist/web): detecta errores que svelte-check deja pasar
	npm run build

verify: check web lint test ## check + web + lint + test, antes de hacer commit

# --- Instalación (Arch) -------------------------------------------------

install: ## Compila en local y lo instala con pacman (rápido, reusa la compilación)
	cd packaging/arch && $(MAKEPKG_ENV) makepkg -fsi

install-container: package-arch ## Construye el paquete en contenedor (reproducible, lento) e instala
	sudo pacman -U $(ARCH_PKG)

uninstall: ## Desinstala la app (no toca tu biblioteca ni la base de datos)
	sudo pacman -R vitrola

# --- Paquetes de release (contenedores, ver packaging/README.md) --------

package-arch: ## Paquete .pkg.tar.zst en dist/arch
	./packaging/build.sh arch

package-deb: ## Paquete .deb en dist/debian
	./packaging/build.sh debian

package-rpm: ## Paquete .rpm en dist/fedora
	./packaging/build.sh fedora

package-appimage: ## AppImage en dist/appimage
	./packaging/build.sh appimage

package-all: ## Arch + Debian + Fedora
	./packaging/build.sh all

# --- Limpieza -----------------------------------------------------------

clean: ## Borra el caché incremental y paquetes de versiones anteriores
	npm run clean
	rm -rf src-tauri/target/makepkg

clean-all: clean ## Lo anterior + cargo clean completo, salida de Vite (dist/web) y node_modules
	npm run clean:all
	rm -rf node_modules
