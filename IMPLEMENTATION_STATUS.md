# Estado da implementação

## ChessForge — Subsistema Profissional de Análise Enxadrística (`feat/professional-analysis-engine`)

Sobre a baseline `0.4.1` ([AUDIT_REPORT.md](AUDIT_REPORT.md)) e a evolução de histórico pessoal/perfis/sincronização (`feat/personal-history-profiles-sync`), este incremento conclui a **Fase 2** entregando engine Stockfish UCI persistente com streaming via Tauri `Channel`, análise lance a lance em fila persistente com cache ciente de repetição/50 lances, metodologia formal `cf-eval-v1` de métricas/precisão e tela completa de revisão com exportação de PGN anotado.

| Área | Implementado e verificado |
| --- | --- |
| Engine UCI Persistente (`src-tauri/src/engine.rs`) | Abstração independente de plataforma `EngineBackend` + `EngineSession` preparada para mobile; processo Stockfish persistente no Windows (`DesktopProcessBackend` + Windows Job Object `KILL_ON_JOB_CLOSE`); diff mínimo de `setoption`, `ucinewgame`, detecção de rede NNUE, prioridade interativa preemptiva sobre fila de fundo, recuperação automática após crash/timeout, descarte de respostas obsoletas via `requestId` monotônico e streaming por Tauri `Channel<AnalysisStreamEvent>` |
| Análise Lance a Lance, Fila e Cache (`src-tauri/src/analysis/*`, SQLite v7) | Análise de partida única, lote selecionado e todas as não avaliadas; fila persistente (`analysis_queue_jobs`) priorizando partidas recentes com pausa/retomada/cancelamento e recuperação automática após reinício; cache persistente (`position_eval_cache`) chaveado por SHA-256 sobre 4 campos da FEN + `halfmove_clock` exato + `history_fingerprint` do segmento irreversível + engine + NNUE + opções + orçamento + `cf-eval-v1`; reprocessamento opcional por mudança de engine/perfil/algoritmo e tetos configuráveis de CPU/Hash |
| Métricas e Precisão (`cf-eval-v1`, [ACCURACY_METRIC.md](ACCURACY_METRIC.md)) | Inversão correta de perspectiva, probabilidade esperada logística inspirada no Lichess, WDL auxiliar, tratamento separado de mates e posições terminais, ACPL (com tamanho da amostra `n`), precisão individual ponderada por volatilidade + média harmônica, categorias objetivas (`Melhor`, `Bom`, `Imprecisão`, `Erro`, `Capivarada`, `Incompleto` — sem "brilhante" automático), guarda de orçamentos/profundidades incompatíveis, baixa confiança e cobertura percentual |
| Tela de Revisão e Catálogo em Lote (`GameReview.tsx`, `GameCatalog.tsx`, `SettingsView.tsx`) | Gráfico interativo SVG de avaliação, navegação para momentos críticos, cards de precisão/ACPL/categorias por jogador, alternativas MultiPV exploráveis sem mutar a partida original, motivos objetivos, relógios `[%clk]` e tempo gasto por lance, exportação de PGN anotado preservando o PGN original, seleção em lote no catálogo e limites de threads/hash em Configurações |
| Histórico Pessoal, Perfis, Sync e Base `0.4.1` | Preservados integralmente: perfis locais, múltiplas contas Chess.com/Lichess, normalização de modalidades/tempos OTB compostos, filtros combináveis, paginação keyset estável, tombstones restauráveis, CI separado e inventário de licenças |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 20 testes aprovados em 4 arquivos.
- **`npm run test:e2e` (Playwright):** 10 fluxos aprovados no Microsoft Edge (incluindo `tests/review.spec.ts` e streaming `Channel` com descarte de evento obsoleto em `tests/studio.spec.ts`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 31 testes unitários + 13 testes de integração nativa real (`analysis_subsystem.rs`, `native_integration.rs`, `personal_history_sync.rs`).
- **Stockfish 19 oficial real (`cargo test --locked -- --ignored --nocapture`):** 2/2 testes aprovados com benchmarks reais medidos em AMD Ryzen 7 5700X / 31,89 GiB RAM (detalhes em [TESTING.md](TESTING.md)).
- **Auditorias e empacotamento:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked) e `npm run tauri -- build --bundles nsis`.

## Limites conhecidos e pendências reais

- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz e campo `license` nos manifestos (aguardando decisão do proprietário).
- **Verificações em ambiente externo pendentes:** execução manual da janela nativa WebView2 e do instalador NSIS em máquina Windows limpa, sincronização ao vivo contra Chess.com/Lichess e implementação futura do backend mobile Android/iOS sobre `EngineBackend`.
- **Próximas fases do roadmap:** Academia/tática a partir dos próprios erros (Fase 3), explorador de aberturas/árvore persistente/FSRS (Fase 4), treinador adaptativo (Fase 5) e alvo Mobile Android APK (Fase 7).
