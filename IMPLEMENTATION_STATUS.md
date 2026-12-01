# Estado da implementação

## ChessForge — Player Intelligence + Análise Profissional + Histórico Pessoal (`feat/player-intelligence`)

Sobre a baseline `0.4.1` ([AUDIT_REPORT.md](AUDIT_REPORT.md)), a evolução de perfis/histórico pessoal (`feat/personal-history-profiles-sync`) e o subsistema profissional de análise persistente (`feat/professional-analysis-engine`), este incremento entrega o **ChessForge Player Intelligence (`cf-intel-v1`)**, um sistema local e verificável de diagnóstico enxadrístico apoiado exclusivamente nas partidas reais e análises Stockfish do jogador.

| Área | Implementado e verificado |
| --- | --- |
| ChessForge Player Intelligence (`src-tauri/src/intelligence/*`, SQLite v8, `PlayerIntelligence.tsx`) | Módulos separados de extração de características (`features.rs`), detecção tática geométrica + PV (`tactics.rs`), classificação multi-rótulo em 19 padrões com confiança e evidência (`classifier.rs`), indexação persistente (`indexer.rs`), agregação estatística com cobertura/incerteza/IC 95% de Wilson/evolução longitudinal/comparação consigo mesmo/separação de ratings Chess.com vs Lichess (`aggregator.rs`) e pontuação explicável de prioridade com encolhimento de amostra pequena `n/(n+5)` (`recommender.rs`). Dashboard interativo com filtros combináveis, tendências, deficiências priorizadas, pontos fortes e drill-down direto até a partida e lance exatos na tela de Revisão |
| Engine UCI Persistente e Análise Lance a Lance (`engine.rs`, `analysis/*`, SQLite v7) | Abstração multiplataforma `EngineBackend`/`EngineSession`, processo Stockfish persistente com Windows Job Object, streaming via Tauri `Channel` por `requestId`, fila persistente com pausa/retomada/preempção interativa, cache SHA-256 ciente de repetição/50 lances/NNUE, metodologia `cf-eval-v1`, tela `GameReview.tsx` com gráfico interativo, momentos críticos, alternativas exploráveis, relógios e exportação de PGN anotado preservando o original |
| Histórico Pessoal, Perfis, Sync e Catálogo (`profiles.rs`, `normalization.rs`, `online/*`, `catalog.rs`) | Perfis locais, múltiplas contas Chess.com/Lichess, normalização transparente de modalidades/tempos OTB compostos, filtros combináveis, seleção em lote, paginação keyset estável, tombstones restauráveis e `sync_on_startup` |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 20 testes aprovados em 4 arquivos.
- **`npm run test:e2e` (Playwright):** 11 fluxos aprovados no Microsoft Edge (incluindo `tests/intelligence.spec.ts`, `tests/review.spec.ts` e streaming `Channel` em `tests/studio.spec.ts`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 31 testes unitários + 16 testes de integração nativa real (`player_intelligence.rs`, `analysis_subsystem.rs`, `native_integration.rs`, `personal_history_sync.rs`).
- **Stockfish 19 oficial real (`cargo test --locked -- --ignored --nocapture`):** 2/2 testes aprovados com benchmarks reais documentados em [TESTING.md](TESTING.md).
- **Auditorias e empacotamento:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked) e build Windows NSIS (`npm run tauri -- build --bundles nsis`).

## Limites conhecidos e pendências reais

- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz e campo `license` nos manifestos (aguardando decisão do proprietário).
- **Verificações em ambiente externo pendentes:** execução manual da janela nativa WebView2 e do instalador NSIS em máquina Windows limpa, sincronização ao vivo contra APIs reais do Chess.com/Lichess e implementação do alvo mobile Android APK sobre `EngineBackend`.
- **Próximas fases do roadmap:** geração automática de exercícios táticos das próprias evidências + puzzles CC0 (Fase 3), explorador de aberturas/árvore persistente/FSRS (Fase 4), plano/calendário de treinamento (restante da Fase 5) e alvo Mobile (Fase 7).
