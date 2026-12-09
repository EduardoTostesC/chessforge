#!/usr/bin/env bash
# Prepara e valida criptograficamente (SHA-256) o binário oficial Stockfish 19 arm64-v8a
# para empacotamento W^X em src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a/libstockfish.so
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
JNI_DIR="${REPO_ROOT}/src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a"
DEST_SO="${JNI_DIR}/libstockfish.so"

AND_URL="https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-android-arm64-universal.tar.gz"
AND_TAR_SHA="ebb24051aa4a222b4daaf049b882ecf1163d370c128fe02316602643f4d5e426"
AND_BIN_SHA="ffd8fc2004d3d19f9fdab95d84c92709aea92e8d3af405eda0b281b23cf1daf8"

mkdir -p "${JNI_DIR}"

if [ -f "${DEST_SO}" ]; then
  echo "${AND_BIN_SHA}  ${DEST_SO}" | sha256sum -c -
  echo "[OK] Stockfish 19 Android arm64-v8a já verificado em ${DEST_SO}"
  exit 0
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

TAR_PATH="${TMP_DIR}/stockfish-android-arm64-universal.tar.gz"
curl -fsSL "${AND_URL}" -o "${TAR_PATH}"
echo "${AND_TAR_SHA}  ${TAR_PATH}" | sha256sum -c -

EXTRACT_DIR="${TMP_DIR}/extracted"
mkdir -p "${EXTRACT_DIR}"
tar -xzf "${TAR_PATH}" -C "${EXTRACT_DIR}"
BIN_PATH="$(find "${EXTRACT_DIR}" -type f -name 'stockfish-android*' ! -name '*.tar*' | head -n 1)"
if [ -z "${BIN_PATH}" ]; then
  echo "[ERRO] Binário Stockfish Android não encontrado após extração." >&2
  exit 1
fi

echo "${AND_BIN_SHA}  ${BIN_PATH}" | sha256sum -c -
cp "${BIN_PATH}" "${DEST_SO}"
chmod 755 "${DEST_SO}"
echo "[OK] Stockfish 19 Android arm64-v8a verificado e posicionado em ${DEST_SO}"
