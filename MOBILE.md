# ChessForge Mobile — Arquitetura Android (Tauri 2) e Comparativo de Engine

Este documento registra a arquitetura implementada para o **ChessForge Android (Tauri 2 Mobile)** no mesmo repositório unificado do aplicativo Windows, a avaliação técnica da engine Stockfish mobile, os caminhos reais de saída dos APKs e o estado real das validações (incluindo pendências em dispositivo físico/emulador).

Consulte [BUILD_ANDROID.md](BUILD_ANDROID.md) para os comandos exatos de compilação, pré-requisitos (JDK 17, Android SDK 36, NDK `27.2.12479018`) e configuração de assinatura.

---

## 1. Fundação multiplataforma no repositório único

O ChessForge compartilha **100% do domínio enxadrístico (`src/domain/*`)**, **100% da persistência SQLite WAL (migrações v1–v10)** e **toda a lógica Rust** (`catalog`, `online`, `analysis`, `intelligence`, `openings`, `academy`, `coach`) entre Windows x64 e Android `arm64-v8a`:

| Camada | Estratégia multiplataforma implementada |
| --- | --- |
| **Entrada Rust (`src-tauri/Cargo.toml`, `lib.rs`, `main.rs`)** | `crate-type = ["staticlib", "cdylib", "rlib"]` + `#[cfg_attr(mobile, tauri::mobile_entry_point)]` em `run()`, preservando `src-tauri/src/main.rs` no Windows. |
| **Configurações separadas** | `tauri.conf.json` (comum, preserva `identifier: "app.chessforge.desktop"` para nunca perder `%LOCALAPPDATA%\app.chessforge.desktop`), `tauri.windows.conf.json` (NSIS Windows) e `tauri.android.conf.json` (`identifier: "app.chessforge.android"`, `minSdkVersion: 24`, CSP restrita para WebView Android). |
| **TLS multiplataforma (`Cargo.toml`, `online/http.rs`)** | `native-tls-no-alpn` no desktop (Windows Schannel) e `rustls` (com `rustls-platform-verifier-android`) no Android — compilação cruzada limpa no NDK 27 sem OpenSSL. |
| **Adaptador de plataforma (`src/infrastructure/platform.ts`)** | `detectPlatformCapabilities` + comando nativo `get_platform_info` detectam capacidades reais (`isMobile`, `isAndroid`, `supportsExternalEngineExe`, `supportsEmbeddedMobileEngine`, `usesStorageAccessFramework`, `supportsWebShare`), mantendo `desktop.ts` como reexportação compatível. |
| **Armazenamento e SAF** | Banco SQLite em `app_local_data_dir()`; importação de puzzles CSV compatível com Android Storage Access Framework (`<input type="file">` → `import_lichess_puzzles_text`) e exportação via Web Share API / Blob / área de transferência (`exportTextDocument`). |

---

## 2. Interface mobile responsiva e tabuleiro Pointer Events

- **`Board.tsx` migrado de HTML5 Drag-and-Drop para Pointer Events:** suporta toque-para-mover (*tap-to-move*), arraste com o dedo com peça flutuante (`drag-ghost`), `touch-action: none`, cancelamento seguro de gesto (`onPointerCancel`), promoção tátil acessível ($\ge 56\text{ px}$), inversão do tabuleiro e preservação integral de teclado e botão direito (setas/marcações) no Windows.
- **Ergonomia smartphone/tablet (`MobileBottomNav.tsx`, `EvalBar.tsx`, `styles.css`):**
  - Navegação inferior com 5 abas (*Início*, *Análise*, *Banco*, *Academia*, *Mais* com gaveta tátil para *Revisão*, *Player Intelligence*, *Aberturas*, *Treinador*, *Integrações* e *Configurações*).
  - **Modo retrato:** tabuleiro ocupando 100% da largura útil + **barra de avaliação horizontal** acima do tabuleiro + histórico compacto.
  - **Modo paisagem:** tabuleiro e painel lado a lado + barra de avaliação vertical.
  - **Safe areas (`viewport-fit=cover` + `env(safe-area-inset-*)`)**, alvos interativos $\ge 44\text{ px}$, suporte ao botão **Voltar** do Android (`popstate` fechando modais/gavetas antes de recuar), temas claro/escuro e indicador explícito de estado **Offline · Modo local**.

---

## 3. Engine Stockfish no Android — Avaliação Comparativa (A vs. B) e Implementação

