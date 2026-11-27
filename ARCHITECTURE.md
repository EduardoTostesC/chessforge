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

A persistência e a leitura UCI são executadas em tarefas bloqueantes gerenciadas pelo runtime Tauri. O domínio reconstrói o tabuleiro até o cursor para reconhecer repetição. A escala inicial é uma sessão PGN de até 256 KiB. A etapa de importação em massa precisará de um pipeline nativo incremental e consultas paginadas.

[Tauri IPC](https://v2.tauri.app/develop/calling-rust/) · [chess.js](https://jhlywa.github.io/chess.js/) · [SQLite PRAGMA](https://www.sqlite.org/pragma.html)
