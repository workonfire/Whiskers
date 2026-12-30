<p align="center">
  <img src="assets/icons/hicolor/scalable/apps/eu.wzium.Whiskers.svg" width="128" height="128" alt="Whiskers icon" />
</p>

<h1 align="center">Whiskers</h1>

<p align="center">
  Lightweight, cross-platform desktop pet built in <strong>Rust</strong> with a <strong>GTK4 + Libadwaita</strong> companion control panel.
</p>

> [!WARNING]
> **Alpha Release:** This application is currently in the early alpha stage of development. Features may be incomplete, unstable, or subject to breaking changes.

## Characters

| Catboy | Kitten | Arch | Gentoo | Fedora | Debian | Linux Mint |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| <img src="assets/previews/catboy.svg" width="120" height="120" alt="Catboy" /> | <img src="assets/previews/kitten.svg" width="120" height="120" alt="Kitten" /> | <img src="assets/previews/arch.svg" width="120" height="120" alt="Arch" /> | <img src="assets/previews/gentoo.svg" width="120" height="120" alt="Gentoo" /> | <img src="assets/previews/fedora.svg" width="120" height="120" alt="Fedora" /> | <img src="assets/previews/debian.svg" width="120" height="120" alt="Debian" /> | <img src="assets/previews/mint.svg" width="120" height="120" alt="Linux Mint" /> |
| `catboy` · *Cats* | `kitten` · *Cats* | `arch` · *Linux Distros* | `gentoo` · *Linux Distros* | `fedora` · *Linux Distros* | `debian` · *Linux Distros* | `mint` · *Linux Distros* |
| Classic care & wardrobe | Classic care & wardrobe | Virtual `pacman` care & 4 mini-games | Virtual Portage care & 4 mini-games | Virtual DNF5 & SELinux care & 4 mini-games | Virtual APT & LTS care & 4 mini-games | Virtual Mint & Timeshift care & 4 mini-games |

## Playing

| Action | How to do it |
|---|---|
| **Pet (head rub)** | Move your mouse cursor back and forth over the pet's head. |
| **Pick up & toss** | Left-click and drag the pet anywhere on the screen; release with momentum to toss them. |
| **Perch on windows** | Gently drop the pet near the top edge of an open window (or enable *Sit on windows* in Settings) so they sit on the title bar. |
| **Quick Menu** | Right-click the pet to open the speech-bubble menu with live need bars, Fish Coin balance, quick care actions, desktop toys, Pomodoro controls, and panel shortcuts. |

### Care, Toys & Focus Mode

- **Tamagotchi Needs:** Each character has up to 4 needs (e.g., *Hunger*, *Energy*, *Mood*, and *Hygiene* for Catboy & Kitten, or distro-themed needs for Linux characters). Needs slowly decrease over time — and gently tick down while Whiskers is closed — but stop at safe floors so your pet never dies.
- **Desktop Toys:** Available for every character from the Quick Menu, tray, or Care tab:
  - **Laser Pointer** — your pet chases your cursor across the screen and pounces on it.
  - **Yarn Ball** — spawns a physics-driven bouncing ball that your pet chases and bats around (even on top of perched windows).
  - **Cardboard Box** — places a cozy box for your pet to hop into and relax.
- **Pomodoro Focus Mode:** Start a work/break timer from the Quick Menu or the **Focus** tab in `whiskers-ui`. During work sessions, your pet enters focus mode, need decay slows to **50%**, and a bell rings when it's break time.

### Collecting Fish Coins & Wardrobe Shop

**Fish Coins** are Whiskers' in-game currency used to unlock outfits, accessories, and color remaps in the **Shop** tab. New saves start with **50 Fish Coins**. Your wallet is shared across all characters, while purchased items and equipped loadouts are saved per character.

| Activity | Fish Coins | Notes |
|---|---|---|
| **Head rub on desktop** | `+3` | 20 s reward cooldown |
| **Pet action** (menu / panel) | `+3` | 15 s reward cooldown |
| **Feeding & Grooming** (or distro quick commands) | `+4` – `+5` | 60 s group reward cooldown; granted when the relevant need is below `85%` |
| **Mini-games** (Linux distro characters) | `+3` – `+16` | Scales with your score; also refills character needs |
| **Pomodoro work session** | `1 / min` (+`10` bonus if `≥ 25 min`) | e.g., a 25-minute focus session awards **35 Fish Coins** |

Wardrobe items come in rarity/prestige tiers (**Common**, **Rare**, **Epic**, **Rainbow**, and **Shiny**), letting you mix outfits, head/neck accessories, and color palettes.

