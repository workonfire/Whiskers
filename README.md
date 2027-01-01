<p align="center">
  <img src="assets/icons/hicolor/scalable/apps/eu.wzium.Whiskers.svg" width="128" height="128" alt="Whiskers icon" />
</p>

<h1 align="center">Whiskers</h1>

<p align="center">
  Lightweight, cross-platform desktop pet built in <strong>Rust</strong> with a <strong>GTK4 + Libadwaita</strong> companion control panel.
</p>

## Characters

| Catboy | Kitten | Arch | Gentoo | Fedora | Debian | Linux Mint |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| <img src="assets/previews/catboy.svg" width="120" height="120" alt="Catboy" /> | <img src="assets/previews/kitten.svg" width="120" height="120" alt="Kitten" /> | <img src="assets/previews/arch.svg" width="120" height="120" alt="Arch" /> | <img src="assets/previews/gentoo.svg" width="120" height="120" alt="Gentoo" /> | <img src="assets/previews/fedora.svg" width="120" height="120" alt="Fedora" /> | <img src="assets/previews/debian.svg" width="120" height="120" alt="Debian" /> | <img src="assets/previews/mint.svg" width="120" height="120" alt="Linux Mint" /> |
| `catboy` · *Cats* | `kitten` · *Cats* | `arch` · *Linux Distros* | `gentoo` · *Linux Distros* | `fedora` · *Linux Distros* | `debian` · *Linux Distros* | `mint` · *Linux Distros* |
| Classic care & wardrobe | Classic care & wardrobe | Virtual `pacman` care & 4 mini-games | Virtual Portage care & 4 mini-games | Virtual DNF5 & SELinux care & 4 mini-games | Virtual APT & LTS care & 4 mini-games | Virtual Mint & Timeshift care & 4 mini-games |

## Playing

| Action | How to do it |
|---|---|
| **Pet (head rub)** | Move your cursor back and forth over the pet's head. |
| **Pick up & toss** | Left-click and drag the pet anywhere on the screen; release with momentum to toss them. |
| **Perch on windows** | Gently drop the pet near the top edge of a window (or enable *Sit on windows* in Settings). |
| **Quick Menu** | Right-click the pet for live needs, Fish Coins, quick care, toys, Pomodoro, and panel shortcuts. |

- **Tamagotchi Needs:** Up to 4 needs per character (e.g. *Hunger*, *Energy*, *Mood*, *Hygiene*, or distro-themed stats) that slowly tick down over time and stop at safe floors so your pet never dies.
- **Desktop Toys:** **Laser Pointer**, physics-driven **Yarn Ball**, and a cozy **Cardboard Box** — available from the Quick Menu, tray, or Care tab.
- **Pomodoro Focus Mode:** Start work/break timers from the Quick Menu or the **Focus** tab; need decay slows to **50%** during work sessions and a bell rings at break time.
- **Fish Coins & Wardrobe Shop:** Earn **Fish Coins** (shared wallet, starting at **50**) to unlock outfits, accessories, and color remaps across **Common**, **Rare**, **Epic**, **Rainbow**, and **Shiny** tiers.

<details>
<summary><strong>Fish Coin rewards</strong></summary>

| Activity | Fish Coins | Notes |
|---|---|---|
| **Head rub on desktop** | `+3` | 20 s reward cooldown |
| **Pet action** (menu / panel) | `+3` | 15 s reward cooldown |
| **Feeding & Grooming** (or distro quick commands) | `+4` – `+5` | 60 s group cooldown; granted when the relevant need is below `85%` |
| **Mini-games** (Linux distro characters) | `+3` – `+16` | Scales with score; also refills character needs |
| **Pomodoro work session** | `1 / min` (+`10` bonus if `≥ 25 min`) | e.g. a 25-minute focus session awards **35 Fish Coins** |

</details>

## Linux Distro Characters

Alongside **Catboy** and **Kitten**, Whiskers includes five Linux distro characters — **Arch**, **Gentoo**, **Fedora**, **Debian**, and **Linux Mint** — each with themed needs, animations, sound effects, virtual quick commands, a toggleable recharge mode, and **4 built-in mini-games**, plus all standard desktop toys and interactions.

