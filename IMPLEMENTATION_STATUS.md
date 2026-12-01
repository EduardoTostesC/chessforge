# Estado da implementação

## ChessForge — Android Tauri 2 + Academy + Adaptive Coach + Opening & Player Intelligence (`feat/android-mobile-tauri2`)

Sobre as entregas anteriores (Windows `0.4.1`, perfis/sync, análise persistente `cf-eval-v1`, **Player Intelligence** `cf-intel-v1`, **Opening Intelligence** e **Academy / Adaptive Coach** `cf-coach-v1`), este incremento estabelece a **versão Android no mesmo repositório Tauri 2**, mantendo intacta a compatibilidade com o aplicativo Windows x64.

| Área | Implementado e verificado |
| --- | --- |
| Fundação Android e Multiplataforma (`Cargo.toml`, `lib.rs`, `tauri.android.conf.json`, `platform.ts`, `src-tauri/gen/android`) | Biblioteca compartilhada (`staticlib`, `cdylib`, `rlib`) + `#[cfg_attr(mobile, tauri::mobile_entry_point)]`, configurações separadas preservando `app.chessforge.desktop` no Windows, `reqwest` com `rustls` no Android (`aarch64-linux-android`), `detectPlatformCapabilities` + `get_platform_info`, SAF (`import_lichess_puzzles_text`, `exportTextDocument`), `BUILD_ANDROID.md`, workflow `.github/workflows/android.yml` e compilação real de APKs `arm64-v8a` |
| Interface Mobile e Tabuleiro Pointer Events (`Board.tsx`, `MobileBottomNav.tsx`, `EvalBar.tsx`, `styles.css`, `App.tsx`) | Migração completa de HTML5 Drag-and-Drop para **Pointer Events** (tap-to-move, arraste com dedo, `pointercancel`, teclado e botão direito preservados), navegação inferior com gaveta tátil, retrato (barra de avaliação horizontal + tabuleiro largura total) e paisagem, safe areas (`viewport-fit=cover`), promoção tátil, botão Voltar (`popstate`) e status Offline |
| Engine Mobile e Ciclo de Vida (`engine.rs`, `mobile-engine.ts`, `EnginePanel.tsx`, `SettingsView.tsx`) | `AndroidNativeLibraryBackend` compatível com W^X/SELinux (`libstockfish.so` em `nativeLibraryDir`), perfis `Econômico`/`Equilibrado`/`Profundo`, pausa em segundo plano (`visibilitychange`/`pagehide`), redução térmica/bateria (`MobileThermalController`) e comparativo técnico WASM vs. NDK em [MOBILE.md](MOBILE.md) |
| ChessForge Academy, Adaptive Coach, Opening & Player Intelligence, Análise e Sync | Integralmente compartilhados entre Desktop e Android sobre SQLite v10 (`academy/*`, `coach/*`, `openings/*`, `intelligence/*`, `analysis/*`, `online/*`, `catalog.rs`) |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 22 testes aprovados em 5 arquivos (incluindo `mobile-engine.test.ts`).
- **`npm run test:e2e` (Playwright):** 14 fluxos aprovados no Microsoft Edge (incluindo `tests/mobile.spec.ts` em retrato 390×844 e paisagem 844×390).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 39 testes unitários + 24 testes de integração nativa real (63/63 aprovados; 2 testes Stockfish `--ignored` preservados).
- **Auditorias e empacotamento Windows + Android:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked), build Windows NSIS (`tauri.windows.conf.json`) e build real de APK Android `arm64-v8a` (`tauri.android.conf.json`).

## Limites conhecidos e pendências reais

- **Validação em emulador / dispositivo Android físico pendente (`adb devices` vazio neste ambiente):** a versão Android **não** deve ser considerada validada em hardware apenas pela compilação do APK; permanecem pendentes testes presenciais de instalação, abertura, SQLite entre reinícios, SAF nativo, `rustls` ao vivo, rotação física, memória/bateria e execução real de `libstockfish.so` em aparelho ARM64.
- **Stockfish embarcado no APK:** o APK padrão não inclui `libstockfish.so` (evitando redistribuição GPLv3 sem pacote-fonte correspondente); o guia de compilação NDK e obrigações GPLv3 está em [BUILD_ANDROID.md](BUILD_ANDROID.md) e [MOBILE.md](MOBILE.md).
- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz (aguardando decisão do proprietário) e validação manual do instalador NSIS em máquina Windows limpa.
