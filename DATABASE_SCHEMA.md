# Banco SQLite

Arquivo `chessforge.sqlite3` no diretório de dados locais do aplicativo, normalmente `%LOCALAPPDATA%\app.chessforge.desktop` no Windows. O SQLite distribuído com `rusqlite` opera com WAL, `PRAGMA synchronous = NORMAL`, chaves estrangeiras habilitadas e tempo de espera de 5 segundos para bloqueios. A preparação do banco é cacheada em memória por caminho com verificação rápida de `PRAGMA user_version` para evitar contenção de `journal_mode = WAL` em conexões subsequentes e ainda detectar substituições externas do arquivo.

A versão é registrada em `PRAGMA user_version`. A preparação executa as migrações pendentes de forma não destrutiva em uma transação imediata (`TransactionBehavior::Immediate`):
- **v2:** adiciona o catálogo local (`games`).
- **v3:** adiciona sincronização online (`game_sources`, `chesscom_archives`, `lichess_checkpoints`, `sync_cooldowns`).
- **v4:** adiciona metadados de catálogo (`eco`, `white_elo`, `black_elo`, `time_control`, `search_folded`) com backfill automático.
- **v5:** adiciona tombstones de exclusão (`deleted_game_sources`).
- **v6:** adiciona perfis locais (`player_profiles`), múltiplas contas vinculadas (`player_accounts`), preferência `sync_on_startup` em `application_settings`, histórico de sincronizações (`sync_runs`), fila de partidas rejeitadas (`sync_rejected_games`), snapshots restauráveis em `deleted_game_sources` e colunas de propriedade, cor do jogador, datas reais, modalidade bruta/normalizada, metodologia de classificação, controle de tempo bruto/normalizado, abertura, motivo de término, URL original, relógios `[%clk]` e status de análise em `games` e `game_sources` (com backfill automático preservando 100% dos dados existentes). Aplicativos anteriores não abrem bancos já migrados para a versão 6.

| Tabela | Conteúdo |
| --- | --- |
| `application_settings` | Linha única com caminho opcional da engine, tema (`dark`/`light`) e `sync_on_startup` |
| `analysis_workspace` | Linha única com PGN, cursor, orientação e data UTC da última gravação |
| `player_profiles` | Perfis locais de jogadores (`display_name`, `is_primary`) |
| `player_accounts` | Múltiplas contas públicas Chess.com e Lichess vinculadas a um perfil (`auto_sync`, `last_synced_at_ms`, `last_reconciled_at_ms`, `UNIQUE (platform, username)`) |
| `games` | PGN original, FEN inicial, jogadores, evento, local, data, rodada, resultado, `ownership` (`personal`/`reference`/`opponent`), `profile_id`, `player_color` (`white`/`black`), `played_at_ms`, `ended_at_ms`, `raw_modality`, `normalized_modality`, `modality_method`, `time_control_raw`, `time_control_normalized`, `initial_time_sec`, `increment_sec`, `time_control_origin`, `eco`, `opening_name`, `termination`, `rated`, `source_url`, `has_clocks`, `clocks_json`, `analysis_status`, `white_elo`, `black_elo`, `search_folded` e coluna legada `search_text` |
| `game_sources` | Proveniência por plataforma `(platform, external_id)` ligada a `games` (`ON DELETE CASCADE`) e opcionalmente a `player_accounts`, preservando metadados próprios de cada fonte (`source_url`, `started_at_ms`, `ended_at_ms`, `player_color`, ratings, modalidade bruta/normalizada, controle de tempo, abertura, término e relógios) |
| `deleted_game_sources` | Tombstones `(platform, external_id, deleted_at, white, black, played_on, source_url, pgn)` gravados na exclusão para impedir ressurreição automática e permitir restauração imediata ou liberação para reimportação |
| `sync_runs` | Histórico de execuções de sincronização (`account_id`, `platform`, `username`, `mode`, `status`, contadores, `resume_cursor`, `last_message`, `error_message`) |
| `sync_rejected_games` | Partidas ou registros NDJSON rejeitados com motivo explícito, contagem de tentativas e `raw_pgn` para nova tentativa |
| `chesscom_archives` | Meses concluídos por usuário e validadores HTTP (`ETag`, `Last-Modified`), gravados somente após confirmação da persistência |
| `lichess_checkpoints` | Limite temporal da última leitura concluída por usuário, atualizado somente após confirmação da persistência |
| `sync_cooldowns` | Prazo persistido para retomar requisições após HTTP 429, por plataforma |

### Deduplicação, preservação entre fontes e tombstones

- A chave SHA-256 (`chessforge-local-game-v1`) considera posição inicial validada, lances UCI, jogadores, evento, local, data, rodada, resultado e — quando presentes no PGN — os desambiguadores `UTCTime`, `StartTime` e `Link`, impedindo que partidas diferentes sejam combinadas apenas por possuírem os mesmos lances.
- Em `import_remote`, se um conflito de chave colidir com outro `external_id` já vinculado à **mesma plataforma**, uma chave desambiguada (`chessforge-remote-game-v2`) é derivada para manter ambas as partidas separadas. Quando a partida já existe via PGN local ou outra plataforma, o PGN original e suas anotações são preservados intactos enquanto `game_sources` armazena os dados próprios da nova fonte e enriquece apenas campos ausentes em `games`.
- `delete_game` executa em transação `Immediate`, salvando um snapshot em `deleted_game_sources` antes de apagar `games`. `restore_deleted_tombstone` remove o bloqueio e, quando o snapshot PGN é revalidado, restaura a partida imediatamente no banco local.

### Filtros combináveis, ordenação estável e paginação por cursor

`catalog::list` suporta combinação simultânea de filtros por busca livre (`search_folded`), perfil (`profile_id`), conta vinculada (`account_id`), propriedade (`personal`/`reference`/`opponent`), plataforma/origem (`pgn`/`chesscom`/`lichess`), modalidade normalizada (`Classical`..`Unknown`), período (`date_from`/`date_to`), resultado absoluto, resultado relativo ao jogador (`win`/`draw`/`loss`), cor (`white`/`black`), faixa de rating (`min_rating`/`max_rating`), abertura/ECO, adversário e status de análise (`pending`/`analyzed`).

A ordenação suporta `played_desc` (data real da partida decrescente), `played_asc`, `rating_desc` e `imported_desc`, sempre com desempate determinístico por `g.id` e paginação estável por keyset cursor (`PageCursor { sortValue, id }`), garantindo páginas de 30 partidas sem pulos nem duplicatas mesmo com importações concorrentes.
