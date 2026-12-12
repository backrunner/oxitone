#!/usr/bin/env bash
# Standalone macOS installer for Oxitone (`oxitone upgrade` & `--rollback` ready).
set -euo pipefail

REPO="${OXITONE_RELEASE_REPO:-backrunner/oxitone}"
OXITONE_HOME="${OXITONE_HOME:-${HOME}/.local/share/oxitone}"
OXITONE_BIN_DIR="${OXITONE_BIN_DIR:-${HOME}/.local/bin}"
REQUESTED_VERSION="${OXITONE_VERSION:-}"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "error: Oxitone standalone binary installer currently targets macOS (Darwin)." >&2
  exit 1
fi

RAW_ARCH="$(uname -m)"
case "$RAW_ARCH" in
  arm64|aarch64) ARCH="arm64" ;;
  x86_64) ARCH="x64" ;;
  *)
    echo "error: unsupported macOS CPU architecture: ${RAW_ARCH}" >&2
    exit 1
    ;;
esac

API_BASE="${OXITONE_RELEASE_API_URL:-https://api.github.com/repos/${REPO}/releases}"
if [ -n "$REQUESTED_VERSION" ]; then
  CLEAN_VER="${REQUESTED_VERSION#v}"
  TAG="v${CLEAN_VER}"
  DOWNLOAD_BASE="${OXITONE_RELEASE_DOWNLOAD_BASE:-https://github.com/${REPO}/releases/download/${TAG}}"
else
  RELEASE_JSON="$(curl -fsSL -H "Accept: application/json" "${API_BASE}/latest")"
  TAG="$(printf '%s' "$RELEASE_JSON" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
  if [ -z "$TAG" ]; then
    echo "error: unable to resolve latest Oxitone release tag from ${API_BASE}/latest" >&2
    exit 1
  fi
  CLEAN_VER="${TAG#v}"
  DOWNLOAD_BASE="${OXITONE_RELEASE_DOWNLOAD_BASE:-https://github.com/${REPO}/releases/download/${TAG}}"
fi

ARCHIVE="oxitone-v${CLEAN_VER}-darwin-${ARCH}.tar.gz"
CHECKSUMS="oxitone-v${CLEAN_VER}-checksums.txt"
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/oxitone-install.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

echo "Downloading Oxitone ${CLEAN_VER} (darwin-${ARCH})..."
curl -fsSL "${DOWNLOAD_BASE}/${CHECKSUMS}" -o "${WORK_DIR}/${CHECKSUMS}"
curl -fsSL "${DOWNLOAD_BASE}/${ARCHIVE}" -o "${WORK_DIR}/${ARCHIVE}"

EXPECTED_SHA="$(awk -v target="$ARCHIVE" '$2 == target || $2 == ("*" target) { print tolower($1); exit }' "${WORK_DIR}/${CHECKSUMS}")"
if [ -z "$EXPECTED_SHA" ]; then
  echo "error: ${ARCHIVE} not listed in ${CHECKSUMS}" >&2
  exit 1
fi
ACTUAL_SHA="$(shasum -a 256 "${WORK_DIR}/${ARCHIVE}" | awk '{ print tolower($1) }')"
if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
  echo "error: SHA-256 mismatch for ${ARCHIVE} (expected ${EXPECTED_SHA}, got ${ACTUAL_SHA})" >&2
  exit 1
fi

VERSIONS_DIR="${OXITONE_HOME}/versions"
STAGING_DIR="${VERSIONS_DIR}/.staging-${CLEAN_VER}-$$"
FINAL_DIR="${VERSIONS_DIR}/${CLEAN_VER}"
mkdir -p "$STAGING_DIR" "$OXITONE_BIN_DIR"
tar -xzf "${WORK_DIR}/${ARCHIVE}" -C "$STAGING_DIR"

cat > "${STAGING_DIR}/install-receipt.json" <<EOF
{
  "formatVersion": 1,
  "channel": "standalone",
  "version": "${CLEAN_VER}",
  "arch": "${ARCH}"
}
EOF

rm -rf "$FINAL_DIR"
mv "$STAGING_DIR" "$FINAL_DIR"

CURRENT_LINK="${OXITONE_HOME}/current"
PREVIOUS_LINK="${OXITONE_HOME}/previous"
if [ -L "$CURRENT_LINK" ]; then
  PREV_TARGET="$(readlink "$CURRENT_LINK")"
  if [ "$PREV_TARGET" != "versions/${CLEAN_VER}" ]; then
    ln -sfn "$PREV_TARGET" "$PREVIOUS_LINK"
  fi
fi
ln -sfn "versions/${CLEAN_VER}" "$CURRENT_LINK"

if [ -x "${CURRENT_LINK}/bin/oxitone" ]; then
  ln -sfn "${CURRENT_LINK}/bin/oxitone" "${OXITONE_BIN_DIR}/oxitone"
else
  ln -sfn "${CURRENT_LINK}/cli/dist/index.js" "${OXITONE_BIN_DIR}/oxitone"
fi

echo "Installed Oxitone ${CLEAN_VER} -> ${OXITONE_BIN_DIR}/oxitone"
echo "Run 'oxitone upgrade' anytime to update or 'oxitone upgrade --rollback' to revert."
