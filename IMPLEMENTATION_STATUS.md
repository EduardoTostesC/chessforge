# Estado da implementação

## ChessForge — Preparação Competitiva Pro (`feat/competitive-prep-pro`)

Sobre todas as entregas anteriores (Windows `0.4.1`, perfis/sync, análise persistente `cf-eval-v1`, **Player Intelligence** `cf-intel-v1`, **Opening Intelligence**, **Academy / Adaptive Coach** `cf-coach-v1`, **Android Tauri 2** e **Backup Portátil `cf-backup-v1`**), este incremento entrega a **Fase 6 — Preparação Competitiva Pro** sobre o schema SQLite **v11**, preservando 100% do núcleo offline e restrição explícita ao estudo e preparação prévia.

| Área | Implementado e verificado |
| --- | --- |
| Banco Profissional (`pro_db.rs`, migração v11) | Indexação incremental de posições (hash 64-bit + verificação exata `pos_key` contra colisões), estrutura de peões (`pawn_hash` + `pawn_key`), sequências de lances SAN/UCI (prefixo e subsequência), aberturas CC0, busca textual **SQLite FTS5** (`unicode61 remove_diacritics 2`), filtros combináveis, paginação por cursor e benchmark real com 1.500 partidas / 16.500 posições (`6 ms` posicional, `2 ms` FTS5 em debug) |
| Preparação para Torneios e Adversários (`tournaments.rs`, `opponents.rs`) | Cadastro de torneios, plano pré-torneio automático em 6 frentes com checklist/progresso e revisão pós-rodada; perfis de adversários com importação isolada (`ownership='opponent'`, 0 contaminação em estatísticas pessoais), repertório por cor/modalidade, desvios recorrentes, padrões observáveis, IC 95% de Wilson e avisos explícitos de amostra pequena/incerteza |
| Múltiplas Engines UCI, Syzygy Local e Relatórios (`engines_hub.rs`, `syzygy.rs`, `reports.rs`, `CompetitivePrepView.tsx`) | Cadastro de múltiplas engines UCI (Windows) com perfis de recursos, comparação lado a lado (consenso/dispersão) e sparring com `UCI_LimitStrength`/`UCI_Elo`/`Skill Level`; inventário Syzygy validado por magic bytes (`.rtbw`/`.rtbz`, pacotes compactos 3–4 / 3–5 / 6 / 7 seletivo sem exigir 7 peças completas) + consulta diferenciando WDL, DTZ, mate e regra dos 50 lances (`CursedWin`/`BlessedLoss`) mantendo 0 dependências GPL no binário; 7 relatórios exportáveis (MD/HTML/JSON) com data, filtros, cobertura, metodologia, fonte e política de jogo limpo |
| Backup Portátil e Intercâmbio (`src-tauri/src/backup/*`, `BackupPanel.tsx`, [BACKUP_FORMAT.md](BACKUP_FORMAT.md)) | Formato versionado `.cfbackup` (`cf-backup-v1`, schema v6–v11) com snapshot consistente SQLite Online Backup API, criptografia opcional Argon2id + XChaCha20-Poly1305 com AAD, modos `import`/`merge`/`restore` com confirmação explícita e `.pre-restore.bak` |
| Fundação Android, Interface Mobile, Academy, Adaptive Coach, Opening & Player Intelligence | Integralmente preservados e compatíveis no mesmo repositório Tauri 2 (`tauri.windows.conf.json` e `tauri.android.conf.json`) |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 22 testes aprovados em 5 arquivos.
- **`npm run test:e2e` (Playwright):** 16 fluxos aprovados no Microsoft Edge (incluindo `tests/proprep.spec.ts`, `tests/backup.spec.ts` e `tests/mobile.spec.ts`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 44 testes unitários + 38 testes de integração nativa real (82/82 aprovados, incluindo 7 testes + benchmark 1.500 partidas em `competitive_prep_pro.rs`; 2 testes Stockfish `--ignored` preservados).
- **Auditorias e empacotamento Windows + Android:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked), build Windows NSIS (`tauri.windows.conf.json`) e build real de APK Android `arm64-v8a` (`tauri.android.conf.json`).

## Limites conhecidos e pendências reais

- **Validação em emulador / dispositivo Android físico pendente (`adb devices` vazio neste ambiente):** a versão Android **não** deve ser considerada validada em hardware apenas pela compilação do APK; permanecem pendentes testes presenciais de instalação, abertura, SQLite entre reinícios, SAF nativo, `rustls` ao vivo, rotação física, memória/bateria e execução real de `libstockfish.so` em aparelho ARM64.
- **Stockfish embarcado no APK:** o APK padrão não inclui `libstockfish.so` (evitando redistribuição GPLv3 sem pacote-fonte correspondente); o guia de compilação NDK e obrigações GPLv3 está em [BUILD_ANDROID.md](BUILD_ANDROID.md) e [MOBILE.md](MOBILE.md).
- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz (aguardando decisão do proprietário) e validação manual do instalador NSIS em máquina Windows limpa.
