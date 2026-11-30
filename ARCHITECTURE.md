# Arquitetura

Tauri 2 hospeda o React 19 no WebView2 do Windows. Vite empacota a interface e fontes localmente, TypeScript verifica os contratos e o CSS customizado (`src/styles.css`, com Preflight do Tailwind 4) define os temas claro e escuro. Estado React local (protegido por `ErrorBoundary`) coordena a mesa e as telas administrativas. A interface distingue uma prévia em navegador da sessão nativa.

| Área | Caminho | Responsabilidade |
| --- | --- | --- |
| Apresentação | `src/components`, `src/App.tsx` | Navegação, visão geral (`OverviewView`), tabuleiro e peças Staunton SVG (`Board`, `ChessPiece`), barra de avaliação (`EvalBar`), faixas de jogadores/material (`PlayerStrip`), histórico com linha de exploração (`MoveHistory`), painel da engine (`EnginePanel`), catálogo com filtros combináveis (`GameCatalog`), perfis/contas/sincronização/histórico/rejeitadas/tombstones (`OnlineSync`), configurações com sync ao abrir (`SettingsView`), diálogos e `ErrorBoundary` |
| Domínio | `src/domain` | Validação PGN/FEN e scanner de variantes/anotações (`chess.ts`), saldo material (`material.ts`), normalização/proporção de avaliações (`evaluation.ts`), metadados/formatação de catálogo e controles de tempo (`catalog.ts`) e divisão streaming de PGN (`pgn-stream.ts`) |
| Infraestrutura frontend | `src/infrastructure` | Comandos tipados Tauri (`desktop.ts`), orquestração de importação PGN com classificação (`import-catalog.ts`), sincronização online (`sync.ts`) e Web Workers (`pgn-import.worker.ts`, `remote-validation.worker.ts`) |
| Entrada nativa | `src-tauri/src/lib.rs`, `src-tauri/src/main.rs` | Biblioteca Rust compartilhada entre executável e testes de integração nativa, comandos Tauri IPC off-thread (`spawn_blocking`) e encerramento single-shot (`AtomicBool`) de `EngineSlot` e `SyncState` |
| Normalização e Perfis | `src-tauri/src/normalization.rs`, `src-tauri/src/profiles.rs` | Classificação transparente de modalidades (`Classical`..`Unknown`), parsing de controles de tempo simples/compostos, extração de `[%clk]`/aberturas/datas/URLs, perfis locais, vínculo de múltiplas contas e reconciliação automática de propriedade/cor |
| Persistência e catálogo | `src-tauri/src/persistence.rs`, `src-tauri/src/catalog.rs`, `src-tauri/migrations` | Conexão SQLite WAL, migrações não destrutivas v1–v6, normalização sem acentos, deduplicação segura, tombstones restauráveis, filtros combináveis e paginação estável por keyset cursor |
| Sincronização online | `src-tauri/src/online/*` | Cliente HTTPS (`http.rs`), provedores Chess.com e Lichess com modos incremental/completo/reconciliação/ao abrir (`providers.rs`), checkpoints/histórico `sync_runs`/rejeitadas `sync_rejected_games`/cooldowns (`storage.rs`) e coordenação com Web Worker (`mod.rs`) |
| Engine | `src-tauri/src/engine.rs` | Validação independente de FEN e histórico UCI (`cozy-chess`), processo Stockfish com Windows Job Object (`KILL_ON_JOB_CLOSE`), drenagem de pipe, `MultiPvTracker` e cancelamento |

### Fluxos críticos de dados

1. **Importação PGN local (`pgn-import.worker.ts` → `catalog::import`):** o Web Worker divide arquivos UTF-8 estritos respeitando 256 KiB por registro, valida via `chess.js` e envia lotes de até 40 partidas / 1 MiB. O Rust revalida via `cozy-chess`, aplica classificação automática por conta vinculada (ou classificação escolhida pelo usuário), normaliza modalidade/tempo/relógios/datas e grava em transação `Immediate`.
2. **Sincronização pública (`online/*` ↔ `remote-validation.worker.ts` → `catalog::import_remote`):** mantém uma execução ativa por processo, registra histórico em `sync_runs`, pré-filtra IDs ativos e tombstones antes do worker, isola linhas NDJSON/PGNs inválidos em `sync_rejected_games` (com opção de nova tentativa), identifica automaticamente `ownership` e `player_color` conforme `player_accounts`, e só confirma checkpoints após commit SQLite.
3. **Atualização ao abrir:** quando `application_settings.sync_on_startup = 1`, `App.tsx` sincroniza sequencialmente em segundo plano as contas vinculadas com `auto_sync = 1` sem bloquear a mesa de análise.
4. **Consultas de catálogo (`catalog::list`):** executam contagem e página de 30 registros na mesma transação `Deferred`, combinando filtros sobre índices SQLite e paginando via keyset cursor determinístico `(sortValue, id)`.

[Tauri IPC](https://v2.tauri.app/develop/calling-rust/) · [chess.js](https://jhlywa.github.io/chess.js/) · [SQLite PRAGMA](https://www.sqlite.org/pragma.html) · [Estratégia Mobile](MOBILE.md)
