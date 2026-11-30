# Estado da implementação

## ChessForge 0.4.1 *(Candidata de estabilização e auditoria)*

A entrega candidata `0.4.1` realiza a auditoria técnica integral da base `0.4.0` e corrige todos os problemas críticos (P0), altos (P1) e médios (P2) relevantes antes de avançar para novas funcionalidades, estabelecendo uma baseline estável, testada nativamente e empacotável via NSIS. Consulte o relatório detalhado em [AUDIT_REPORT.md](AUDIT_REPORT.md).

| Área | Implementado e verificado |
| --- | --- |
| CI e Empacotamento Windows | `@tauri-apps/cli@2.13.0` (cache versionado `NSIS-3.13` + `nsis_tauri_utils-0.6.1` SHA-256), script `scripts/prepare-nsis-tools.ps1` com retentativa e dupla validação SHA-256/SHA-1, e workflow `.github/workflows/windows.yml` separado em `verify-and-compile` (binário diagnóstico) e `package-nsis` (instalador final) |
| Tabuleiro e Acessibilidade | Peças Staunton vetoriais SVG, contraste WCAG AA nas coordenadas das casas escuras (`5,55:1`), `aria-label` com destinos/capturas e contexto em `OverviewView`, focus trap e retorno de foco no modal de promoção, bloqueio de atalhos globais por trás do modal, suporte a `Shift+F`, fallback `100vh` antes de `100dvh` e `ErrorBoundary` alinhado ao tema ativo |
| Estudo, Histórico e PGN | Auto-scroll interno do `MoveHistory` corrigido via `getBoundingClientRect()` + `position: relative`; scanner PGN dedicado preservando variantes e anotações (`NAGs`, `;`, `%`); `NotationDialog` com decodificação UTF-8 estrita (`fatal: true`); parser streaming PGN corrigido para whitespace final e CR-only; clique em PV sempre abre **Linha de exploração** sem mutar o PGN |
| SQLite v5, Deduplicação e Tombstones | Migração v5 (`deleted_game_sources`) impedindo ressurreição de partidas sincronizadas excluídas (com reimportação manual PGN permitida); deduplicação com desambiguadores `UTCTime`/`StartTime`/`Link` e invariante relacional contra colapso de `external_id` da mesma plataforma; backfill multi-tag na mesma linha; validação estrita IPC de FEN, ratings (`10..=4000`) e workspace |
| Integrações | Sincronização Chess.com e Lichess com limites totais no stream NDJSON (`128 MiB` / `50.000` registros), pausa única em `HTTP 429`, tolerância a `/` final em URLs do Chess.com, concordância `"1 dia/lance"` e pré-filtro de tombstones |
| Stockfish e Ciclo de Vida | Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) contra processos órfãos, drenagem de pipe `stdout` no `quit_gracefully()`, encerramento gracioso também em falhas de handshake, cancelamento automático ao sair da aba Análise, teto de 128 opções/profundidades, validação sintática UCI nas PVs e guarda single-shot (`AtomicBool`) no shutdown em `src-tauri/src/lib.rs` |
| Testes e Licenças | 18 Vitest, 8 Playwright (Edge sobre `vite preview`), 21 unitários Rust, **5 testes de integração nativa real** (`src-tauri/tests/native_integration.rs`) e **2 testes reais com Stockfish 19**; `sha2 0.11.3` (0 vulnerabilidades, 0 yanked); avisos de terceiros de runtime completos em `licenses/` (incluindo `option-ext` MPL-2.0 e `icu_*` Unicode-3.0) |

Pontos de entrada do projeto em [src/App.tsx](src/App.tsx), [src-tauri/src/lib.rs](src-tauri/src/lib.rs), [src-tauri/src/main.rs](src-tauri/src/main.rs), [migrações SQLite](src-tauri/migrations/), [scripts/prepare-nsis-tools.ps1](scripts/prepare-nsis-tools.ps1) e [workflow Windows](.github/workflows/windows.yml).

## Verificações realizadas na 0.4.1

- **`npm ci` e `npm audit --audit-level=low`:** 0 vulnerabilidades.
- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem avisos.
- **`npm test` (Vitest):** 18 testes aprovados em 4 arquivos (`chess`, `evaluation`, `material`, `pgn-stream`).
- **`npm run test:e2e` (Playwright):** 8 fluxos aprovados no Microsoft Edge sobre `vite preview` (zero erros de console).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados sem avisos.
- **`cargo test --locked`:** 21 testes unitários + 5 testes de integração nativa real aprovados em `src-tauri/tests/native_integration.rs`.
- **Stockfish 19 oficial (`cargo test --locked -- --ignored`):** 2/2 testes aprovados (`stockfish_smoke` e `native_stockfish_workspace_and_analysis_integration`).
- **`cargo audit --file src-tauri/Cargo.lock`:** 0 vulnerabilidades, 0 crates yanked (3 avisos informativos fora do alvo Windows x64).
- **Empacotamento Windows NSIS (`npm run tauri -- build --bundles nsis` e `npm run tauri -- bundle --bundles nsis`):** gerou `chessforge.exe` (`14.220.800` bytes) e `ChessForge_0.4.1_x64-setup.exe` (`3.610.255` bytes) com dupla validação criptográfica das ferramentas NSIS.

## Limites conhecidos e pendências reais

- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz e campo `license` em `package.json`/`src-tauri/Cargo.toml` (aguardando decisão expressa do proprietário).
- **Validação em ambiente externo:** execução remota do workflow separado no GitHub Actions, teste manual da instalação NSIS e janela WebView2 em máquina Windows limpa e sincronização ao vivo contra APIs reais do Chess.com/Lichess.
- **Próxima evolução (Fase 2 → `0.5.0`):** evoluir `engine.rs` para sessão Stockfish persistente (`ucinewgame`) com streaming via Tauri `Channel`, análise lance a lance de partida completa com cache SQLite, gráfico de avaliação e métrica de precisão ([ACCURACY_METRIC.md](ACCURACY_METRIC.md)).
- **Expansão Mobile (Fase 7):** 7 pontos técnicos de compatibilidade Android APK catalogados em [MOBILE.md](MOBILE.md) e [AUDIT_REPORT.md](AUDIT_REPORT.md) (ambiente Android SDK/NDK não instalado nesta máquina).
