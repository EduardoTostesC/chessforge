# Engine UCI

A mesa executa o Stockfish indicado em **Configurações** como processo filho, sem shell (`CREATE_NO_WINDOW` no Windows). Cada uma das três predefinições limita profundidade, tempo, threads (automaticamente ajustadas ao máximo de núcleos disponíveis no host) e hash. Uma busca mantém a reserva exclusiva da engine até encerrar o processo. O fluxo é `uci → uciok → setoption → isready → readyok → position fen [moves ...] → go → bestmove → quit`.

- O backend valida a posição FEN, o histórico opcional de lances (`PositionHistory`) e os parâmetros antes de iniciar o processo. Os campos do FEN são enviados em uma única linha e passam por validação independente em Rust com `cozy-chess`.
- Quando há lances anteriores na sessão (incluindo linhas de exploração), o comando enviado é `position fen <root_fen> moves <uci...>`. Cada lance é reproduzido e validado em Rust, comparando os quatro campos posicionais resultantes com a FEN atual. Isso permite à engine reconhecer repetições anteriores à posição analisada.
- Na busca, o aplicativo aceita cancelamento (inclusive automático ao navegar ou alterar o tabuleiro) e aplica prazo máximo. Inicialização e prontidão têm prazos de 10 segundos cada.
- As linhas UCI são lidas em uma fila limitada com drenagem segura de linhas acima de 16 KiB. Em caso de cancelamento, timeout ou término normal, o backend envia `stop`/`quit` com breve janela de encerramento gracioso (~150 ms) antes de recorrer ao `kill()` no guardião Rust (`Drop`). O fechamento do aplicativo sinaliza cancelamento para a engine e para a sincronização online.
- O agregador `MultiPvTracker` preserva o snapshot completo mais profundo de variantes (evitando descartar PVs 2..N quando o tempo encerra uma iteração pela metade) e impede que avaliações parciais (`lowerbound`/`upperbound`) sobrescrevam pontuações exatas na mesma profundidade.
- Posições terminais (`depth 0 score mate 0` ou `depth 0 score cp 0` sem `pv`) são aceitas pelo parser e exibidas claramente na interface.
- São exibidos melhor lance, seta visual no tabuleiro, barra de avaliação vertical, variantes clicáveis em SAN, profundidade, nós, nós por segundo e barra visual WDL quando fornecidos.

[Orientação oficial para integração do Stockfish](https://official-stockfish.github.io/docs/stockfish-wiki/Developers.html) · [Dados UCI e WDL](https://official-stockfish.github.io/docs/stockfish-wiki/Useful-data.html)