> [!NOTE]
> All Linux distro commands and mini-games are **100% virtual and sandboxed** — Whiskers never runs real package manager or shell commands on your machine.

<details>
<summary><strong>Arch</strong> — virtual <code>pacman</code> care &amp; 4 mini-games</summary>

- **Needs:** *Freshness (Packages)*, *Mirrors*, *Pacman Cache*, *Uptime & Zen*.
- **Quick Commands & Care:** `pacman -Syu`, `yay -Sua`, `paccache -rk2`, *Refresh Mirrors*, *Pet (btw)*, and toggleable **Read Arch Wiki** (`reading_wiki` animation).
- **Mini-games:**
  1. **Reflector** *(timing bar)* — lock low-latency mirrors.
  2. **Cache Sweep** *(whack targets)* — clear old `.pkg.tar.zst` archives and orphans while avoiding `vmlinuz-linux` and `pacman.db`.
  3. **Catch Packages** *(arcade drop)* — catch Arch packages (`linux-zen`, `pacman`, `hyprland`, `neovim`, …) and dodge `db.lck!`, `-Sy trap`, and broken deps.
  4. **Arch Terminal Sprint** *(quiz)* — 20 real-world Arch command prompts (`pacman -Syu`, `pacman -Rns`, `makepkg -si`, `mkinitcpio -P`, …).

</details>

<details>
<summary><strong>Gentoo</strong> — virtual Portage care &amp; 4 mini-games</summary>

- **Needs:** *@world Freshness*, *CPU Thermals*, *USE Flags*, *Compile Zen*.
- **Quick Commands & Care:** `emerge @world`, `emerge --sync`, *Tune USE Flags*, `emerge --depclean`, *Pet Gentoo*, and toggleable **Cool CPU** (`cooling` animation).
- **Mini-games:**
  1. **CFLAGS Tuning** *(timing bar)* — dial in compiler flags (`-O2 -pipe`, `-march=native`, `-flto=auto`, `MAKEOPTS=-j16`).
  2. **Depclean Sweep** *(whack targets)* — clear masked ebuilds and slot conflicts without touching `stage3` or `make.conf`.
  3. **Catch Ebuilds** *(arcade drop)* — catch Gentoo packages (`portage`, `gcc`, `llvm`, `openrc`, `ccache`, …) while dodging `99°C CPU`, `OOM kill`, and `6h build`.
  4. **Gentoo Terminal Sprint** *(quiz)* — 20 Portage/OpenRC prompts (`emerge -auDN @world`, `dispatch-conf`, `eselect profile list`, `revdep-rebuild`, …).

</details>

<details>
<summary><strong>Fedora</strong> — virtual DNF5 &amp; SELinux care &amp; 4 mini-games</summary>

- **Needs:** *DNF5 Freshness*, *SELinux Shield*, *Flatpak & Copr*, *Workstation Zen*.
- **Quick Commands & Care:** `dnf upgrade`, `flatpak update`, `restorecon -Rv`, `dnf autoremove`, *Pet Fedora*, and toggleable **Enforcing Mode** (`shielding` animation).
- **Mini-games:**
  1. **SELinux Policy** *(timing bar)* — lock Enforcing rules (`setenforce 1`, `restorecon -Rv`, `semanage fcontext`, `audit2allow`).
  2. **RPM Sweep** *(whack targets)* — clear old `.rpm` cache and unused runtimes without touching `kernel-core` or `dnf5.conf`.
  3. **Catch RPMs** *(arcade drop)* — catch Fedora packages (`dnf5`, `kernel`, `selinux`, `flatpak`, `podman`, `rpm-ostree`, …) while dodging `AVC deny!`, `GPG fail`, and `dep loop`.
  4. **Fedora Terminal Sprint** *(quiz)* — 20 Fedora/DNF5/SELinux prompts (`sudo dnf upgrade`, `dnf provides`, `sudo dnf copr enable`, `rpm-ostree status`, `podman ps`, …).

</details>

<details>
<summary><strong>Debian</strong> — virtual APT &amp; LTS care &amp; 4 mini-games</summary>

