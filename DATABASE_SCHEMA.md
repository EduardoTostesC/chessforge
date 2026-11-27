# Banco SQLite

Arquivo `chessforge.sqlite3` no diretório de dados locais do aplicativo, normalmente `%LOCALAPPDATA%\app.chessforge.desktop` no Windows. O SQLite distribuído com rusqlite opera com WAL, chaves estrangeiras habilitadas e tempo de espera de 5 segundos para bloqueios.

A versão é registrada em `PRAGMA user_version`. A preparação executa as migrações pendentes em uma transação imediata. A migração 2 adiciona o catálogo. A migração 3 adiciona tabelas de sincronização e mantém partidas, estudos e preferências. Aplicativos anteriores à versão 0.3 não abrem um banco já migrado para a versão 3.

| Tabela | Conteúdo |
| --- | --- |
| `application_settings` | Linha única com caminho opcional da engine e tema claro ou escuro |
| `analysis_workspace` | Linha única com PGN, cursor, orientação e data UTC da última gravação |
| `games` | PGN original, FEN inicial, jogadores, evento, local, data, rodada, resultado, número de meios-lances e data da importação |
| `game_sources` | ID da plataforma e chave estrangeira para o PGN local, data informada, ratings, modalidade, tempo, indicador de partida ranqueada e ECO quando disponíveis |
| `chesscom_archives` | Meses concluídos por usuário e validadores HTTP para reconsulta |
| `lichess_checkpoints` | Limite temporal da última leitura concluída por usuário |
| `sync_cooldowns` | Prazo para retomar requisições após HTTP 429, por plataforma |

O botão **Salvar estudo** aplica um upsert atômico à sessão. O catálogo grava até 40 partidas e 1 MiB de PGN por transação. A chave única SHA-256 considera posição inicial, lances UCI, jogadores, evento, local, data, rodada e resultado. Os cabeçalhos de identidade são comparados sem distinção de caixa, com espaços normalizados. Anotações e variantes ficam no PGN original. O primeiro exemplar é preservado quando a chave coincide.

As páginas de 30 registros usam o identificador da última partida como cursor. O índice em resultado e identificador atende ao filtro de resultado. A pesquisa por trecho de nome ou evento é feita no SQLite sobre texto em minúsculas. A ordenação acompanha a importação mais recente.

A identidade remota é única por plataforma e ID, inclusive ao importar os dois jogadores da mesma partida. Se o PGN sincronizado corresponder à chave de uma partida local, a origem é associada ao registro existente. Campos de rating são mantidos por origem. Backup e restauração pertencem a etapas futuras.
