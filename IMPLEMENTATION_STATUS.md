# Estado da implementação

## ChessForge — Academy + Adaptive Coach + Opening Intelligence + Player Intelligence (`feat/academy-adaptive-coach`)

Sobre os marcos anteriores (baseline `0.4.1`, perfis/histórico pessoal, análise persistente `cf-eval-v1`, **Player Intelligence** `cf-intel-v1` e **Opening Intelligence** `lichess-eco-48a8c0e-v1` + `fsrs-5-v1`), este incremento entrega a **ChessForge Academy** e o **ChessForge Adaptive Coach (`cf-coach-v1`)**, fechando o ciclo completo de diagnóstico → exercícios verificados → prática ativa → planejamento adaptativo offline.

| Área | Implementado e verificado |
| --- | --- |
| ChessForge Academy (`src-tauri/src/academy/*`, SQLite v10, `AcademyView.tsx`) | Importação streaming incremental (`.csv` e `.csv.zst` via `ruzstd` MIT) da base aberta Lichess CC0 (arquivo local ou subconjunto remoto limitado, aplicando `Moves[0]` ao FEN antes da apresentação), currículo didático original ChessForge sem cópia comercial (`curriculum.rs`), gerador de exercícios das próprias partidas com os 7 critérios de verificação (`generator.rs`), laboratórios (Tática, Cálculo sem mover peças, Finais, Defesa, Conversão de vantagens, Partidas próprias, Revisões espaçadas FSRS-5), avaliação completa (acerto, erro, tempo, tentativas, dicas, dificuldade, alternativas equivalentes e retenção) e prática contra Stockfish a partir de posições específicas (`evaluator.rs`) |
| ChessForge Adaptive Coach (`src-tauri/src/coach/mod.rs`, SQLite v10, `AdaptiveCoachView.tsx`) | Perfil configurável (tempo diário, dias de treino, modalidade competitiva, objetivo sem promessa de rating, próximo torneio, preferências de estudo e metas semanais), alocação matemática `cf-coach-v1` baseada em recorrência/gravidade/confiança/backlog FSRS-5/torneio, rotinas diárias, semanais e marcos mensais, adaptação automática após novas partidas/erros/revisões, registro de sessões e relatório de evolução e aderência |
| ChessForge Opening Intelligence e FSRS-5 (`src-tauri/src/openings/*`, SQLite v9, `OpeningIntelligence.tsx`) | Base oficial CC0 `lichess-org/chess-openings` verificada por SHA-256 (3.865 linhas), identificação por lances e transposição com normalização legal de *en passant*, explorador local, árvore de repertório persistente com PGN aninhado `(...)` e treino ativo FSRS-5 |
| ChessForge Player Intelligence (`src-tauri/src/intelligence/*`, SQLite v8, `PlayerIntelligence.tsx`) | Extração de características, detecção tática geométrica + PV, classificação multi-rótulo em 19 padrões, IC 95% de Wilson, separação de ratings Chess.com vs Lichess e prioridades explicáveis com encolhimento de amostra pequena |
| Engine UCI Persistente, Análise e Histórico Pessoal (`engine.rs`, `analysis/*`, `online/*`, `catalog.rs`) | Sessão Stockfish persistente (`EngineBackend`), streaming `Channel`, fila persistente, cache SHA-256, métricas `cf-eval-v1`, perfis locais, múltiplas contas e sincronização incremental |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 20 testes aprovados em 4 arquivos.
- **`npm run test:e2e` (Playwright):** 13 fluxos aprovados no Microsoft Edge (incluindo `tests/academy-coach.spec.ts`, `tests/openings.spec.ts`, `tests/intelligence.spec.ts`, `tests/review.spec.ts` e streaming `Channel`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 38 testes unitários + 24 testes de integração nativa real (`academy_and_coach.rs`, `opening_intelligence.rs`, `player_intelligence.rs`, `analysis_subsystem.rs`, `native_integration.rs`, `personal_history_sync.rs`).
- **Stockfish 19 oficial real (`cargo test --locked -- --ignored --nocapture`):** 2/2 testes aprovados com benchmarks reais documentados em [TESTING.md](TESTING.md).
- **Auditorias e empacotamento:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked) e build Windows NSIS (`npm run tauri -- build --bundles nsis`).

## Limites conhecidos e pendências reais

- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz e campo `license` nos manifestos (aguardando decisão do proprietário).
- **Verificações em ambiente externo pendentes:** execução manual da janela nativa WebView2 e do instalador NSIS em máquina Windows limpa, download ao vivo de subconjunto da base `database.lichess.org`, sincronização ao vivo contra APIs do Chess.com/Lichess e implementação do alvo mobile Android APK sobre `EngineBackend`.
- **Próximas fases do roadmap:** ferramentas profissionais (Zobrist/FTS5/Syzygy/backup na Fase 6) e alvo Mobile Android/iOS (Fase 7).