- **Needs:** *APT Packages*, *Rock-Solid Uptime*, *DFSG & APT Cache*, *Debian Zen*.
- **Quick Commands & Care:** `apt upgrade`, *Backports*, `dpkg --configure`, `apt autoremove`, *Pet Debian*, and toggleable **LTS Zen Mode** (`stabilizing` animation).
- **Mini-games:**
  1. **Sources & Backports** *(timing bar)* — sync Stable & Backports (`deb.debian.org`, `security.debian.org`, `stable-backports`, `dpkg --audit`).
  2. **APT Cache Sweep** *(whack targets)* — clear old `.deb` archives and orphan libraries without touching `sources.list` or `dpkg/status`.
  3. **Catch .deb Packages** *(arcade drop)* — catch Debian packages (`apt`, `dpkg`, `openssh`, `backports`, `firefox-esr`, …) while dodging `dpkg lock!`, `FrankenDeb`, and `sid break`.
  4. **Debian Terminal Sprint** *(quiz)* — 20 Debian/APT/dpkg prompts (`sudo apt update`, `sudo apt full-upgrade`, `sudo dpkg --configure -a`, `vrms`, `apt-cache policy`, …).

</details>

<details>
<summary><strong>Linux Mint</strong> — virtual Mint &amp; Timeshift care &amp; 4 mini-games</summary>

- **Needs:** *Update Manager*, *Timeshift Snapshots*, *Cinnamon & Spices*, *Mint Zen*.
- **Quick Commands & Care:** `mintupdate`, `Timeshift`, *Cinnamon Spices*, `apt autoremove`, *Pet Linux Mint*, and toggleable **Mint Tea Break** (`brewing` animation).
- **Mini-games:**
  1. **Timeshift Snapshot** *(timing bar)* — lock clean snapshots (`RSYNC /`, `BTRFS @`, `@home snap`, `GRUB verify`).
  2. **No-Snap Sweep** *(whack targets)* — clear stray `snapd!`, old kernels, and APT cache without touching `timeshift` or `cinnamon`.
  3. **Catch Mint Packages** *(arcade drop)* — catch Linux Mint packages (`cinnamon`, `nemo`, `mintupdate`, `timeshift`, `flatpak`, `warpinator`, …) while dodging `snapd!`, `broken ppa`, and `dpkg lock!`.
  4. **Linux Mint Terminal Sprint** *(quiz)* — 20 Mint/Cinnamon/Timeshift/APT prompts (`sudo timeshift --create`, `mintupdate`, `cinnamon --replace`, `inxi -Fxz`, `flatpak install flathub`, …).

</details>

## Platform Support

| Platform / Compositor | Backend & Desktop Integration | Supported Features |
|---|---|---|
| **KDE Plasma (Wayland)** | `wlr-layer-shell` + KWin D-Bus scripting bridge (`org.kde.KWin`) | Window perching, fullscreen auto-hide, global cursor & laser |
| **Hyprland** | `wlr-layer-shell` + native Unix IPC (`.socket.sock` / `.socket2.sock`) | Window perching, fullscreen auto-hide, global cursor & laser |
| **Niri** | `wlr-layer-shell` + native JSON IPC (`$NIRI_SOCKET` `EventStream`) | Window perching (floating / viewport tiles), fullscreen & Overview auto-hide |
| **Sway / Scroll** | `wlr-layer-shell` + native binary IPC (`$SWAYSOCK`) | Window perching, per-monitor & global fullscreen auto-hide |
| **COSMIC, River, Labwc, Wayfire, wlroots** | `wlr-layer-shell` + `zwlr_foreign_toplevel_management_v1` fallback | Overlay, click-through & per-monitor fullscreen auto-hide |
| **GNOME Wayland** | `xdg_toplevel` + companion GNOME Shell extension `gnome-extension/` over D-Bus (`zbus`) — zero XWayland | Window perching (compositor-anchored), fullscreen auto-hide, global cursor & laser |
| **Linux (X11)** | `x11rb` (32-bit ARGB visual + `XShape` click-through + EWMH) | Window perching, fullscreen auto-hide, global cursor & laser |
| **Windows** | Win32 API via `windows` crate (`WS_EX_TOPMOST \| WS_EX_TOOLWINDOW \| WS_EX_LAYERED` + `UpdateLayeredWindow`) | Window perching, fullscreen auto-hide, global cursor & laser |

