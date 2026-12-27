<p align="center">
  <img src="assets/icons/hicolor/scalable/apps/eu.wzium.Whiskers.svg" width="128" height="128" alt="Whiskers icon" />
</p>

<h1 align="center">Whiskers</h1>

<p align="center">
  Lightweight, cross-platform desktop pet built in <strong>Rust</strong> with a <strong>GTK4 + Libadwaita</strong> companion control panel.
</p>

> [!WARNING]
> **Alpha Release:** This application is currently in the early alpha stage of development. Features may be incomplete, unstable, or subject to breaking changes.

## Platform Support

| Platform | Backend |
|---|---|
| **Linux (Wayland: KDE, Hyprland, Sway, Niri, COSMIC)** | `smithay-client-toolkit` (`wlr-layer-shell` `Layer::Overlay` + `wl_shm` + `wl_region`) |
| **Linux (GNOME Wayland)** | `smithay-client-toolkit` (`xdg_toplevel`) + companion GNOME Shell extension `gnome-extension/` over D-Bus (`zbus`) — zero XWayland |
| **Linux (X11)** | `x11rb` (32-bit ARGB visual + `XShape` click-through + EWMH active window/fullscreen) |
| **Windows** | Win32 API via `windows` crate (`WS_EX_TOPMOST \| WS_EX_TOOLWINDOW \| WS_EX_LAYERED` + `UpdateLayeredWindow`) |

## Quick Start

### 1. Build & Run

```bash
cargo build --release --workspace
./target/release/whiskers-pet
```

To open the Libadwaita panel (also accessible from the system tray or right-clicking the catboy):

```bash
./target/release/whiskers-ui
```

### 2. GNOME Wayland Helper Extension

On GNOME Wayland (GNOME Shell 46–51), install the companion Window Helper extension for native positioning, always-on-top, sticky workspaces, fullscreen auto-hide, and window perching:

```bash
./gnome-extension/install.sh
```

*(You can also install/enable it directly from the Settings tab inside `whiskers-ui`. First-time installation on GNOME Wayland requires logging out and back in once so GNOME Shell discovers the extension.)*

### 3. Install (Linux)

Build and install the binaries (`whiskers-pet`, `whiskers-ui`), `.desktop` launcher, icons, and character assets via `make`:

```bash
# Install for the current user (~/.local)
make install-user

# Or install system-wide (/usr/local by default; override with PREFIX=/usr)
sudo make install
```

To uninstall: `make uninstall-user` (or `sudo make uninstall`).

### 4. Arch Linux (`PKGBUILD`)

To build and install a native Arch Linux package directly from the local project tree:

```bash
cd packaging/arch
makepkg -si
```

## Custom Character & Skin Packs

Drop a folder containing `character.toml` (plus horizontal PNG sprite-sheets and optional `skins/<skin-id>/manifest.toml` or `sounds/*.ogg|wav`) into:

- `~/.local/share/whiskers/characters/<character-id>/` (Linux)
- `%APPDATA%\wzium\Whiskers\data\characters\<character-id>\` (Windows)

See [assets/characters/catboy/character.toml](assets/characters/catboy/character.toml) and [assets/characters/catboy/skins/default/manifest.toml](assets/characters/catboy/skins/default/manifest.toml) for examples.

## License

Whiskers is licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