---

## Linux Distro Characters

Alongside the classic feline companions (**Catboy** and **Kitten**), Whiskers ships with dedicated **Linux distribution** characters — **Arch**, **Gentoo**, **Fedora**, **Debian**, and **Linux Mint**.

> [!NOTE]
> All Linux distro commands and mini-games are **100% virtual and sandboxed** — Whiskers never runs real package manager or shell commands on your machine.

Each Linux character replaces standard pet needs with distro-themed Tamagotchi stats, custom animations, bespoke sound effects, virtual quick commands, a toggleable recharge mode, and **4 built-in interactive mini-games** (using all 4 mini-game templates: `timing_bar`, `whack_targets`, `catch_drop`, and `command_type`):

### Arch
- **Custom Needs:** *Freshness (Packages)*, *Mirrors*, *Pacman Cache*, and *Uptime & Zen*.
- **Quick Commands & Care:** `pacman -Syu`, `yay -Sua`, `paccache -rk2`, *Refresh Mirrors*, *Pet (btw)*, and toggleable **Read Arch Wiki** (regenerates Zen over time with custom `reading_wiki` animation and soft typing sounds).
- **Mini-games:**
  1. **Reflector** *(timing bar)* — stop the indicator inside the target zone to lock low-latency mirrors.
  2. **Cache Sweep** *(whack targets)* — clear old `.pkg.tar.zst` archives and orphans while avoiding `vmlinuz-linux` and `pacman.db`.
  3. **Catch Packages** *(arcade drop)* — catch fresh Arch packages (`linux-zen`, `pacman`, `hyprland`, `neovim`, …) and dodge `db.lck!`, `-Sy trap`, and broken deps.
  4. **Arch Terminal Sprint** *(quiz)* — type or pick the right Arch Linux command across 20 real-world prompts (`pacman -Syu`, `pacman -Rns`, `makepkg -si`, `mkinitcpio -P`, …).

### Gentoo
- **Custom Needs:** *@world Freshness*, *CPU Thermals*, *USE Flags*, and *Compile Zen*.
- **Quick Commands & Care:** `emerge @world`, `emerge --sync`, *Tune USE Flags*, `emerge --depclean`, *Pet Gentoo*, and toggleable **Cool CPU** (lowers CPU temperature over time with custom `cooling` animation and fan breeze audio).
- **Mini-games:**
  1. **CFLAGS Tuning** *(timing bar)* — dial in optimal compiler flags (`-O2 -pipe`, `-march=native`, `-flto=auto`, `MAKEOPTS=-j16`).
  2. **Depclean Sweep** *(whack targets)* — clear masked ebuilds and slot conflicts without touching `stage3` or `make.conf`.
  3. **Catch Ebuilds** *(arcade drop)* — catch Gentoo packages (`portage`, `gcc`, `llvm`, `openrc`, `ccache`, …) while dodging `99°C CPU`, `OOM kill`, and `6h build`.
  4. **Gentoo Terminal Sprint** *(quiz)* — type or pick the right Portage/OpenRC command across 20 prompts (`emerge -auDN @world`, `dispatch-conf`, `eselect profile list`, `revdep-rebuild`, …).

### Fedora
- **Custom Needs:** *DNF5 Freshness*, *SELinux Shield*, *Flatpak & Copr*, and *Workstation Zen*.
- **Quick Commands & Care:** `dnf upgrade`, `flatpak update`, `restorecon -Rv`, `dnf autoremove`, *Pet Fedora*, and toggleable **Enforcing Mode** (recharges SELinux Shield over time with custom `shielding` animation and serene shield chime audio).
- **Mini-games:**
  1. **SELinux Policy** *(timing bar)* — stop the indicator inside the target zone to lock Enforcing rules (`setenforce 1`, `restorecon -Rv`, `semanage fcontext`, `audit2allow`).
  2. **RPM Sweep** *(whack targets)* — clear old `.rpm` cache and unused runtimes without touching `kernel-core` or `dnf5.conf`.
  3. **Catch RPMs** *(arcade drop)* — catch fresh Fedora packages (`dnf5`, `kernel`, `selinux`, `flatpak`, `podman`, `rpm-ostree`, …) while dodging `AVC deny!`, `GPG fail`, and `dep loop`.
  4. **Fedora Terminal Sprint** *(quiz)* — type or pick the right Fedora/DNF5/SELinux command across 20 prompts (`sudo dnf upgrade`, `dnf provides`, `sudo dnf copr enable`, `rpm-ostree status`, `podman ps`, …).

