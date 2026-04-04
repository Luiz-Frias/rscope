#!/usr/bin/env bash
# install.sh — Build and install the rscope binary.
#
# Usage:
#   ./scripts/install.sh              # install to ~/.local/bin (default)
#   ./scripts/install.sh /usr/local/bin  # install to custom dir
#   INSTALL_DIR=/opt/bin ./scripts/install.sh  # via env var
#
# Requires: cargo (Rust toolchain)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

INSTALL_DIR="${1:-${INSTALL_DIR:-${HOME}/.local/bin}}"
BINARY_NAME="rscope"
PROFILE="${PROFILE:-release}"

# --------------------------------------------------------------------------- #
# Preflight
# --------------------------------------------------------------------------- #

if ! command -v cargo &>/dev/null; then
    echo "error: cargo not found — install Rust via https://rustup.rs" >&2
    exit 1
fi

echo "rscope installer"
echo "  repo:    ${REPO_ROOT}"
echo "  profile: ${PROFILE}"
echo "  target:  ${INSTALL_DIR}/${BINARY_NAME}"
echo ""

# --------------------------------------------------------------------------- #
# Build
# --------------------------------------------------------------------------- #

echo ":: Building ${BINARY_NAME} (${PROFILE})..."
cargo build \
    --manifest-path "${REPO_ROOT}/Cargo.toml" \
    --release \
    --bin "${BINARY_NAME}" \
    2>&1

BUILT_BINARY="${REPO_ROOT}/target/release/${BINARY_NAME}"

if [[ ! -f "${BUILT_BINARY}" ]]; then
    echo "error: build succeeded but binary not found at ${BUILT_BINARY}" >&2
    exit 1
fi

# --------------------------------------------------------------------------- #
# Install
# --------------------------------------------------------------------------- #

mkdir -p "${INSTALL_DIR}"
cp "${BUILT_BINARY}" "${INSTALL_DIR}/${BINARY_NAME}"
chmod +x "${INSTALL_DIR}/${BINARY_NAME}"

echo ""
echo ":: Installed ${BINARY_NAME} to ${INSTALL_DIR}/${BINARY_NAME}"

# Verify it's on PATH
if command -v "${BINARY_NAME}" &>/dev/null; then
    VERSION="$("${BINARY_NAME}" --version 2>/dev/null || echo "unknown")"
    echo ":: Verified: ${VERSION}"
else
    echo ""
    echo "warning: ${BINARY_NAME} is not on PATH."
    echo "  Add this to your shell profile:"
    echo "    export PATH=\"${INSTALL_DIR}:\${PATH}\""
fi
