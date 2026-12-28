#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
SUBMODULE_DIR="${SCRIPT_DIR}/GTKwinInstaller"
DIST_DIR="${ROOT_DIR}/target/windows-dist"

if [ ! -f "${SUBMODULE_DIR}/Makefile" ]; then
    echo "Error: GTKwinInstaller submodule is not initialized." >&2
    echo "Run: git submodule update --init --recursive" >&2
    exit 1
fi

VERSION="$(awk '
    /^\[workspace\.package\]/ { in_section = 1; next }
    /^\[/ { in_section = 0 }
    in_section && /^version[[:space:]]*=/ {
        gsub(/.*=[[:space:]]*"|".*/, "")
        print
        exit
    }
' "${ROOT_DIR}/Cargo.toml")"

if [ -z "${VERSION}" ]; then
    echo "Error: could not read workspace version from ${ROOT_DIR}/Cargo.toml" >&2
    exit 1
fi

echo "Packaging Whiskers ${VERSION} with GTKwinInstaller..."
make -C "${SUBMODULE_DIR}" package-windows \
    INSTALLER_ENV="../installer.env" \
    APP_VERSION="${VERSION}" \
    "$@"

mkdir -p "${DIST_DIR}"
SETUP_OUT="${DIST_DIR}/Whiskers-${VERSION}-windows-x86_64-setup.exe"
ZIP_OUT="${DIST_DIR}/Whiskers-${VERSION}-windows-x86_64-portable.zip"

cp "${SUBMODULE_DIR}/dist/gtkwininstaller-setup.exe" "${SETUP_OUT}"
cp "${SUBMODULE_DIR}/dist/gtkwininstaller-windows.zip" "${ZIP_OUT}"

echo "Created Windows installer: ${SETUP_OUT}"
echo "Created portable archive:  ${ZIP_OUT}"
