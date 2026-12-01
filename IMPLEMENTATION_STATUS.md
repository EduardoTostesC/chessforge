# Estado da implementação

## ChessForge — Opening Intelligence + Player Intelligence + Análise Profissional + Histórico Pessoal (`feat/opening-intelligence`)

Sobre a baseline `0.4.1` ([AUDIT_REPORT.md](AUDIT_REPORT.md)), perfis/histórico pessoal (`feat/personal-history-profiles-sync`), análise persistente (`feat/professional-analysis-engine`) e **Player Intelligence** (`feat/player-intelligence`), este incremento entrega o **ChessForge Opening Intelligence (`lichess-eco-48a8c0e-v1` + `fsrs-5-v1`)**, unindo exploração de aberturas com reconhecimento de transposições, repertório persistente editável e treino ativo com repetição espaçada FSRS-5.

| Área | Implementado e verificado |
| --- | --- |
| ChessForge Opening Intelligence e FSRS-5 (`src-tauri/src/openings/*`, SQLite v9, `OpeningIntelligence.tsx`) | Base oficial CC0 `lichess-org/chess-openings` verificada por SHA-256 (3.865 linhas `a.tsv`–`e.tsv`, commit `48a8c0e733facfdc9a3723fe882e51ec28014074`), identificação por lances e transposição com normalização legal de *en passant* (`book.rs`), explorador local com frequência/V-E-D/pontuação %/Wilson CI/aviso de amostra pequena/precisão/perda/ratings por plataforma/separação Clássicas-Rápidas-Blitz/desvios/erros recorrentes/partidas de referência/alertas de estudo (`explorer.rs`), árvore de repertório persistente em grafo acíclico com promoção, poda segura, comentários/marcações, referências e importação/exportação PGN aninhada `(...)` (`repertoire.rs`), e treino ativo **FSRS-5** (`fsrs.rs`, `training.rs`) aceitando alternativas equivalentes e integrando erros reais de abertura |
| ChessForge Player Intelligence (`src-tauri/src/intelligence/*`, SQLite v8, `PlayerIntelligence.tsx`) | Módulos separados de extração de características (`features.rs`), detecção tática geométrica + PV (`tactics.rs`), classificação multi-rótulo em 19 padrões com confiança e evidência (`classifier.rs`), indexação persistente (`indexer.rs`), agregação estatística com cobertura/incerteza/IC 95% de Wilson/evolução longitudinal/comparação consigo mesmo/separação de ratings Chess.com vs Lichess (`aggregator.rs`) e pontuação explicável de prioridade com encolhimento de amostra pequena `n/(n+5)` (`recommender.rs`) |
| Engine UCI Persistente e Análise Lance a Lance (`engine.rs`, `analysis/*`, SQLite v7) | Abstração multiplataforma `EngineBackend`/`EngineSession`, processo Stockfish persistente com Windows Job Object, streaming via Tauri `Channel` por `requestId`, fila persistente com pausa/retomada/preempção interativa, cache SHA-256 ciente de repetição/50 lances/NNUE, metodologia `cf-eval-v1`, tela `GameReview.tsx` e exportação de PGN anotado preservando o original |
| Histórico Pessoal, Perfis, Sync e Catálogo (`profiles.rs`, `normalization.rs`, `online/*`, `catalog.rs`) | Perfis locais, múltiplas contas Chess.com/Lichess, normalização transparente de modalidades/tempos OTB compostos, filtros combináveis, seleção em lote, paginação keyset estável, tombstones restauráveis e `sync_on_startup` |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 20 testes aprovados em 4 arquivos.
- **`npm run test:e2e` (Playwright):** 12 fluxos aprovados no Microsoft Edge (incluindo `tests/openings.spec.ts`, `tests/intelligence.spec.ts`, `tests/review.spec.ts` e streaming `Channel` em `tests/studio.spec.ts`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 36 testes unitários + 20 testes de integração nativa real (`opening_intelligence.rs`, `player_intelligence.rs`, `analysis_subsystem.rs`, `native_integration.rs`, `personal_history_sync.rs`).
- **Stockfish 19 oficial real (`cargo test --locked -- --ignored --nocapture`):** 2/2 testes aprovados com benchmarks reais documentados em [TESTING.md](TESTING.md).
- **Auditorias e empacotamento:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked) e build Windows NSIS (`npm run tauri -- build --bundles nsis`).

## Limites conhecidos e pendências reais

- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz e campo `license` nos manifestos (aguardando decisão do proprietário).
- **Verificações em ambiente externo pendentes:** execução manual da janela nativa WebView2 e do instalador NSIS em máquina Windows limpa, sincronização ao vivo contra APIs reais do Chess.com/Lichess e implementação do alvo mobile Android APK sobre `EngineBackend`.
- **Próximas fases do roadmap:** geração automática de exercícios táticos das demais evidências + puzzles CC0 (Fase 3), plano/calendário de treinamento (restante da Fase 5) e alvo Mobile Android/iOS (Fase 7).
