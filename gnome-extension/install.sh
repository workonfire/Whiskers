#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
UUID="whiskers-helper@wzium.eu"
TARGET_DIR="${HOME}/.local/share/gnome-shell/extensions/${UUID}"

mkdir -p "${TARGET_DIR}"
cp -f "${SCRIPT_DIR}/metadata.json" "${SCRIPT_DIR}/"*.js "${TARGET_DIR}/"

echo "Installed GNOME Shell extension to: ${TARGET_DIR}"

if command -v gnome-extensions >/dev/null 2>&1; then
    if gnome-extensions info "${UUID}" >/dev/null 2>&1; then
        gnome-extensions enable "${UUID}" && echo "Extension ${UUID} has been enabled."
    else
        echo "GNOME Shell on Wayland requires logging out and back in once"
        echo "to discover a newly installed extension. Afterwards, run:"
        echo "  gnome-extensions enable ${UUID}"
    fi
fi
