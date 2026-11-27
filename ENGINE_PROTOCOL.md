# Engine UCI

A mesa executa o Stockfish indicado em **Configurações** como processo filho, sem shell. Cada uma das três predefinições limita profundidade, tempo, threads e hash. Uma busca mantém a reserva exclusiva da engine até encerrar o processo. O fluxo é `uci → uciok → setoption → isready → readyok → position fen → go → bestmove`.

- O backend valida a posição e os parâmetros antes de iniciar o processo. Os campos do FEN são enviados em uma única linha e passam por um validador independente em Rust.
- Na busca, o aplicativo aceita cancelamento e aplica um prazo máximo. Inicialização e prontidão têm prazos de 10 segundos cada.
- As linhas UCI são lidas em uma fila limitada. Em caso de cancelamento ou timeout da busca, é enviado `stop`. O guardião Rust encerra e recolhe o processo mesmo se ele não responder. O fechamento do aplicativo sinaliza cancelamento.
- São exibidos melhor lance, variantes em SAN, profundidade, nós, nós por segundo e WDL quando fornecidos. O parser mantém as linhas da profundidade informada para a primeira variante.
- A posição é enviada como FEN independente. O histórico anterior à posição não é enviado à engine, portanto a busca não incorpora repetições anteriores à raiz.

[Orientação oficial para integração do Stockfish](https://official-stockfish.github.io/docs/stockfish-wiki/Developers.html) · [Dados UCI e WDL](https://official-stockfish.github.io/docs/stockfish-wiki/Useful-data.html)
