#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
STAGE_DIR="${ROOT_DIR}/target/windows-stage"

echo "Building Whiskers release binaries for Windows..."
cargo build --release --workspace --manifest-path "${ROOT_DIR}/Cargo.toml"

rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}/assets" \
    "${STAGE_DIR}/share/icons/hicolor" \
    "${STAGE_DIR}/lib/gdk-pixbuf-2.0/2.10.0/loaders"

# Whiskers binaries (installed alongside shared GTK4/Libadwaita runtime DLLs)
cp "${ROOT_DIR}/target/release/whiskers-pet.exe" "${STAGE_DIR}/"
cp "${ROOT_DIR}/target/release/whiskers-ui.exe" "${STAGE_DIR}/"

# Gather any additional MSYS2 UCRT64 DLL dependencies required by Whiskers binaries
for bin in "${STAGE_DIR}/whiskers-pet.exe" "${STAGE_DIR}/whiskers-ui.exe"; do
    (ldd "${bin}" | grep -i '/ucrt64/' || true) \
        | awk '{print $3}' \
        | while IFS= read -r dll; do
            [ -f "${dll}" ] && cp -n "${dll}" "${STAGE_DIR}/"
        done
done

# GLib process-spawning helpers used by GIO (e.g. UriLauncher) on Windows
for helper in gspawn-win64-helper.exe gspawn-win64-helper-console.exe; do
    if [ -f "/ucrt64/bin/${helper}" ]; then
        cp -n "/ucrt64/bin/${helper}" "${STAGE_DIR}/"
    fi
done

# gdk-pixbuf PNG & SVG loaders (needed by whiskers-ui IconTheme for SVG icons) + loaders.cache
LOADERS_SRC="/ucrt64/lib/gdk-pixbuf-2.0/2.10.0/loaders"
LOADERS_DST="${STAGE_DIR}/lib/gdk-pixbuf-2.0/2.10.0/loaders"
if [ -d "${LOADERS_SRC}" ]; then
    for loader in "${LOADERS_SRC}"/*png*.dll "${LOADERS_SRC}"/*svg*.dll; do
        [ -f "${loader}" ] || continue
        cp -n "${loader}" "${LOADERS_DST}/"
        (ldd "${loader}" | grep -i '/ucrt64/' || true) \
            | awk '{print $3}' \
            | while IFS= read -r dll; do
                [ -f "${dll}" ] && cp -n "${dll}" "${STAGE_DIR}/"
            done
    done
    if command -v gdk-pixbuf-query-loaders >/dev/null 2>&1; then
        GDK_PIXBUF_MODULEDIR="${LOADERS_DST}" gdk-pixbuf-query-loaders \
            | sed -E '/lib[\/\\]+gdk-pixbuf-2\.0/{ s|\\+|/|g; s|^".*lib/gdk-pixbuf-2\.0/|"lib/gdk-pixbuf-2.0/|; }' \
            > "${STAGE_DIR}/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache"
    fi
fi

# Whiskers runtime assets (characters, sounds, app icons)
cp -r "${ROOT_DIR}/assets/characters" "${STAGE_DIR}/assets/"
cp -r "${ROOT_DIR}/assets/sounds" "${STAGE_DIR}/assets/"
cp -r "${ROOT_DIR}/assets/icons" "${STAGE_DIR}/assets/"

if [ -f "/ucrt64/share/icons/hicolor/index.theme" ]; then
    cp "/ucrt64/share/icons/hicolor/index.theme" "${STAGE_DIR}/assets/icons/hicolor/"
    cp "/ucrt64/share/icons/hicolor/index.theme" "${STAGE_DIR}/share/icons/hicolor/"
fi

# GTK4 and Libadwaita message catalogs for languages supported by Whiskers
for po in "${ROOT_DIR}/po/"*.po; do
    [ -f "${po}" ] || continue
    lang="$(basename "${po}" .po)"
    for domain in gtk40 libadwaita; do
        mo="/ucrt64/share/locale/${lang}/LC_MESSAGES/${domain}.mo"
        if [ -f "${mo}" ]; then
            mkdir -p "${STAGE_DIR}/share/locale/${lang}/LC_MESSAGES"
            cp -n "${mo}" "${STAGE_DIR}/share/locale/${lang}/LC_MESSAGES/"
        fi
    done
done

cp "${ROOT_DIR}/LICENSE" "${STAGE_DIR}/LICENSE"

echo "Staged Windows payload at: ${STAGE_DIR}"
