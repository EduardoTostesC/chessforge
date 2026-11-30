# Histórico de versões

## 0.4.0

- Mesa de análise elevada para uso enxadrístico: peças Staunton vetoriais SVG (removendo a dependência de glifos Noto), barra de avaliação vertical, faixas de jogadores com peças capturadas e saldo material, seta do melhor lance/preview no tabuleiro, marcações e setas táticas com botão direito e barra visual WDL.
- Linha de exploração temporária não destrutiva no meio de qualquer partida ou PGN com variantes, PVs clicáveis na engine, análise automática opcional ao navegar, atalhos de teclado (`Home`, `End`, `↑`, `↓`, `F`), auto-scroll interno do histórico e cópia direta de PGN/FEN.
- Banco de partidas com migração SQLite v4 (backfill automático de ECO, ratings e controle de tempo de `game_sources` e cabeçalhos PGN locais), busca multi-termo tolerante a acentos, filtro por origem, contagem total em snapshot transacional e exclusão segura em dois passos.
- Nova tela de **Visão geral** com resumo real do estudo, totais do catálogo por origem, status do Stockfish e partidas recentes em um clique.
- Endurecimento de engenharia: envio de histórico completo de lances UCI (`position fen ... moves ...`) validado por `cozy-chess`, agregador `MultiPvTracker` que preserva snapshots completos e pontuações exatas, suporte a posições terminais (`mate 0`/`cp 0`), encerramento gracioso da engine e `SyncState::shutdown()` ao fechar o app, pré-filtro de duplicatas online antes do Web Worker, correção de bugs no parser PGN streaming (bytes UTF-8, stubs sem lances e aspas abertas), `ErrorBoundary` e suíte Playwright rodando sobre o bundle de produção (`vite preview`).
- Documentação revisada para publicação: `README.md` detalhado, `ROADMAP.md` expandido para 8 fases com diagnóstico do que já foi entregue e do que falta, e plano arquitetural dedicado para a versão Mobile (Android e iOS) em `MOBILE.md`.

## 0.3.0

- Sincronização de partidas públicas concluídas do Chess.com e do Lichess por nome de usuário.
- Importação incremental com cache mensal para Chess.com e cursor por conta para Lichess.
- Deduplicação por plataforma e ID, origem visível no catálogo, metadados separados por plataforma e pausa persistente para HTTP 429.

## 0.2.0

- Banco local de partidas com importação PGN em lotes, deduplicação e preservação do PGN original.
- Busca por jogador ou evento, filtro por resultado e abertura de partidas na mesa de análise.
- Migração SQLite v2 com preservação do estudo e das preferências existentes.

## 0.1.0

- Mesa de análise de xadrez clássico, com histórico, inversão, destaque de lances e promoção.
- Importação de posição FEN e partida PGN, com exportação dos dois formatos.
- Persistência SQLite da sessão aberta, do tema e do caminho da engine.
- Integração Stockfish via UCI, com perfis de busca, cancelamento e avaliação na perspectiva das brancas.
- Testes de domínio, SQLite, UCI e interface. Configuração do pipeline de Windows x64.