### Debian
- **Custom Needs:** *APT Packages*, *Rock-Solid Uptime*, *DFSG & APT Cache*, and *Debian Zen*.
- **Quick Commands & Care:** `apt upgrade`, *Backports*, `dpkg --configure`, `apt autoremove`, *Pet Debian*, and toggleable **LTS Zen Mode** (recharges Rock-Solid Uptime over time with custom `stabilizing` animation and serene LTS chord audio).
- **Mini-games:**
  1. **Sources & Backports** *(timing bar)* — stop the indicator inside the target zone to cleanly sync Stable & Backports (`deb.debian.org`, `security.debian.org`, `stable-backports`, `dpkg --audit`).
  2. **APT Cache Sweep** *(whack targets)* — clear old `.deb` archives and orphan libraries without touching `sources.list` or `dpkg/status`.
  3. **Catch .deb Packages** *(arcade drop)* — catch rock-solid Debian packages (`apt`, `dpkg`, `openssh`, `backports`, `firefox-esr`, …) while dodging `dpkg lock!`, `FrankenDeb`, and `sid break`.
  4. **Debian Terminal Sprint** *(quiz)* — type or pick the right Debian/APT/dpkg command across 20 prompts (`sudo apt update`, `sudo apt full-upgrade`, `sudo dpkg --configure -a`, `vrms`, `apt-cache policy`, …).

### Linux Mint
- **Custom Needs:** *Update Manager*, *Timeshift Snapshots*, *Cinnamon & Spices*, and *Mint Zen*.
- **Quick Commands & Care:** `mintupdate`, `Timeshift`, *Cinnamon Spices*, `apt autoremove`, *Pet Linux Mint*, and toggleable **Mint Tea Break** (recharges Timeshift & Zen over time with custom `brewing` steaming-teacup animation and serene ambient audio).
- **Mini-games:**
  1. **Timeshift Snapshot** *(timing bar)* — stop the indicator inside the target zone to lock clean snapshots (`RSYNC /`, `BTRFS @`, `@home snap`, `GRUB verify`).
  2. **No-Snap Sweep** *(whack targets)* — clear stray `snapd!`, old kernels, and APT cache without touching `timeshift` or `cinnamon`.
  3. **Catch Mint Packages** *(arcade drop)* — catch cozy Linux Mint packages (`cinnamon`, `nemo`, `mintupdate`, `timeshift`, `flatpak`, `warpinator`, …) while dodging `snapd!`, `broken ppa`, and `dpkg lock!`.
  4. **Linux Mint Terminal Sprint** *(quiz)* — type or pick the right Mint/Cinnamon/Timeshift/APT command across 20 prompts (`sudo timeshift --create`, `mintupdate`, `cinnamon --replace`, `inxi -Fxz`, `flatpak install flathub`, …).

All Linux distro characters also support all standard desktop interactions: head rubs, Laser Pointer, Yarn Ball, Cardboard Box, window perching, Pomodoro Focus mode, and earning Fish Coins.

---

## Creating Custom Skins & Character Packs

User packs are discovered automatically from:
- **Linux:** `~/.local/share/whiskers/characters/`
- **Windows:** `%APPDATA%\wzium\Whiskers\data\characters\`

### Quick Guide: Creating a Skin for an Existing Character

You do not need to duplicate an entire character to add a new skin — drop a skin folder under that character's ID:

```text
<characters-dir>/
└── catboy/
    └── skins/
        └── my_skin/
            ├── manifest.toml
            └── sprites/
                ├── idle.svg      # or .png (horizontal sprite sheet)
                ├── walk.svg
                ├── run.svg
                └── ...           # any omitted animation inherits from the base character
