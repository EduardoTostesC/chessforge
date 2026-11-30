# Estado da implementação

## ChessForge — Estabilização `0.4.1` + Evolução de Histórico Pessoal e Sincronização (`feat/personal-history-profiles-sync`)

Sobre a baseline estabilizada `0.4.1` ([AUDIT_REPORT.md](AUDIT_REPORT.md)), este incremento evolui o subsistema de importação, perfis locais, normalização de ritmos e catálogo para construir um histórico pessoal completo de partidas públicas e presenciais do jogador, sem reconstruir do zero a infraestrutura existente.

| Área | Implementado e verificado |
| --- | --- |
| Perfis e Contas Vinculadas | Perfis locais de jogadores (`player_profiles`), vínculo persistente de múltiplas contas Chess.com e Lichess ao mesmo perfil (`player_accounts`), detecção automática da cor (`white`/`black`), separação entre partidas `personal`, `reference` e `opponent`, e reconciliação automática ao adicionar/editar/remover contas |
| Sincronização Completa, Retomada e Reconciliação | Modos `incremental`, `full`, `reconcile` (reconsulta condicional `ETag`/`304` no Chess.com e janela de 90 dias no Lichess) e `startup` (atualização opcional ao abrir via `settings.syncOnStartup`), histórico persistido em `sync_runs` com botão **Retomar**, prioridade de Clássicas/Rápidas/Blitz mantendo todos os ritmos, isolamento de NDJSON/PGNs inválidos em `sync_rejected_games` com nova tentativa, e checkpoints confirmados somente após persistência SQLite |
| Normalização Transparente | Modalidade normalizada (`Classical`, `Rapid`, `Blitz`, `Bullet`, `UltraBullet`, `Correspondence`, `Unknown`) preservando `raw_modality`, `modality_method` (sem igualar critérios de Chess.com, Lichess e FIDE), controle de tempo bruto e normalizado (incluindo OTB composto `40/5400+30:1800+30` e preservação sem invenção para formatos desconhecidos), datas reais, abertura, término, URL original e relógios `[%clk]` em `clocks_json` |
| Catálogo, Filtros e Tombstones | Filtros combináveis por perfil, conta, propriedade, plataforma, modalidade, período, resultado absoluto e relativo ao jogador (`win`/`draw`/`loss`), cor, rating, abertura/ECO, adversário e status de análise; ordenação estável por data real da partida, rating ou importação com paginação keyset (`PageCursor`); tombstones com snapshot PGN em `deleted_game_sources` com restauração imediata ou liberação para reimportação |
| CI, Engine e Base `0.4.1` | Pipeline Windows x64 em 2 jobs com `@tauri-apps/cli@2.13.0` e `scripts/prepare-nsis-tools.ps1`; Windows Job Object anti-órfão no Stockfish, drenagem de pipe, scanner PGN preservando variantes/anotações, UTF-8 estrito, contraste WCAG AA e inventário de licenças de runtime em `licenses/` |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem avisos.
- **`npm test` (Vitest):** 19 testes aprovados em 4 arquivos (incluindo fixtures Chess.com/Lichess/PGN presencial composto).
- **`npm run test:e2e` (Playwright):** 9 fluxos aprovados no Microsoft Edge sobre `vite preview` (incluindo criação de perfil, vínculo de múltiplas contas, histórico de sincronizações e retomada após HTTP 429).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked`:** 23 testes unitários + 9 testes de integração nativa real (`native_integration.rs` + `personal_history_sync.rs`, cobrindo migração v5→v6, perfis/contas, filtros combináveis, arquivo mensal grande com 95 partidas, paginação keyset estável, rejeitadas com nova tentativa e restauração de tombstones).
- **Stockfish 19 oficial (`cargo test --locked -- --ignored`):** 2/2 testes aprovados.
- **Auditorias e empacotamento:** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked) e `npm run tauri -- build --bundles nsis` gerando `chessforge.exe` e `ChessForge_0.4.1_x64-setup.exe`.

## Limites conhecidos e pendências reais

- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz e campo `license` nos manifestos (aguardando decisão do proprietário).
- **Verificações externas pendentes:** teste de sincronização ao vivo contra APIs reais do Chess.com e Lichess (sujeito a rede/rate limit), execução do workflow remoto no GitHub Actions e teste manual do instalador NSIS + WebView2 em máquina Windows limpa.
- **Limitações dos provedores públicos:** apenas partidas públicas concluídas de xadrez clássico tradicional são acessíveis sem autenticação OAuth (detalhes em [DATA_SOURCES.md](DATA_SOURCES.md)).
- **Próximos passos da Fase 2:** engine Stockfish persistente com streaming via `Channel`, análise lance a lance com cache SQLite (v7), gráfico de avaliação e métrica de precisão ([ACCURACY_METRIC.md](ACCURACY_METRIC.md)).
