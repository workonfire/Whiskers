#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
APPDIR="${ROOT_DIR}/target/AppDir"

echo "Building release binaries..."
cargo build --release --workspace --manifest-path "${ROOT_DIR}/Cargo.toml"

rm -rf "${APPDIR}"
mkdir -p "${APPDIR}/usr/bin"
mkdir -p "${APPDIR}/usr/share/applications"
mkdir -p "${APPDIR}/usr/share/icons/hicolor"
mkdir -p "${APPDIR}/usr/share/Whiskers/assets"
mkdir -p "${APPDIR}/usr/share/Whiskers/gnome-extension"

install -m755 "${ROOT_DIR}/target/release/whiskers-pet" "${APPDIR}/usr/bin/whiskers-pet"
install -m755 "${ROOT_DIR}/target/release/whiskers-ui" "${APPDIR}/usr/bin/whiskers-ui"
install -m644 "${ROOT_DIR}/packaging/linux/eu.wzium.Whiskers.desktop" "${APPDIR}/eu.wzium.Whiskers.desktop"
install -m644 "${ROOT_DIR}/packaging/linux/eu.wzium.Whiskers.desktop" "${APPDIR}/usr/share/applications/eu.wzium.Whiskers.desktop"
install -m644 "${ROOT_DIR}/packaging/linux/eu.wzium.Whiskers.Pet.desktop" "${APPDIR}/usr/share/applications/eu.wzium.Whiskers.Pet.desktop"
if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w 256 -h 256 \
        "${ROOT_DIR}/assets/icons/hicolor/scalable/apps/eu.wzium.Whiskers.svg" \
        -o "${APPDIR}/eu.wzium.Whiskers.png"
    cp "${APPDIR}/eu.wzium.Whiskers.png" "${APPDIR}/.DirIcon"
else
    install -m644 "${ROOT_DIR}/assets/icons/hicolor/scalable/apps/eu.wzium.Whiskers.svg" "${APPDIR}/eu.wzium.Whiskers.svg"
    install -m644 "${ROOT_DIR}/assets/icons/hicolor/scalable/apps/eu.wzium.Whiskers.svg" "${APPDIR}/.DirIcon"
fi
cp -r "${ROOT_DIR}/assets/icons/hicolor/." "${APPDIR}/usr/share/icons/hicolor/"
cp -r "${ROOT_DIR}/assets/characters" "${APPDIR}/usr/share/Whiskers/assets/"
cp -r "${ROOT_DIR}/assets/sounds" "${APPDIR}/usr/share/Whiskers/assets/"
cp -r "${ROOT_DIR}/assets/icons" "${APPDIR}/usr/share/Whiskers/assets/"
cp "${ROOT_DIR}/gnome-extension/metadata.json" "${ROOT_DIR}/gnome-extension/"*.js "${APPDIR}/usr/share/Whiskers/gnome-extension/"
install -Dm644 "${ROOT_DIR}/LICENSE" "${APPDIR}/usr/share/licenses/Whiskers/LICENSE"

cat > "${APPDIR}/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
export PATH="${HERE}/usr/bin:${PATH}"
exec "${HERE}/usr/bin/whiskers-pet" "$@"
EOF
chmod +x "${APPDIR}/AppRun"

echo "AppDir assembled at: ${APPDIR}"
if command -v appimagetool >/dev/null 2>&1; then
    OUT="${ROOT_DIR}/target/Whiskers-x86_64.AppImage"
    appimagetool "${APPDIR}" "${OUT}"
    echo "Created AppImage: ${OUT}"
else
    echo "Note: appimagetool is not installed. Install appimagetool and run:"
    echo "  appimagetool \"${APPDIR}\" \"${ROOT_DIR}/target/Whiskers-x86_64.AppImage\""
fi
