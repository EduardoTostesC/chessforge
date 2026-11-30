# Requisitos

A especificação original descreve uma estação local de treinamento competitivo de xadrez. A base inicial cobre Windows x64, xadrez clássico, dados locais e uso pós-partida, com arquitetura preparada para evolução futura para dispositivos móveis ([MOBILE.md](MOBILE.md)).

| Requisito base | Critério verificável | Situação |
| --- | --- | --- |
| Interface Windows | Abrir a mesa em português brasileiro. Acessar visão geral, análise, banco de partidas, integrações e configurações. | Atendido (`v0.4.0`) |
| Tabuleiro e estudo | Aceitar lances legais por clique ou arraste, escolher promoção, exibir material/capturas, acompanhar histórico com auto-scroll e explorar variantes sem perder o PGN original. | Atendido (`v0.4.0`) |
| Notação | Importar partida PGN (exigindo `SetUp "1"` com `FEN`) ou posição FEN, validar a linha principal e copiar/exportar PGN e FEN. | Atendido (`v0.4.0`) |
| Engine | Selecionar Stockfish local, analisar a posição com histórico de lances UCI, limites de recursos e cancelamento seguro. | Atendido (`v0.4.0`) |
| Persistência e catálogo | Salvar e recuperar sessão, preferências e banco de partidas com metadados em SQLite WAL (migrações v1–v4) após reabrir o aplicativo. | Atendido (`v0.4.0`) |
| Integrações públicas | Sincronizar partidas públicas concluídas de Chess.com e Lichess de forma incremental, com deduplicação e respeito a HTTP 429. | Atendido (`v0.4.0`) |
| Build | Executar testes em Windows x64 e empacotar o aplicativo com NSIS. | Atendido (`v0.4.0`) |
| Expansão Mobile *(Fase 7)* | Adaptar experiência local-first, tabuleiro tátil (*Pointer Events*), banco offline e engine compatível para Android e iOS em Tauri 2 Mobile. | Planejado ([MOBILE.md](MOBILE.md)) |

Indicadores futuros exigem amostras reais, origem e metodologia. Dados pessoais permanecem no dispositivo do usuário por padrão. A assistência da engine é destinada ao estudo de posições e partidas concluídas.
