APP_ID := eu.wzium.Whiskers
APP_NAME := Whiskers
GNOME_EXT_UUID := whiskers-helper@wzium.eu

PREFIX ?= /usr/local
DESTDIR ?=
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share

CARGO ?= cargo
CARGO_TARGET_DIR ?= target
CARGO_FLAGS ?= --release --workspace
TARGET_BIN_DIR := $(CARGO_TARGET_DIR)/release

.PHONY: all build test check install install-files install-user uninstall uninstall-user install-gnome-extension clean help

all: build

build:
	CARGO_TARGET_DIR="$(CARGO_TARGET_DIR)" $(CARGO) build $(CARGO_FLAGS)

test: check

check:
	CARGO_TARGET_DIR="$(CARGO_TARGET_DIR)" $(CARGO) test --workspace

install: build install-files

install-files:
	@test -x "$(TARGET_BIN_DIR)/whiskers-pet" || { echo "Error: $(TARGET_BIN_DIR)/whiskers-pet not found. Run 'make build' first." >&2; exit 1; }
	@test -x "$(TARGET_BIN_DIR)/whiskers-ui" || { echo "Error: $(TARGET_BIN_DIR)/whiskers-ui not found. Run 'make build' first." >&2; exit 1; }
	install -Dm755 "$(TARGET_BIN_DIR)/whiskers-pet" "$(DESTDIR)$(BINDIR)/whiskers-pet"
	install -Dm755 "$(TARGET_BIN_DIR)/whiskers-ui" "$(DESTDIR)$(BINDIR)/whiskers-ui"
	install -dm755 "$(DESTDIR)$(DATADIR)/applications"
	@if [ "$(BINDIR)" = "/usr/bin" ]; then \
		install -m644 "packaging/linux/$(APP_ID).desktop" "$(DESTDIR)$(DATADIR)/applications/$(APP_ID).desktop"; \
		install -m644 "packaging/linux/$(APP_ID).Pet.desktop" "$(DESTDIR)$(DATADIR)/applications/$(APP_ID).Pet.desktop"; \
	else \
		sed -e "s|^Exec=whiskers-pet$$|Exec=$(BINDIR)/whiskers-pet|" -e "s|^Exec=whiskers-ui$$|Exec=$(BINDIR)/whiskers-ui|" "packaging/linux/$(APP_ID).desktop" > "$(DESTDIR)$(DATADIR)/applications/$(APP_ID).desktop"; \
		sed "s|^Exec=whiskers-pet$$|Exec=$(BINDIR)/whiskers-pet|" "packaging/linux/$(APP_ID).Pet.desktop" > "$(DESTDIR)$(DATADIR)/applications/$(APP_ID).Pet.desktop"; \
		chmod 644 "$(DESTDIR)$(DATADIR)/applications/$(APP_ID).desktop" "$(DESTDIR)$(DATADIR)/applications/$(APP_ID).Pet.desktop"; \
	fi
	install -Dm644 "assets/icons/hicolor/scalable/apps/$(APP_ID).svg" \
		"$(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/$(APP_ID).svg"
	install -Dm644 "assets/icons/hicolor/symbolic/apps/$(APP_ID)-symbolic.svg" \
		"$(DESTDIR)$(DATADIR)/icons/hicolor/symbolic/apps/$(APP_ID)-symbolic.svg"
	rm -rf "$(DESTDIR)$(DATADIR)/$(APP_NAME)/assets/characters" "$(DESTDIR)$(DATADIR)/$(APP_NAME)/assets/sounds" "$(DESTDIR)$(DATADIR)/$(APP_NAME)/assets/icons"
	install -dm755 "$(DESTDIR)$(DATADIR)/$(APP_NAME)/assets"
	cp -r assets/characters "$(DESTDIR)$(DATADIR)/$(APP_NAME)/assets/"
	cp -r assets/sounds "$(DESTDIR)$(DATADIR)/$(APP_NAME)/assets/"
	cp -r assets/icons "$(DESTDIR)$(DATADIR)/$(APP_NAME)/assets/"
	install -dm755 "$(DESTDIR)$(DATADIR)/$(APP_NAME)/gnome-extension"
	install -m644 gnome-extension/metadata.json gnome-extension/*.js \
		"$(DESTDIR)$(DATADIR)/$(APP_NAME)/gnome-extension/"
	@if [ -z "$(DESTDIR)" ]; then \
		if command -v gtk-update-icon-cache >/dev/null 2>&1; then \
			gtk-update-icon-cache -f -t "$(DATADIR)/icons/hicolor" || true; \
		fi; \
		if command -v update-desktop-database >/dev/null 2>&1; then \
			update-desktop-database "$(DATADIR)/applications" || true; \
		fi; \
	fi
	@echo "Installed $(APP_NAME) to $(DESTDIR)$(PREFIX)"

install-user:
	$(MAKE) install PREFIX="$(HOME)/.local"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/whiskers-pet" \
		"$(DESTDIR)$(BINDIR)/whiskers-ui" \
		"$(DESTDIR)$(DATADIR)/applications/$(APP_ID).desktop" \
		"$(DESTDIR)$(DATADIR)/applications/$(APP_ID).Pet.desktop" \
		"$(DESTDIR)$(DATADIR)/icons/hicolor/scalable/apps/$(APP_ID).svg" \
		"$(DESTDIR)$(DATADIR)/icons/hicolor/symbolic/apps/$(APP_ID)-symbolic.svg"
	rm -rf "$(DESTDIR)$(DATADIR)/$(APP_NAME)"
	@if [ -z "$(DESTDIR)" ]; then \
		if command -v gtk-update-icon-cache >/dev/null 2>&1; then \
			gtk-update-icon-cache -f -t "$(DATADIR)/icons/hicolor" || true; \
		fi; \
		if command -v update-desktop-database >/dev/null 2>&1; then \
			update-desktop-database "$(DATADIR)/applications" || true; \
		fi; \
	fi
	@echo "Uninstalled $(APP_NAME) from $(DESTDIR)$(PREFIX)"

uninstall-user:
	$(MAKE) uninstall PREFIX="$(HOME)/.local"

install-gnome-extension:
	./gnome-extension/install.sh

clean:
	$(CARGO) clean

help:
	@echo "Whiskers build & install targets:"
	@echo "  make build                   Build release binaries (whiskers-pet, whiskers-ui)"
	@echo "  make check                   Run workspace unit tests"
	@echo "  make install [PREFIX=...]    Build and install binaries, .desktop, icons, and assets (default PREFIX=/usr/local)"
	@echo "  make install-user            Build and install for current user (PREFIX=~/.local)"
	@echo "  make uninstall [PREFIX=...]  Remove installed files"
	@echo "  make uninstall-user          Remove user installation from ~/.local"
	@echo "  make install-gnome-extension Install & enable GNOME Wayland helper extension"
	@echo "  make clean                   Clean Cargo build artifacts"
