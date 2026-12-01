# Estado da implementação

## ChessForge — Backup Portátil e Intercâmbio Windows ↔ Android (`feat/portable-backup-exchange`)

Sobre todas as entregas anteriores (Windows `0.4.1`, perfis/sync, análise persistente `cf-eval-v1`, **Player Intelligence** `cf-intel-v1`, **Opening Intelligence**, **Academy / Adaptive Coach** `cf-coach-v1` e **Android Tauri 2**), este incremento entrega o subsistema local-first de **Backup Portátil e Intercâmbio (`cf-backup-v1`)** entre Windows x64 e Android (`arm64-v8a`).

| Área | Implementado e verificado |
| --- | --- |
| Backup Portátil e Intercâmbio (`src-tauri/src/backup/*`, `BackupPanel.tsx`, [BACKUP_FORMAT.md](BACKUP_FORMAT.md)) | Formato versionado `.cfbackup` (`cf-backup-v1`) cobrindo os **12 domínios portáveis** (perfis, contas, partidas/origens/tombstones, PGNs, análises Stockfish, inteligência diagnóstica, repertórios/nós/arestas/referências, workspace de estudo, anotações/marcações, exercícios/tentativas da Academia, cartões/histórico FSRS-5, perfis/planos/sessões do Treinador Adaptativo e preferências portáveis), snapshot consistente via **SQLite Online Backup API** (`rusqlite::backup::Backup`, sem cópia crua de WAL), escrita atômica com `sync_all`, criptografia opcional **Argon2id + XChaCha20-Poly1305** com AAD no manifesto, inspeção prévia com SHA-256 + `float_roundtrip` + validação FEN (`cozy-chess`), modos `import`/`merge`/`restore` com confirmação explícita obrigatória, proteção contra regressão de profundidade Stockfish, preservação absoluta de `engine_path`, snapshot de segurança `.pre-restore.bak` e suporte bidirecional Windows (diálogos nativos `open`/`save`) ↔ Android (SAF / Web Share API) |
| Fundação Android e Multiplataforma (`Cargo.toml`, `lib.rs`, `tauri.android.conf.json`, `platform.ts`, `src-tauri/gen/android`) | Biblioteca compartilhada (`staticlib`, `cdylib`, `rlib`) + `#[cfg_attr(mobile, tauri::mobile_entry_point)]`, configurações separadas preservando `app.chessforge.desktop` no Windows, `reqwest` com `rustls` no Android (`aarch64-linux-android`), `detectPlatformCapabilities` + `get_platform_info`, SAF (`import_lichess_puzzles_text`, `exportTextDocument`), `BUILD_ANDROID.md`, workflow `.github/workflows/android.yml` e compilação real de APKs `arm64-v8a` |
| Interface Mobile e Tabuleiro Pointer Events (`Board.tsx`, `MobileBottomNav.tsx`, `EvalBar.tsx`, `styles.css`, `App.tsx`) | Migração completa de HTML5 Drag-and-Drop para **Pointer Events** (tap-to-move, arraste com dedo, `pointercancel`, teclado e botão direito preservados), navegação inferior com gaveta tátil, retrato (barra de avaliação horizontal + tabuleiro largura total) e paisagem, safe areas (`viewport-fit=cover`), promoção tátil, botão Voltar (`popstate`) e status Offline |
| Engine Mobile e Ciclo de Vida (`engine.rs`, `mobile-engine.ts`, `EnginePanel.tsx`, `SettingsView.tsx`) | `AndroidNativeLibraryBackend` compatível com W^X/SELinux (`libstockfish.so` em `nativeLibraryDir`), perfis `Econômico`/`Equilibrado`/`Profundo`, pausa em segundo plano (`visibilitychange`/`pagehide`), redução térmica/bateria (`MobileThermalController`) e comparativo técnico WASM vs. NDK em [MOBILE.md](MOBILE.md) |
| ChessForge Academy, Adaptive Coach, Opening & Player Intelligence, Análise e Sync | Integralmente compartilhados entre Desktop e Android sobre SQLite v10 (`academy/*`, `coach/*`, `openings/*`, `intelligence/*`, `analysis/*`, `online/*`, `catalog.rs`) |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 22 testes aprovados em 5 arquivos (incluindo `mobile-engine.test.ts`).
- **`npm run test:e2e` (Playwright):** 15 fluxos aprovados no Microsoft Edge (incluindo `tests/backup.spec.ts` e `tests/mobile.spec.ts`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 40 testes unitários + 31 testes de integração nativa real (71/71 aprovados, incluindo 7 cenários exaustivos de `portable_backup.rs`; 2 testes Stockfish `--ignored` preservados).
- **Auditorias e empacotamento Windows + Android:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked), build Windows NSIS (`tauri.windows.conf.json`) e build real de APK Android `arm64-v8a` (`tauri.android.conf.json`).

## Limites conhecidos e pendências reais

- **Validação em emulador / dispositivo Android físico pendente (`adb devices` vazio neste ambiente):** a versão Android **não** deve ser considerada validada em hardware apenas pela compilação do APK; permanecem pendentes testes presenciais de instalação, abertura, SQLite entre reinícios, SAF nativo, `rustls` ao vivo, rotação física, memória/bateria e execução real de `libstockfish.so` em aparelho ARM64.
- **Stockfish embarcado no APK:** o APK padrão não inclui `libstockfish.so` (evitando redistribuição GPLv3 sem pacote-fonte correspondente); o guia de compilação NDK e obrigações GPLv3 está em [BUILD_ANDROID.md](BUILD_ANDROID.md) e [MOBILE.md](MOBILE.md).
- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz (aguardando decisão do proprietário) e validação manual do instalador NSIS em máquina Windows limpa.
