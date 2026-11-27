# Banco SQLite

Arquivo `chessforge.sqlite3` no diretório de dados locais do aplicativo, normalmente `%LOCALAPPDATA%\app.chessforge.desktop` no Windows. O SQLite distribuído com rusqlite opera com WAL, chaves estrangeiras habilitadas e tempo de espera de 5 segundos para bloqueios.

A versão é registrada em `PRAGMA user_version`. A migração 1 roda em uma transação imediata. A aplicação recusa abrir versões mais recentes.

| Tabela | Conteúdo |
| --- | --- |
| `application_settings` | Linha única com caminho opcional da engine e tema claro ou escuro |
| `analysis_workspace` | Linha única com PGN, cursor, orientação e data UTC da última gravação |

O botão **Salvar estudo** aplica um upsert atômico. A exportação PGN/FEN transfere a partida ou a posição. Backup, restauração e catálogo de partidas com tabelas relacionadas, chaves de deduplicação e índices serão implementados conforme o modelo das próximas fases.
