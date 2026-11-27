# Fontes de dados

| Fonte | Uso | Situação |
| --- | --- | --- |
| PGN/FEN do usuário | Posição ou partida na mesa e arquivos PGN UTF-8 no catálogo local | Disponível |
| [Stockfish](https://github.com/official-stockfish/Stockfish/releases) | Análise de posição via processo UCI local | Disponível mediante seleção do executável |
| [Chess.com Published Data API](https://www.chess.com/news/view/published-data-api) | Importação de arquivos públicos concluídos | Fase 2 |
| [API Lichess](https://lichess-org.github.io/api/) | Importação incremental de partidas concluídas | Fase 2 |
| [Base aberta Lichess](https://database.lichess.org/#puzzles) e [projeto do exportador](https://github.com/lichess-org/database) | Puzzles sob CC0 | Fase 3 |
| [Lichess chess-openings](https://github.com/lichess-org/chess-openings) | Nomes ECO e linhas de abertura | Fase 4 |

Na importação de puzzles do Lichess, o primeiro lance registrado deve ser aplicado ao FEN de origem antes de exibir a posição ao jogador. Na sincronização de plataformas, ratings e modalidades serão mantidos por fonte.