| Critério | Alternativa A: Stockfish WebAssembly em Web Worker | Alternativa B: Stockfish nativo NDK (`libstockfish.so` em `jniLibs/arm64-v8a/`) |
| --- | --- | --- |
| **Desempenho (NPS)** | ~20–35% do nativo em single-thread (WebView Android padrão não habilita `SharedArrayBuffer` sem COOP/COEP). | **Nativo ARMv8 NEON/dot-product + pthreads** (3×–5× mais rápido, sem depender do motor JS/WASM da WebView). |
| **Memória** | Limitada ao teto de heap WASM da WebView (risco de OOM em aparelhos de 3–4 GB RAM com hash alta). | Heap nativo isolado fora da WebView com teto controlado (`16–48 MiB`). |
| **Tamanho do APK** | ~2–7 MiB (WASM + rede pequena) ou ~40+ MiB com rede grande. | ~2 MiB binário + ~6 MiB (rede pequena) ou ~40–65 MiB (rede NNUE grande). |
| **Consumo de energia / calor** | Maior custo energético por nó avaliado (overhead de execução WASM). | Menor energia por profundidade atingida; exige perfis limitados (`Econômico`/`Equilibrado`/`Profundo`) e throttle térmico. |
| **Restrições WebView & Sandbox Android** | Requer `'wasm-unsafe-eval'` em `script-src` e `worker-src 'self' blob:` (nunca `'unsafe-eval'`). Funciona também no iOS. | Compatível com Android 10+ W^X e SELinux via `packaging.jniLibs.useLegacyPackaging = true` + `applicationInfo.nativeLibraryDir` (`CHESSFORGE_ANDROID_NATIVE_LIB_DIR`). **Não** exige abrir CSP. |
| **Segurança** | Executa no sandbox do Web Worker. | `AndroidNativeLibraryBackend` valida estritamente que apenas `libstockfish*.so` empacotado seja aceito (jamais `.exe` nem arquivos graváveis pelo usuário). |
| **Conformidade GPLv3** | Exige avisos, texto integral GPLv3 e oferta do código-fonte exato do Stockfish compilado no pacote. | Exige avisos, texto integral GPLv3 e oferta do código-fonte exato (mesmo commit + flags NDK) do `libstockfish.so` empacotado no APK. |

### Decisão arquitetural adotada no ChessForge Android

1. **Prioridade Android (Alternativa B):** implementado `AndroidNativeLibraryBackend` em `src-tauri/src/engine.rs` sobre o trait `EngineBackend`, com `MainActivity.kt` exportando `CHESSFORGE_ANDROID_NATIVE_LIB_DIR` e detecção automática via `/proc/self/maps`. O APK padrão compilado sem Stockfish embarcado não viola a GPLv3; ao incluir `jniLibs/arm64-v8a/libstockfish.so` (conforme [BUILD_ANDROID.md](BUILD_ANDROID.md)), o backend ativa-se automaticamente.
2. **Perfis e proteção de ciclo de vida (`src/infrastructure/mobile-engine.ts`):**
   - Perfis mobile dedicados: **Econômico** (`prof. 10 / 1,2 s / 1 linha / 1 thread / 16 MB`), **Equilibrado** (`prof. 14 / 3,0 s / 2 linhas / 1 thread / 32 MB`) e **Profundo** (`prof. 18 / 6,5 s / 2 linhas / 2 threads / 48 MB`).
   - **Pausa automática em segundo plano** via `visibilitychange` e `pagehide` (`registerBackgroundPause`).
   - **Redução automática de carga térmica/bateria** (`MobileThermalController`): reduz profundidade, threads e tempo quando a bateria está $\le 20\%$ fora da tomada ou o uso contínuo ultrapassa 60 s em janela de 3 min.

---

## 4. Limites reais de validação neste ambiente (Etapa 6)

- **Validado efetivamente:** compilação cruzada Rust (`aarch64-linux-android` + `rustls` + SQLite), geração real do APK `arm64-v8a` (`tauri android build`), testes unitários (`mobile-engine.test.ts` e `engine.rs`) e testes E2E mobile no Playwright (viewport retrato 390×844 e paisagem 844×390, tap-to-move, arraste Pointer Events, `pointercancel`, promoção tátil, inversão, navegação inferior e botão Voltar `popstate`).
- **Intercâmbio portátil Windows ↔ Android implementado (`cf-backup-v1`, [BACKUP_FORMAT.md](BACKUP_FORMAT.md)):** exportação/importação via diálogo nativo no Windows e **Android SAF / Web Share API** no Android, com snapshot SQLite consistente, criptografia opcional Argon2id + XChaCha20-Poly1305, mesclagem inteligente preservando profundidade Stockfish e histórico FSRS-5, e preservação do `engine_path` local em cada dispositivo.
- **Release Candidata `1.0.0-rc.1` (APK + AAB `arm64-v8a` gerados):** compilação nativa NDK 27 + `android:allowBackup="false"` em `AndroidManifest.xml` (protegendo SQLite WAL) + intercâmbio portátil `cf-backup-v1` + preparação competitiva Pro disponíveis no mesmo repositório; checksums SHA-256 em [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md).
- **Pendente por ausência de emulador/dispositivo físico (`adb devices` vazio neste host):** instalação e abertura do APK/AAB assinado em emulador Android / smartphone físico real, testes de persistência SQLite entre reinícios no Android, fluxo SAF nativo de seleção de arquivo (incluindo transferência física de `.cfbackup`), sincronização HTTPS ao vivo sob `rustls-platform-verifier-android`, medição real de memória/bateria e teste de `libstockfish.so` compilado com NDK em aparelho físico.
