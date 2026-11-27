# Requisitos

A especificação original descreve uma estação local de treinamento competitivo de xadrez. Esta primeira entrega cobre xadrez clássico, dados locais e uso pós-partida.

| Requisito inicial | Critério verificável |
| --- | --- |
| Interface Windows | Abrir a mesa em português brasileiro. Acessar visão geral, análise e configurações. |
| Tabuleiro | Aceitar lances legais por clique ou arraste, escolher promoção e acompanhar posição inicial e histórico. |
| Notação | Importar uma partida PGN ou posição FEN, validar a linha principal e conseguir exportar PGN e FEN. |
| Engine | Selecionar Stockfish local, analisar a posição exibida com limites de recursos e cancelar a busca. |
| Persistência | Salvar e recuperar uma sessão e preferências em SQLite após reabrir o aplicativo. |
| Build | Executar testes em Windows x64 e empacotar o aplicativo com NSIS. |

Indicadores futuros exigem amostras reais, origem e metodologia. Dados pessoais permanecem no computador por padrão. A assistência da engine é destinada ao estudo de posições e partidas concluídas.
