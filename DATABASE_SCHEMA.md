# Banco SQLite

Arquivo `chessforge.sqlite3` no diretório de dados locais do aplicativo, normalmente `%LOCALAPPDATA%\app.chessforge.desktop` no Windows. O SQLite distribuído com rusqlite opera com WAL, chaves estrangeiras habilitadas e tempo de espera de 5 segundos para bloqueios.

A versão é registrada em `PRAGMA user_version`. A preparação executa as migrações pendentes em uma transação imediata. A migração 2 adiciona o catálogo e preserva a sessão e as preferências da versão 1. Aplicativos anteriores à versão 0.2 não abrem um banco já migrado para a versão 2.

| Tabela | Conteúdo |
| --- | --- |
| `application_settings` | Linha única com caminho opcional da engine e tema claro ou escuro |
| `analysis_workspace` | Linha única com PGN, cursor, orientação e data UTC da última gravação |
| `games` | PGN original, FEN inicial, jogadores, evento, local, data, rodada, resultado, número de meios-lances e data da importação |

O botão **Salvar estudo** aplica um upsert atômico à sessão. O catálogo grava até 40 partidas e 1 MiB de PGN por transação. A chave única SHA-256 considera posição inicial, lances UCI, jogadores, evento, local, data, rodada e resultado. Os cabeçalhos de identidade são comparados sem distinção de caixa, com espaços normalizados. Anotações e variantes ficam no PGN original. O primeiro exemplar é preservado quando a chave coincide.

As páginas de 30 registros usam o identificador da última partida como cursor. O índice em resultado e identificador atende ao filtro de resultado. A pesquisa por trecho de nome ou evento é feita no SQLite sobre texto em minúsculas. A ordenação acompanha a importação mais recente. Identidades externas de plataformas, backup e restauração pertencem a etapas futuras.