```

1. **Create `manifest.toml`:**
   ```toml
   [skin]
   id = "my_skin"
   name = { en = "My Custom Skin", pl = "Moja Skórka" }
   author = "Your Name"
   version = "0.1.0"

   # Optional: override individual animations (or omit to inherit character.toml)
   [animations.idle]
   frames = 4
   fps = 5.0
   looping = true
   sprite_sheet = "sprites/idle.png"
   frame_width = 80
   frame_height = 80

   # Optional: hex color remap applied when wearing shared `replace`-mode outfits.
   # Any `[wardrobe.color_groups]` colors remapped here are also mapped automatically
   # for shop color variants without duplicating entries in `character.toml`.
   [outfit_remap]
   "#F3EEFC" = "#FFE2EC"
   "#66A9F0" = "#5CC4A4"

   # Optional: override `[wardrobe.color_groups]` source hexes directly for this skin
   # (useful when the skin does not use `[outfit_remap]`).
   [color_groups]
   hair = ["#A96B86", "#C9789B", "#E59BB8", "#F6C0D4", "#FFE2EC"]
   ```
2. **Draw your sprite sheets:**
   - Whiskers natively supports both **`.svg`** (rendered via `resvg`) and **`.png`** (RGBA with transparency).
   - Arrange animation frames **horizontally in a single row** (`width = frame_width * frames`, `height = frame_height`). For built-in characters (`catboy`, `kitten`, `arch`, `gentoo`, `fedora`, `debian`, `mint`), each frame is `80×80` pixels (scaled to `160×160` base size with `pixel_art = true`).
   - Standard animation names are `idle`, `walk`, `run`, `sit`, `stretch`, `dragged`, `fall`, `land`, `petted`, `eat`, `sleep`, `groom`, `focus`, `mischief`, `in_box`, and `perch`.
   - Any sprite sheet you don't override in `skins/<my_skin>/sprites/` automatically falls back to the character's default sprites.
3. **Test your skin:**
   Select it in the **Shop** tab of `whiskers-ui`, or launch directly from the terminal:
   ```bash
   whiskers-pet --character catboy --skin my_skin
   ```

### Creating a Full Custom Character

To build a brand-new character (with custom hitboxes, `voice_profile`, `[sounds]` `.wav`/`.ogg` mappings, `wardrobe/` outfits & accessories, or custom declarative `[[needs]]`, `[[actions]]`, and `[[minigames]]`), create `<characters-dir>/<character-id>/character.toml` with `schema_version = 1`.

#### Defining Wardrobe Color Variants (`[wardrobe.color_groups]`)

Instead of repeating raw hex-to-hex pairs for every color variant, declare the character's recolorable source zones once in `[wardrobe.color_groups]` (using hex colors from the default skin), then reference them in each `[[wardrobe.colors]]` entry via `[wardrobe.colors.palette]`:

```toml
[wardrobe.color_groups]
# Multi-shade ramp (ordered dark -> light)
body = ["#13384F", "#1793D1", "#6AC5F3", "#E0F5FF"]
# Flat multi-hex zone (e.g. a collar with two close shades)
collar = ["#CC4844", "#C44454"]

[[wardrobe.colors]]
id = "mint"
name = "Mint"
price = 200
[wardrobe.colors.palette]
# Exact 1-to-1 array matching the group's length:
body = ["#123D30", "#1F9C72", "#5EE0B4", "#E8FFF7"]
# Or a single flat hex string applied to every source color in the group:
collar = "#5CC8A4"
```

- **Multi-skin support:** If a skin defines `[outfit_remap]` in its `manifest.toml`, Whiskers automatically maps the base `[wardrobe.color_groups]` hexes through `[outfit_remap]` so shop colors work on that skin without duplicating hexes in `character.toml`. Skins without `[outfit_remap]` can declare their own `[color_groups]` override in `manifest.toml`.
- **Ad-hoc overrides:** `[wardrobe.colors.remap]` (`"#SRC" = "#DST"`) remains supported both standalone and as a per-hex override on top of `[wardrobe.colors.palette]`.

Use the built-in manifests as templates:
- Cat character + skins & wardrobe: [assets/characters/catboy/character.toml](assets/characters/catboy/character.toml), [assets/characters/catboy/skins/default/manifest.toml](assets/characters/catboy/skins/default/manifest.toml), [assets/characters/catboy/skins/sakura/manifest.toml](assets/characters/catboy/skins/sakura/manifest.toml)
- Declarative custom needs, sounds & mini-games: [assets/characters/arch/character.toml](assets/characters/arch/character.toml), [assets/characters/gentoo/character.toml](assets/characters/gentoo/character.toml), [assets/characters/fedora/character.toml](assets/characters/fedora/character.toml), [assets/characters/debian/character.toml](assets/characters/debian/character.toml), [assets/characters/mint/character.toml](assets/characters/mint/character.toml)

---

## Platform Support

| Platform | Backend |
|---|---|
| **Linux (Wayland: KDE, Hyprland, Sway, Niri, COSMIC)** | `smithay-client-toolkit` (`wlr-layer-shell` `Layer::Overlay` + `wl_shm` + `wl_region`) |
| **Linux (GNOME Wayland)** | `smithay-client-toolkit` (`xdg_toplevel`) + companion GNOME Shell extension `gnome-extension/` over D-Bus (`zbus`) — zero XWayland |
| **Linux (X11)** | `x11rb` (32-bit ARGB visual + `XShape` click-through + EWMH active window/fullscreen) |
| **Windows** | Win32 API via `windows` crate (`WS_EX_TOPMOST \| WS_EX_TOOLWINDOW \| WS_EX_LAYERED` + `UpdateLayeredWindow`) |

---

## Building & Installing

### Prerequisites

- **Rust toolchain** supporting **Edition 2024** (Rust `1.85` or newer) via [rustup](https://rustup.rs/).
- **GTK 4** + **Libadwaita ≥ 1.5** and **`pkg-config`** (required to build `whiskers-ui`; `whiskers-pet` itself has no GTK dependency).

---

### Linux

#### 1. Install Build Dependencies

- **Arch Linux:**
  ```bash
  sudo pacman -S --needed base-devel pkgconf rustup gtk4 libadwaita alsa-lib libxkbcommon
  ```
- **Debian / Ubuntu (24.04+ or newer with Libadwaita ≥ 1.5):**
  ```bash
  sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev libasound2-dev libxkbcommon-dev
  ```
- **Fedora:**
  ```bash
  sudo dnf install gcc pkgconf-pkg-config gtk4-devel libadwaita-devel alsa-lib-devel libxkbcommon-devel
  ```

#### 2. Build & Run

```bash
cargo build --release --workspace
./target/release/whiskers-pet
```

To open the Libadwaita control panel (also accessible from the system tray or right-clicking the pet):

```bash
./target/release/whiskers-ui
```

Useful `whiskers-pet` CLI options: `--character <id>`, `--skin <id>`, `--scale <0.5..4.0>`, `--lang <en|pl>`, `--backend <wayland-layer|gnome-wayland|x11|windows|headless>`, `--monitor <id|primary>`.

#### 3. GNOME Wayland Helper Extension

On GNOME Wayland (GNOME Shell 46–51), install the companion Window Helper extension for native positioning, always-on-top, sticky workspaces, fullscreen auto-hide, and window perching:

```bash
./gnome-extension/install.sh
```

*(You can also install/enable it directly from the Settings tab inside `whiskers-ui`. First-time installation on GNOME Wayland requires logging out and back in once so GNOME Shell discovers the extension.)*

#### 4. Install via `make`

Build and install the binaries (`whiskers-pet`, `whiskers-ui`), `.desktop` launchers, icons, and character assets:

```bash
# Install for the current user (~/.local)
make install-user

