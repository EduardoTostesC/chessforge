# Histórico de versões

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