You can inspect the active compositor bridge and its detected capabilities at any time under **Settings → System → Desktop integration** in `whiskers-ui`.

<details>
<summary><strong>Wayland Window Manager Tips (Hyprland, Niri, Sway &amp; Flatpak)</strong></summary>

- **Hyprland `layerrule`:** If your Hyprland config applies global blur, drop shadows, or fade/slide animations to layer surfaces, disable them for Whiskers' layer namespaces (`whiskers-pet` and `whiskers-laser`):
  ```conf
  # Hyprland 0.45+ (check your Hyprland version syntax if using older `layerrule = noanim, ...`)
  layerrule = noanim, ^(whiskers-pet|whiskers-laser)$
  layerrule = noblur, ^(whiskers-pet|whiskers-laser)$
  layerrule = noshadow, ^(whiskers-pet|whiskers-laser)$
  ```
- **Niri & Sway global cursor:** Niri and Sway intentionally do not expose global cursor coordinates over IPC, so gaze tracking and laser pointer only react over the pet's surface (window perching, fullscreen auto-hide, and Niri Overview auto-hide work automatically).
- **Flatpak IPC socket access:** The bundled Flatpak manifest grants `--filesystem=xdg-run/hypr` (Hyprland) and `--socket=wayland` (universal `zwlr_foreign_toplevel_management_v1` fullscreen detection). Because Niri (`$NIRI_SOCKET`) and Sway (`$SWAYSOCK`) place dynamically named sockets directly in `$XDG_RUNTIME_DIR`, enable full IPC perching inside Flatpak with:
  ```bash
  flatpak override --user --filesystem=xdg-run eu.wzium.Whiskers
  ```

</details>

## Building & Installing

