# Banco SQLite

Arquivo `chessforge.sqlite3` no diretório de dados locais do aplicativo, normalmente `%LOCALAPPDATA%\app.chessforge.desktop` no Windows. O SQLite distribuído com `rusqlite` opera com WAL, `PRAGMA synchronous = NORMAL`, chaves estrangeiras habilitadas e tempo de espera de 5 segundos para bloqueios. A preparação do banco é cacheada em memória por caminho com verificação rápida de `PRAGMA user_version` para evitar contenção de `journal_mode = WAL` em conexões subsequentes e ainda detectar substituições externas do arquivo.

A versão é registrada em `PRAGMA user_version`. A preparação executa as migrações pendentes em uma transação imediata (`TransactionBehavior::Immediate`). A migração 2 adiciona o catálogo; a migração 3 adiciona sincronização online; a migração 4 adiciona metadados de catálogo (`eco`, `white_elo`, `black_elo`, `time_control`, `search_folded`) com backfill automático a partir de `game_sources` e cabeçalhos PGN locais (inclusive PGNs com múltiplas tags na mesma linha); a migração 5 adiciona `deleted_game_sources` (tombstones) preservando partidas, estudos e preferências existentes. Aplicativos anteriores à versão `0.4.1` não abrem um banco já migrado para a versão 5.

| Tabela | Conteúdo |
| --- | --- |
| `application_settings` | Linha única com caminho opcional da engine e tema claro ou escuro |
| `analysis_workspace` | Linha única com PGN, cursor, orientação e data UTC da última gravação |
| `games` | PGN original, FEN inicial, jogadores, evento, local, data, rodada, resultado, ECO, ratings (Elo), controle de tempo, texto de busca normalizado sem acentos (`search_folded`), coluna legada `search_text` (mantida por compatibilidade de schema), número de meios-lances e data da importação |
| `game_sources` | ID da plataforma e chave estrangeira (`ON DELETE CASCADE`) para o PGN local, data informada, ratings, modalidade, tempo, indicador de partida ranqueada e ECO quando disponíveis |
| `deleted_game_sources` | Tombstones `(platform, external_id, deleted_at)` gravados na exclusão de partidas sincronizadas para impedir ressurreição em novas sincronizações |
| `chesscom_archives` | Meses concluídos por usuário e validadores HTTP para reconsulta |
| `lichess_checkpoints` | Limite temporal da última leitura concluída por usuário |
| `sync_cooldowns` | Prazo para retomar requisições após HTTP 429, por plataforma |

O botão **Salvar estudo** aplica um upsert atômico à sessão (desabilitado enquanto uma linha de exploração temporária estiver aberta) após validar tamanho (até 256 KiB), cursor e ausência de caracteres de controle inválidos. O importador PGN local grava até 40 partidas e 1 MiB de PGN por transação; a sincronização online valida lotes de até 20 partidas (1 MiB) e pré-filtra em `game_sources` e `deleted_game_sources` os IDs já existentes ou excluídos antes de acionar o Web Worker.

### Deduplicação e integridade relacional

- A chave única SHA-256 (`chessforge-local-game-v1`) considera posição inicial (validada integralmente), lances UCI, jogadores, evento, local, data, rodada e resultado, com cabeçalhos comparados sem distinção de caixa e espaços normalizados.
- Quando presentes no PGN, os cabeçalhos desambiguadores `UTCTime`, `StartTime` e `Link` são incluídos na chave para distinguir partidas legitimamente diferentes no mesmo dia com sequência idêntica de lances (mantendo compatibilidade retroativa com PGNs sem esses cabeçalhos).
- Em `import_remote`, se uma partida já existir localmente (por PGN local ou outra plataforma) sem vínculo prévio na mesma plataforma, o vínculo é anexado em `game_sources` e metadados ausentes (`eco`, `white_elo`, `black_elo`, `time_control`, `search_folded`) são enriquecidos sem alterar o PGN original. Se o `game_id` encontrado já pertencer a outro `external_id` da **mesma plataforma**, uma chave desambiguada (`chessforge-remote-game-v2`) é derivada para garantir que duas partidas distintas da mesma plataforma jamais colapsem no mesmo registro.

### Consulta, busca e exclusão com tombstones

As páginas de 30 registros usam o identificador da última partida como cursor e são lidas em transação `Deferred` junto com o total exato correspondente aos filtros (`totalCount`). A busca suporta até 6 termos simultâneos, sem distinção de caixa nem acentos (`search_folded`, incluindo dobras como `ß→ss`, `æ→ae`, `œ→oe`, `ș→s`, `ț→t`), cobrindo jogadores, evento e código ECO, combinada com filtros por resultado e origem (`pgn`, `chesscom`, `lichess`).

A exclusão de uma partida (`delete_game`) ocorre em transação `Immediate`: antes de remover a linha de `games` (e `game_sources` em cascata), grava todos os `(platform, external_id)` associados em `deleted_game_sources`. Assim, novas sincronizações incrementais ou completas (`full_history: true`) do Chess.com (mês atual e mês anterior) ou do Lichess (janela de 7 dias ou histórico completo) ignoram as partidas excluídas sem ressuscitá-las. A reimportação manual explícita via arquivo PGN local continua permitida.

O comando `load_studio_overview` agrega em uma única transação `Deferred` os totais por origem e as cinco partidas mais recentes para a **Visão geral**. Backup e restauração pertencem a etapas futuras.