# Or install system-wide (/usr/local by default; override with PREFIX=/usr)
sudo make install
```

To uninstall: `make uninstall-user` (or `sudo make uninstall`).

#### 5. Packaging (Arch Linux, Flatpak, AppImage)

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

---

### Windows

#### Option 1: Full Build with MSYS2 (UCRT64) — Recommended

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

#### Option 2: Building the Windows Installer & Portable Archive (`GTKwinInstaller`)

Whiskers bundles [GTKwinInstaller](https://github.com/oliwierwk/GTKwinInstaller) as a Git submodule at `packaging/windows/GTKwinInstaller` to build a self-extracting GTK4 + Libadwaita installer (`setup.exe`, including an uninstaller and Start Menu/Desktop shortcuts for `whiskers-pet.exe`) as well as a self-contained portable `.zip` archive.

1. Ensure the `GTKwinInstaller` submodule is initialized (or clone with `--recursive`):
   ```bash
   git submodule update --init --recursive
   ```
2. Open the **MSYS2 UCRT64** terminal and install the required build and packaging dependencies:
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
   This builds `whiskers-pet.exe` and `whiskers-ui.exe` in release mode, stages all runtime assets and GTK4/Libadwaita DLLs, and produces:
   - `target/windows-dist/Whiskers-<version>-windows-x86_64-setup.exe` — self-extracting graphical installer (also supports `/silent`, `/noninteractive`, `/reinstall`, `/force`, `/close`, and `/launch`)
   - `target/windows-dist/Whiskers-<version>-windows-x86_64-portable.zip` — portable archive ready to extract and run

   You can also invoke `GTKwinInstaller`'s `Makefile` directly (all branding and path settings live in [packaging/windows/installer.env](packaging/windows/installer.env)):
   ```bash
   make -C packaging/windows/GTKwinInstaller package-windows INSTALLER_ENV=../installer.env
   ```

#### Option 3: Pet Daemon Only (No GTK Required)

`whiskers-pet` uses native Win32 APIs directly and does **not** require GTK4 or Libadwaita. With standard `rustup` installed, you can build just the desktop pet binary:

```powershell
cargo build --release -p whiskers-pet
.\target\release\whiskers-pet.exe
```

---

## License

Whiskers is licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