**Prerequisites:** [Rust](https://rustup.rs/) `1.85+` (Edition 2024), plus **GTK 4**, **Libadwaita ≥ 1.5**, and **`pkg-config`** for `whiskers-ui` (`whiskers-pet` itself has no GTK dependency).

<details>
<summary><strong>Linux — Build &amp; Run from Source</strong></summary>

1. Install build dependencies:
   - **Arch Linux:**
     ```bash
     sudo pacman -S --needed base-devel pkgconf rustup gtk4 libadwaita alsa-lib libxkbcommon
     ```
   - **Debian / Ubuntu (24.04+ with Libadwaita ≥ 1.5):**
     ```bash
     sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev libasound2-dev libxkbcommon-dev
     ```
   - **Fedora:**
     ```bash
     sudo dnf install gcc pkgconf-pkg-config gtk4-devel libadwaita-devel alsa-lib-devel libxkbcommon-devel
     ```
2. Build and run:
   ```bash
   cargo build --release --workspace
   ./target/release/whiskers-pet
   ./target/release/whiskers-ui
   ```

Useful `whiskers-pet` CLI options: `--character <id>`, `--skin <id>`, `--scale <0.5..4.0>`, `--lang <en|pl>`, `--backend <wayland-layer|gnome-wayland|x11|windows|headless>`, `--monitor <id|primary>`.

</details>

<details>
<summary><strong>Linux — Install via <code>make</code></strong></summary>

Build and install the binaries (`whiskers-pet`, `whiskers-ui`), `.desktop` launchers, icons, and character assets:

```bash
# Install for the current user (~/.local)
make install-user

# Or install system-wide (/usr/local by default; override with PREFIX=/usr)
sudo make install
```

To uninstall: `make uninstall-user` (or `sudo make uninstall`).

</details>

<details>
<summary><strong>Linux — GNOME Wayland Helper Extension</strong></summary>

On GNOME Wayland (GNOME Shell 46–51), install the companion Window Helper extension for native positioning, always-on-top, sticky workspaces, fullscreen auto-hide, and window perching:

```bash
./gnome-extension/install.sh
```

You can also install/enable it directly from the **Settings** tab in `whiskers-ui`. First-time installation on GNOME Wayland requires logging out and back in once so GNOME Shell discovers the extension.

</details>

<details>
<summary><strong>Linux — Packaging (Arch Linux, Flatpak, AppImage)</strong></summary>

- **Arch Linux (`PKGBUILD`):**
  ```bash
  cd packaging/arch
  makepkg -si
  ```
- **Flatpak:**
  ```bash
  flatpak-builder --user --install --force-clean build-dir packaging/flatpak/eu.wzium.Whiskers.yml
  ```
- **AppImage:**
  ```bash
  ./packaging/linux/build-appimage.sh
  ```
  *(Builds `target/AppDir` and creates `target/Whiskers-x86_64.AppImage` when `appimagetool` is installed.)*

</details>

<details>
<summary><strong>Windows — Full Build with MSYS2 (UCRT64) (Recommended)</strong></summary>

1. Install [MSYS2](https://www.msys2.org/) and open the **MSYS2 UCRT64** terminal.
2. Install Rust, GTK4, Libadwaita, and `pkgconf`:
   ```bash
   pacman -Syu
   pacman -S --needed \
     mingw-w64-ucrt-x86_64-toolchain \
     mingw-w64-ucrt-x86_64-rust \
     mingw-w64-ucrt-x86_64-pkgconf \
     mingw-w64-ucrt-x86_64-gtk4 \
     mingw-w64-ucrt-x86_64-libadwaita
   ```
3. Build and run from the repository root:
   ```bash
   cargo build --release --workspace
   ./target/release/whiskers-pet.exe
   ./target/release/whiskers-ui.exe
   ```

</details>

<details>
<summary><strong>Windows — Installer &amp; Portable Archive (<code>GTKwinInstaller</code>)</strong></summary>

Whiskers bundles [GTKwinInstaller](https://github.com/oliwierwk/GTKwinInstaller) as a Git submodule at `packaging/windows/GTKwinInstaller` to produce a self-extracting installer (`setup.exe`) and a portable `.zip` archive.

1. Initialize the submodule (or clone with `--recursive`):
   ```bash
   git submodule update --init --recursive
   ```
2. Open the **MSYS2 UCRT64** terminal and install build & packaging dependencies:
   ```bash
   pacman -Syu
   pacman -S --needed \
     mingw-w64-ucrt-x86_64-rust \
     mingw-w64-ucrt-x86_64-gtk4 \
     mingw-w64-ucrt-x86_64-libadwaita \
     mingw-w64-ucrt-x86_64-librsvg \
     mingw-w64-ucrt-x86_64-pkgconf \
     mingw-w64-ucrt-x86_64-gcc \
     mingw-w64-ucrt-x86_64-vulkan-loader \
     mingw-w64-ucrt-x86_64-gettext-tools \
     mingw-w64-ucrt-x86_64-hicolor-icon-theme \
     make \
     zip
   ```
3. Run the packaging script from the repository root:
   ```bash
   ./packaging/windows/build-installer.sh
   ```
   Outputs in `target/windows-dist/`:
   - `Whiskers-<version>-windows-x86_64-setup.exe` (supports `/silent`, `/noninteractive`, `/reinstall`, `/force`, `/close`, `/launch`)
   - `Whiskers-<version>-windows-x86_64-portable.zip`

   You can also invoke `GTKwinInstaller`'s `Makefile` directly (branding/paths live in [packaging/windows/installer.env](packaging/windows/installer.env)):
   ```bash
   make -C packaging/windows/GTKwinInstaller package-windows INSTALLER_ENV=../installer.env
   ```

</details>

<details>
<summary><strong>Windows — Pet Daemon Only (No GTK Required)</strong></summary>

`whiskers-pet` uses native Win32 APIs directly and does **not** require GTK4 or Libadwaita. With standard `rustup`:

```powershell
cargo build --release -p whiskers-pet
.\target\release\whiskers-pet.exe
```

</details>

## Creating Custom Skins & Character Packs

User packs are discovered automatically from `~/.local/share/whiskers/characters/` (Linux) or `%APPDATA%\wzium\Whiskers\data\characters\` (Windows).

<details>
<summary><strong>Creating a Skin for an Existing Character</strong></summary>

Drop a skin folder under the target character's ID — any omitted animation falls back to the base character:

```text
<characters-dir>/
└── catboy/
    └── skins/
        └── my_skin/
            ├── manifest.toml
            └── sprites/
                ├── idle.svg      # or .png (horizontal sprite sheet)
                ├── walk.svg
                └── ...
```

1. **Create `manifest.toml`:**
   ```toml
   [skin]
   id = "my_skin"
   name = { en = "My Custom Skin", pl = "Moja Skórka" }
   author = "Your Name"
   version = "1.0.0"

   # Optional: override individual animations (or omit to inherit character.toml)
   [animations.idle]
   frames = 4
   fps = 5.0
   looping = true
   sprite_sheet = "sprites/idle.png"
   frame_width = 80
   frame_height = 80

   # Optional: hex color remap applied when wearing shared `replace`-mode outfits.
   # Any `[wardrobe.color_groups]` colors remapped here are also mapped automatically.
   [outfit_remap]
   "#F3EEFC" = "#FFE2EC"
   "#66A9F0" = "#5CC4A4"

   # Optional: override `[wardrobe.color_groups]` source hexes directly for this skin.
   [color_groups]
   hair = ["#A96B86", "#C9789B", "#E59BB8", "#F6C0D4", "#FFE2EC"]
   ```
2. **Draw your sprite sheets:**
   - Supports **`.svg`** (rendered via `resvg`) and **`.png`** (RGBA).
   - Arrange animation frames **horizontally in a single row** (`width = frame_width * frames`, `height = frame_height`). Built-in characters use `80×80` frames (scaled to `160×160` with `pixel_art = true`).
   - Standard animation names: `idle`, `walk`, `run`, `sit`, `stretch`, `dragged`, `fall`, `land`, `petted`, `eat`, `sleep`, `groom`, `focus`, `music`, `mischief`, `in_box`, `perch`.
3. **Test your skin:** select it in the **Shop** tab of `whiskers-ui` or run:
   ```bash
   whiskers-pet --character catboy --skin my_skin
   ```

</details>

<details>
<summary><strong>Creating a Full Custom Character &amp; Color Palettes</strong></summary>

Create `<characters-dir>/<character-id>/character.toml` with `schema_version = 1` to define custom hitboxes, `voice_profile`, `[sounds]` `.wav`/`.ogg` mappings, `wardrobe/` outfits & accessories, and declarative `[[needs]]`, `[[actions]]`, and `[[minigames]]`.

Declare recolorable source zones once in `[wardrobe.color_groups]` and reference them in `[[wardrobe.colors]]` via `[wardrobe.colors.palette]`:

```toml
[wardrobe.color_groups]
# Multi-shade ramp (ordered dark -> light)
body = ["#13384F", "#1793D1", "#6AC5F3", "#E0F5FF"]
# Flat multi-hex zone
collar = ["#CC4844", "#C44454"]

[[wardrobe.colors]]
id = "mint"
name = "Mint"
price = 200
[wardrobe.colors.palette]
# 1-to-1 array matching the group's length:
body = ["#123D30", "#1F9C72", "#5EE0B4", "#E8FFF7"]
# Or a single hex applied to every source color in the group:
collar = "#5CC8A4"
```

- **Multi-skin support:** `[wardrobe.color_groups]` automatically maps through a skin's `[outfit_remap]`, or skins can declare their own `[color_groups]` override.
- **Ad-hoc overrides:** `[wardrobe.colors.remap]` (`"#SRC" = "#DST"`) works standalone or on top of `[wardrobe.colors.palette]`.

**Built-in manifest templates:**
- Cat character + skins & wardrobe: [assets/characters/catboy/character.toml](assets/characters/catboy/character.toml), [assets/characters/catboy/skins/default/manifest.toml](assets/characters/catboy/skins/default/manifest.toml), [assets/characters/catboy/skins/sakura/manifest.toml](assets/characters/catboy/skins/sakura/manifest.toml)
- Declarative custom needs, sounds & mini-games: [assets/characters/arch/character.toml](assets/characters/arch/character.toml), [assets/characters/gentoo/character.toml](assets/characters/gentoo/character.toml), [assets/characters/fedora/character.toml](assets/characters/fedora/character.toml), [assets/characters/debian/character.toml](assets/characters/debian/character.toml), [assets/characters/mint/character.toml](assets/characters/mint/character.toml)

</details>

## License

Whiskers is licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
