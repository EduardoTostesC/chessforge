# Fontes de dados

| Fonte | Uso | Situação |
| --- | --- | --- |
| PGN/FEN do usuário | Posição ou partida na mesa e arquivos PGN UTF-8 no catálogo local | Disponível |
| [Stockfish](https://github.com/official-stockfish/Stockfish/releases) | Análise de posição via processo UCI local | Disponível mediante seleção do executável |
| [Chess.com Published Data API](https://www.chess.com/news/view/published-data-api) | Importação de partidas por lista pública de arquivos mensais | Disponível |
| [API Lichess](https://lichess-org.github.io/api/#tag/Games/operation/apiGamesUser) | Exportação de partidas públicas concluídas em NDJSON com PGN | Disponível |
| [Base aberta Lichess](https://database.lichess.org/#puzzles) e [projeto do exportador](https://github.com/lichess-org/database) | Puzzles sob CC0 | Fase 3 |
| [Lichess chess-openings](https://github.com/lichess-org/chess-openings) | Nomes ECO e linhas de abertura | Fase 4 |

O Chess.com reaproveita meses concluídos antes do mês anterior ao atual. Para meses recentes, usa `ETag` e `Last-Modified` quando presentes. A releitura completa consulta os arquivos antigos novamente. [Chess.com Published Data API](https://www.chess.com/news/view/published-data-api)

O Lichess usa uma janela sobreposta de sete dias antes do último limite temporal consultado. Partidas antigas que terminarem fora dessa janela podem exigir releitura completa, especialmente em partidas por correspondência. O limite só avança após concluir o fluxo. Em HTTP 429, o aplicativo aguarda ao menos um minuto ou o prazo superior informado pelo servidor. [Operação de exportação Lichess](https://github.com/lichess-org/api/blob/master/doc/specs/tags/games/api-games-user-username.yaml) · [Lichess API Tips](https://lichess.org/page/api-tips)

Na importação futura de puzzles do Lichess, o primeiro lance registrado deve ser aplicado ao FEN de origem antes de exibir a posição ao jogador.
