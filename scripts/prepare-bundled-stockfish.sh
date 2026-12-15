#!/usr/bin/env bash
# Prepara e valida criptograficamente (SHA-256) o Stockfish 19 oficial (sf_19)
# para empacotamento W^X em src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a/libstockfish.so
# compilando o código-fonte oficial sf_19 (verificado por SHA-256) com Android NDK 27 em modo PIE
# + alinhamento ELF de 16 KB (PT_LOAD align 2**14) para compatibilidade com Android 7–16 (4 KB e 16 KB).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
JNI_DIR="${REPO_ROOT}/src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a"
DEST_SO="${JNI_DIR}/libstockfish.so"

AND_URL="https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-android-arm64-universal.tar.gz"
AND_TAR_SHA="ebb24051aa4a222b4daaf049b882ecf1163d370c128fe02316602643f4d5e426"
NNUE_URL_PRIMARY="https://tests.stockfishchess.org/api/nn/nn-1a298aa575a0.nnue"
NNUE_URL_FALLBACK="https://github.com/official-stockfish/networks/raw/master/nn-1a298aa575a0.nnue"
NNUE_SHA="1a298aa575a085434d29027978dc36867fe9c5bcea9376654b7a8eba1e52dfc2"

NDK_ROOT="${NDK_HOME:-${ANDROID_HOME:-}/ndk/27.2.12479018}"
LLVM_BIN="${NDK_ROOT}/toolchains/llvm/prebuilt/linux-x86_64/bin"
CXX="${LLVM_BIN}/aarch64-linux-android24-clang++"
STRIP="${LLVM_BIN}/llvm-strip"
OBJDUMP="${LLVM_BIN}/llvm-objdump"

if [ ! -x "${CXX}" ]; then
  echo "[ERRO] Android NDK 27 não encontrado em ${NDK_ROOT} (esperado ${CXX})." >&2
  exit 1
fi

verify_16k() {
  local so_file="$1"
  local loads
  loads=$("${OBJDUMP}" -p "${so_file}" | grep -E '^\s+LOAD\s' || true)
  if [ -z "${loads}" ]; then
    echo "[ERRO] Nenhum segmento LOAD em ${so_file}" >&2
    exit 1
  fi
  if echo "${loads}" | grep -qv 'align 2\*\*14'; then
    echo "[ERRO] Segmento LOAD sem alinhamento 16 KB em ${so_file}:" >&2
    echo "${loads}" >&2
    exit 1
  fi
}

mkdir -p "${JNI_DIR}"

if [ -f "${DEST_SO}" ]; then
  if "${OBJDUMP}" -p "${DEST_SO}" | grep -E '^\s+LOAD\s' | grep -qv 'align 2\*\*14'; then
    echo "[INFO] Recompilando libstockfish.so existente para alinhamento 16 KB + PIE..."
  else
    echo "[OK] Stockfish 19 Android arm64-v8a (PIE + 16 KB) já verificado em ${DEST_SO}"
    exit 0
  fi
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

TAR_PATH="${TMP_DIR}/stockfish-android-arm64-universal.tar.gz"
curl -fsSL "${AND_URL}" -o "${TAR_PATH}"
echo "${AND_TAR_SHA}  ${TAR_PATH}" | sha256sum -c -

EXTRACT_DIR="${TMP_DIR}/extracted"
mkdir -p "${EXTRACT_DIR}"
tar -xzf "${TAR_PATH}" -C "${EXTRACT_DIR}"

SRC_DIR="$(find "${EXTRACT_DIR}" -type d -name 'src' | head -n 1)"
if [ -z "${SRC_DIR}" ]; then
  echo "[ERRO] Diretório src/ oficial do Stockfish 19 não encontrado após extração." >&2
  exit 1
fi

NNUE_PATH="${SRC_DIR}/nn-1a298aa575a0.nnue"
curl -fsSL "${NNUE_URL_PRIMARY}" -o "${NNUE_PATH}" || curl -fsSL "${NNUE_URL_FALLBACK}" -o "${NNUE_PATH}"
echo "${NNUE_SHA}  ${NNUE_PATH}" | sha256sum -c -

BUILD_DIR="${TMP_DIR}/build-16k"
mkdir -p "${BUILD_DIR}"

SRCS=(
  attacks.cpp benchmark.cpp bitboard.cpp evaluate.cpp main.cpp
  misc.cpp movegen.cpp movepick.cpp position.cpp
  search.cpp thread.cpp timeman.cpp tt.cpp uci.cpp ucioption.cpp tune.cpp syzygy/tbprobe.cpp
  nnue/nnue_accumulator.cpp nnue/nnue_misc.cpp nnue/network.cpp
  nnue/features/half_ka_v2_hm.cpp nnue/features/full_threats.cpp nnue/features/pp_3wide.cpp
  engine.cpp score.cpp memory.cpp
)

echo "[INFO] Compilando Stockfish 19 oficial (sf_19) em PIE + 16 KB para Android arm64-v8a..."
(
  cd "${SRC_DIR}"
  PIDS=()
  OBJS=()
  for f in "${SRCS[@]}"; do
    obj="${BUILD_DIR}/$(echo "${f}" | tr '/' '_').o"
    OBJS+=("${obj}")
    "${CXX}" -std=c++17 -O3 -DNDEBUG -DIS_64BIT -DUSE_NEON=8 -DUSE_POPCNT \
      -march=armv8-a -fPIE -stdlib=libc++ -fno-exceptions -I. -c "${f}" -o "${obj}" &
    PIDS+=("$!")
  done
  for pid in "${PIDS[@]}"; do
    wait "${pid}"
  done
  "${CXX}" -fPIE -pie -static-libstdc++ -Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384 \
    -o "${DEST_SO}" "${OBJS[@]}"
)

"${STRIP}" --strip-unneeded "${DEST_SO}"
chmod 755 "${DEST_SO}"
verify_16k "${DEST_SO}"
echo "[OK] Stockfish 19 Android arm64-v8a (PIE + 16 KB) compilado, verificado e posicionado em ${DEST_SO}"
