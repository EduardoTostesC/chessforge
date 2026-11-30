# Banco SQLite

Arquivo `chessforge.sqlite3` no diretório de dados locais do aplicativo, normalmente `%LOCALAPPDATA%\app.chessforge.desktop` no Windows. O SQLite distribuído com `rusqlite` opera com WAL, `PRAGMA synchronous = NORMAL`, chaves estrangeiras habilitadas e tempo de espera de 5 segundos para bloqueios. A preparação do banco é cacheada em memória por caminho com verificação rápida de `PRAGMA user_version` para evitar contenção de `journal_mode = WAL` em conexões subsequentes e ainda detectar substituições externas do arquivo.

A versão é registrada em `PRAGMA user_version`. A preparação executa as migrações pendentes em uma transação imediata (`TransactionBehavior::Immediate`). A migração 2 adiciona o catálogo; a migração 3 adiciona sincronização online; a migração 4 adiciona metadados de catálogo (`eco`, `white_elo`, `black_elo`, `time_control`, `search_folded`) com backfill automático a partir de `game_sources` e cabeçalhos PGN locais, preservando partidas, estudos e preferências. Aplicativos anteriores à versão 0.4 não abrem um banco já migrado para a versão 4.

| Tabela | Conteúdo |
| --- | --- |
| `application_settings` | Linha única com caminho opcional da engine e tema claro ou escuro |
| `analysis_workspace` | Linha única com PGN, cursor, orientação e data UTC da última gravação |
| `games` | PGN original, FEN inicial, jogadores, evento, local, data, rodada, resultado, ECO, ratings (Elo), controle de tempo, texto de busca normalizado sem acentos (`search_folded`), número de meios-lances e data da importação |
| `game_sources` | ID da plataforma e chave estrangeira (`ON DELETE CASCADE`) para o PGN local, data informada, ratings, modalidade, tempo, indicador de partida ranqueada e ECO quando disponíveis |
| `chesscom_archives` | Meses concluídos por usuário e validadores HTTP para reconsulta |
| `lichess_checkpoints` | Limite temporal da última leitura concluída por usuário |
| `sync_cooldowns` | Prazo para retomar requisições após HTTP 429, por plataforma |

O botão **Salvar estudo** aplica um upsert atômico à sessão (desabilitado enquanto uma linha de exploração temporária estiver aberta). O importador PGN local grava até 40 partidas e 1 MiB de PGN por transação; a sincronização online valida lotes de até 20 partidas (1 MiB) e pré-filtra em `game_sources` os IDs já existentes antes de acionar o Web Worker. A chave única SHA-256 considera posição inicial, lances UCI, jogadores, evento, local, data, rodada e resultado. Os cabeçalhos de identidade são comparados sem distinção de caixa, com espaços normalizados. Anotações e variantes ficam no PGN original. O primeiro exemplar é preservado quando a chave coincide.

As páginas de 30 registros usam o identificador da última partida como cursor e são lidas em transação `Deferred` junto com o total exato correspondente aos filtros (`totalCount`). A busca suporta até 6 termos simultâneos, sem distinção de caixa nem acentos (`search_folded`), cobrindo jogadores, evento e código ECO, combinada com filtros por resultado e origem (`pgn`, `chesscom`, `lichess`). A exclusão de uma partida remove a linha de `games` e suas origens em cascata (`ON DELETE CASCADE`); partidas sincronizadas pertencentes ao mês atual do Chess.com ou à janela incremental de 7 dias do Lichess podem ser reimportadas em sincronizações futuras por não haver tabela de tombstones.

O comando `load_studio_overview` agrega em uma única transação `Deferred` os totais por origem e as cinco partidas mais recentes para a **Visão geral**. Backup e restauração pertencem a etapas futuras.
