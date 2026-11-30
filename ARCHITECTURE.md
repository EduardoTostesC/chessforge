# Arquitetura

Tauri 2 hospeda o React no WebView2 do Windows. Vite empacota a interface e fontes localmente, TypeScript verifica os contratos e Tailwind fornece a base de estilos. Estado React local (protegido por `ErrorBoundary`) é suficiente nesta etapa. A interface distingue uma prévia em navegador da sessão nativa.

| Área | Caminho | Responsabilidade |
| --- | --- | --- |
| Apresentação | `src/components`, `src/App.tsx` | Navegação, visão geral (`OverviewView`), tabuleiro e peças Staunton SVG (`Board`, `ChessPiece`), barra de avaliação (`EvalBar`), faixas de jogadores/material (`PlayerStrip`), histórico com linha de exploração (`MoveHistory`), painel da engine (`EnginePanel`), catálogo (`GameCatalog`), sincronização (`OnlineSync`), diálogos e `ErrorBoundary` |
| Domínio | `src/domain` | Validação PGN/FEN (`chess.ts`), saldo material e capturas (`material.ts`), normalização/proporção de avaliações (`evaluation.ts`), extração/formatação de metadados de catálogo (`catalog.ts`) e divisão streaming de PGN (`pgn-stream.ts`) |
| Infraestrutura frontend | `src/infrastructure` | Comandos tipados Tauri (`desktop.ts`), orquestração de importação local (`import-catalog.ts`), sincronização online (`sync.ts`) e Web Workers (`pgn-import.worker.ts`, `remote-validation.worker.ts`) |
| Entrada nativa | `src-tauri/src/main.rs` | Comandos Tauri IPC, execução off-thread (`spawn_blocking`) e encerramento coordenado de `EngineSlot` e `SyncState` |
| Persistência e catálogo | `src-tauri/src/persistence.rs`, `src-tauri/src/catalog.rs`, `src-tauri/migrations` | Conexão SQLite WAL, migrações v1–v4, normalização sem acentos, busca multi-termo, exclusão e agregação de visão geral |
| Sincronização online | `src-tauri/src/online/*` | Cliente HTTPS (`http.rs`), provedores Chess.com e Lichess (`providers.rs`), checkpoints/cooldowns (`storage.rs`) e coordenação com Web Worker (`mod.rs`) |
| Engine | `src-tauri/src/engine.rs` | Validação independente de FEN e histórico UCI (`cozy-chess`), ciclo de vida do processo Stockfish, agregação `MultiPvTracker` e cancelamento |

O tabuleiro React usa CSS e **peças Staunton vetoriais SVG originais** (`src/components/ChessPiece.tsx`) com as regras do `chess.js`, eliminando artefatos de rasterização de fontes Unicode em diferentes escalas DPI do Windows e reduzindo o pacote empacotado. O tabuleiro suporta clique, arraste na casa inteira, promoção acessível, indicador de captura em *en passant*, seta do melhor lance/preview da engine e setas/marcações manuais com botão direito.

A persistência e a leitura UCI são executadas em tarefas bloqueantes gerenciadas pelo runtime Tauri. O domínio reconstrói o tabuleiro até o cursor (incluindo linhas de exploração temporárias sem alterar o PGN original) para reconhecer repetição e enviar o histórico UCI completo ao Stockfish.

O catálogo lê arquivos PGN em um Web Worker (`pgn-import.worker.ts`) com controle de limite em bytes UTF-8 reais, separação de registros sem lances e recuperação após aspas abertas em cabeçalhos. O worker valida cada partida com `chess.js` e aguarda confirmação antes do próximo lote. Rust revalida os lances com `cozy-chess` e grava o lote em transação SQLite. O catálogo consulta páginas de 30 partidas (com contagem total em snapshot transacional `Deferred`) e carrega o PGN completo somente ao abrir uma partida.

O módulo Rust `online` mantém uma sincronização ativa por processo e realiza as requisições HTTPS. O Chess.com é processado um arquivo mensal por vez e o Lichess por registro NDJSON. Antes de acionar o worker `remote-validation.worker.ts`, Rust pré-filtra IDs já existentes em `game_sources` para evitar validação redundante. Erros de validação em partidas individuais são isolados como `rejected` sem interromper o lote. O cancelamento e o fechamento do aplicativo (`ExitRequested`/`Exit`) interrompem espera e rede e aguardam a transação SQLite em andamento via `SyncState::shutdown()`.

[Tauri IPC](https://v2.tauri.app/develop/calling-rust/) · [chess.js](https://jhlywa.github.io/chess.js/) · [SQLite PRAGMA](https://www.sqlite.org/pragma.html) · [Estratégia Mobile](MOBILE.md)
