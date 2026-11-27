# Arquitetura

Tauri 2 hospeda o React no WebView2 do Windows. Vite empacota a interface e fontes localmente, TypeScript verifica os contratos e Tailwind fornece a base de estilos. Estado React local é suficiente nesta etapa. A interface distingue uma prévia em navegador da sessão nativa.

| Área | Caminho | Responsabilidade |
| --- | --- | --- |
| Apresentação | `src/components`, `src/App.tsx` | Navegação, tabuleiro, diálogos, histórico e painel de análise |
| Domínio | `src/domain` | Validação PGN/FEN, execução de lances, reprodução e perspectiva de avaliações |
| Interface nativa | `src/infrastructure/desktop.ts`, `src-tauri/src/main.rs` | Comandos tipados entre a interface e Rust |
| Persistência | `src-tauri/src/persistence.rs`, `src-tauri/migrations` | Operações e migrações SQLite |
| Engine | `src-tauri/src/engine.rs` | Validação nativa, ciclo de vida do processo e leitura do protocolo UCI |

O tabuleiro React usa CSS e glifos de xadrez locais do Noto, com as regras do chess.js. Uma avaliação inicial de chessboard.js e Chessground considerou suporte a arraste e licenciamento. A implementação própria mantém integração direta com React e permite controle de foco, cliques e promoção sem adicionar uma dependência de tabuleiro. [chessboard.js](https://github.com/oakmac/chessboardjs) · [Chessground](https://github.com/lichess-org/chessground)

A persistência e a leitura UCI são executadas em tarefas bloqueantes gerenciadas pelo runtime Tauri. O domínio reconstrói o tabuleiro até o cursor para reconhecer repetição.

O catálogo lê o arquivo PGN em um Web Worker. O worker identifica cada partida, valida a linha principal com chess.js e aguarda a confirmação de gravação antes de emitir o próximo lote. Rust revalida os lances com cozy-chess e grava o lote em uma transação SQLite. O catálogo consulta páginas de 30 partidas e carrega o PGN completo somente ao abrir uma delas. A sessão e cada partida aceitam até 256 KiB de PGN.

O módulo Rust `online` mantém uma sincronização ativa por processo e realiza as requisições HTTPS. O Chess.com é processado um arquivo mensal de cada vez. O fluxo NDJSON do Lichess é lido por registro. Um canal Tauri envia lotes ao worker de validação de PGN. A resposta retorna pelo IPC vinculada à execução e ao lote. A origem e os metadados são fornecidos diretamente por Rust, que revalida os lances e grava partidas e origens na mesma transação.

As marcações de sincronização avançam depois da gravação da unidade completa. Uma interrupção pode exigir releitura de um mês do Chess.com ou do intervalo do Lichess desde a última execução concluída. As chaves no SQLite permitem repetir a importação. O cancelamento interrompe espera e leitura de rede e aguarda a gravação SQLite que já começou.

[Tauri IPC](https://v2.tauri.app/develop/calling-rust/) · [chess.js](https://jhlywa.github.io/chess.js/) · [SQLite PRAGMA](https://www.sqlite.org/pragma.html)
