# Compilação Android (APK arm64-v8a) — ChessForge

Este guia documenta os pré-requisitos, comandos exatos testados com `@tauri-apps/cli@2.13.0`, caminhos reais de saída, assinatura de desenvolvimento/release e política de empacotamento do Stockfish no Android.

## Pré-requisitos

- **Node.js 24 LTS** e **Rust estável** com alvo `aarch64-linux-android` (`rustup target add aarch64-linux-android`).
- **OpenJDK 17** (`JAVA_HOME` apontando para o JDK 17 — ex.: Eclipse Temurin 17).
- **Android SDK** (`ANDROID_HOME` / `ANDROID_SDK_ROOT`) com:
  - `platform-tools`
  - `platforms;android-36` (exigido pelo `tauri@2.12.7` / `tauri-plugin-dialog`, com `minSdk = 24`)
  - `build-tools;36.0.0`
  - `ndk;27.2.12479018` (`NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018`)

## Separação de configuração Windows vs. Android

- **`src-tauri/tauri.conf.json`**: configuração comum preservando `"identifier": "app.chessforge.desktop"` para nunca quebrar a pasta `%LOCALAPPDATA%\app.chessforge.desktop` no Windows.
- **`src-tauri/tauri.windows.conf.json`**: alvo NSIS e idioma `PortugueseBR` do Windows.
- **`src-tauri/tauri.android.conf.json`**: identificador Android (`app.chessforge.android`), `minSdkVersion: 24` e CSP restrita compatível com Android WebView (`http://tauri.localhost`, `https://tauri.localhost`, `ipc:`, `worker-src 'self' blob:`, `'wasm-unsafe-eval'` sem `'unsafe-eval'`).

## Comandos de inicialização e build (PowerShell / Bash)

```powershell
# 1. Instalar dependências web
npm ci

# 2. (Apenas na primeira vez, caso src-tauri/gen/android não exista)
npm run tauri -- android init --ci --config src-tauri/tauri.android.conf.json

# 3. Gerar APK arm64-v8a de desenvolvimento (assinado automaticamente com debug keystore)
npm run tauri -- android build --apk --target aarch64 --debug --config src-tauri/tauri.android.conf.json

# 4. Gerar APK e AAB arm64-v8a de release (requer variáveis de ambiente de assinatura abaixo)
npm run tauri -- android build --apk --target aarch64 --config src-tauri/tauri.android.conf.json
npm run tauri -- android build --aab --target aarch64 --config src-tauri/tauri.android.conf.json
```

> **Nota sobre arquiteturas:** `arm64-v8a` (`aarch64`) é o alvo prioritário para dispositivos Android modernos (obrigatório na Google Play desde 2019 e padrão em > 95% dos aparelhos ativos). Caso precise de dispositivos 32-bit legados ou emuladores x86_64, adicione `--target armv7` ou `--target x86_64`.

## Caminhos reais de saída

| Tipo de build | Caminho gerado verificado |
| --- | --- |
| APK debug `arm64-v8a` (assinatura de desenvolvimento) | `src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk` |
| APK release `arm64-v8a` | `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk` (ou `app-universal-release.apk` com keystore configurada via variáveis de ambiente) |
| AAB release `arm64-v8a` (Google Play) | `src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab` |

## Assinatura de release (sem versionar segredos)

O arquivo `src-tauri/gen/android/app/build.gradle.kts` lê a configuração de assinatura de release **exclusivamente de variáveis de ambiente**, nunca de arquivos commitados no repositório:

- `CHESSFORGE_KEYSTORE_PATH`: caminho local do arquivo `.jks` / `.keystore`
- `CHESSFORGE_KEYSTORE_PASSWORD`: senha do keystore
- `CHESSFORGE_KEY_ALIAS`: alias da chave
- `CHESSFORGE_KEY_PASSWORD`: senha da chave

**Nunca versione arquivos `.jks`, `.keystore`, `key.properties` ou senhas no Git.**

## Empacotamento opcional de Stockfish nativo arm64-v8a e conformidade GPLv3

O backend Rust `AndroidNativeLibraryBackend` (`src-tauri/src/engine.rs`) procura automaticamente `libstockfish.so` em `applicationInfo.nativeLibraryDir` (`CHESSFORGE_ANDROID_NATIVE_LIB_DIR`), cumprindo integralmente as políticas Android 10+ W^X e SELinux (`packaging.jniLibs.useLegacyPackaging = true` em `build.gradle.kts`).

Para gerar um APK com Stockfish embarcado:
1. Compile o Stockfish oficial a partir do código-fonte exato com o NDK `27.2.12479018` (`ARCH=armv8` / `aarch64-linux-android24-clang++`).
2. Copie o binário resultante para `src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a/libstockfish.so`.
3. **Obrigações GPLv3 obrigatórias antes de distribuir o APK:** inclua o texto integral da GPLv3, os avisos de direitos autorais do Stockfish e forneça o código-fonte correspondente exato (mesmo commit + flags de compilação NDK) conforme [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Pipeline CI (`.github/workflows/android.yml`)

O workflow executa `npm ci`, `npm audit`, `npm run build`, `npm test`, `cargo fmt --check`, `cargo test --locked`, compila o APK `arm64-v8a` com SDK 35 + NDK 27 e publica o artefato `ChessForge-v0.4.1-android-arm64-v8a-debug-apk` com checksum `SHA256SUMS-android-arm64-v8a-debug.txt` e licenças.
