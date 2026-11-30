# Fontes de dados e normalização

| Fonte | Uso | Situação |
| --- | --- | --- |
| PGN/FEN do usuário | Posição/partida na mesa e arquivos PGN UTF-8 no catálogo (incluindo partidas presenciais com controles simples ou compostos) | Disponível |
| [Stockfish](https://github.com/official-stockfish/Stockfish/releases) | Análise de posição via processo UCI local | Disponível mediante seleção do executável |
| [Chess.com Published Data API](https://www.chess.com/news/view/published-data-api) | Importação pública de arquivos mensais por nome de usuário (sem senha/token) | Disponível |
| [API Lichess](https://lichess-org.github.io/api/#tag/Games/operation/apiGamesUser) | Exportação pública de partidas concluídas em NDJSON com PGN, aberturas e relógios | Disponível |
| [Base aberta Lichess](https://database.lichess.org/#puzzles) e [projeto do exportador](https://github.com/lichess-org/database) | Puzzles sob CC0 | Fase 3 |
| [Lichess chess-openings](https://github.com/lichess-org/chess-openings) | Nomes ECO e linhas de abertura | Fase 4 |

---

## Normalização de modalidades e controles de tempo

O ChessForge **nunca presume que Chess.com, Lichess e FIDE usam critérios idênticos**. Cada partida preserva:
- `raw_modality` (valor original da plataforma, quando existir);
- `normalized_modality` (`Classical`, `Rapid`, `Blitz`, `Bullet`, `UltraBullet`, `Correspondence`, `Unknown`);
- `modality_method` (critério exato aplicado);
- `time_control_raw`, `time_control_normalized`, `initial_time_sec`, `increment_sec` e `time_control_origin`.

| Origem | Critério aplicado (`modality_method`) | Observações transparentes |
| --- | --- | --- |
| **Lichess** | `platform:lichess` | Usa diretamente o campo oficial `speed` (`ultraBullet`, `bullet`, `blitz`, `rapid`, `classical`, `correspondence`). |
| **Chess.com** | `platform:chesscom` ou `platform:chesscom+fide_60m_threshold` | O Chess.com não possui `time_class = "classical"` na API (partidas longas vêm como `"rapid"`). Preservamos `raw_modality = "rapid"` e classificamos como `Classical` apenas quando a estimativa FIDE `base + 60 × inc >= 3600 s` (60 min); demais `"rapid"` permanecem `Rapid`, `"daily"` vira `Correspondence`. |
| **PGN local simples** | `pgn:simple_otb_fide_v1` / `pgn:correspondence_ratio` | Suporta `S`, `S+I` e `1/S` (correspondência). Estima `base + 60 × inc`: `≥ 3600 s` → `Classical`, `≥ 600 s` → `Rapid`, `≥ 180 s` → `Blitz`, `≥ 30 s` → `Bullet`, `< 30 s` → `UltraBullet`. |
| **PGN presencial composto** | `pgn:composite_otb_fide_v1` | Suporta múltiplos períodos separados por `:` (ex.: `40/5400+30:1800+30`), preservando o valor bruto, a forma normalizada e `initial_time_sec`/`increment_sec` do primeiro período. |
| **Formato desconhecido / ausente** | `unclassified:missing_time_control` / `unclassified:unsupported_format` | Mantém `normalized_modality = Unknown`, preserva `time_control_raw` intacto e deixa tempos numéricos como `null` sem inventar valores. |

---

## Políticas de sincronização e limitações reais do histórico público

- **Prioridade de modalidades:** todas as modalidades de xadrez clássico tradicional são importadas por padrão, com processamento priorizando `Classical` → `Rapid` → `Blitz` → `Correspondence` → `Bullet` → `UltraBullet` dentro dos arquivos mensais do Chess.com (e opção na interface para restringir a Clássicas, Rápidas e Blitz).
- **Chess.com Published Data API:**
  - Apenas partidas públicas concluídas com `rules == "chess"` são importadas (variantes como Chess960/Bughouse e partidas em andamento são ignoradas).
  - Na sincronização incremental/ao abrir, meses anteriores ao mês passado já concluídos são reaproveitados pelo cache local (`chesscom_archives`); meses recentes usam `If-None-Match` (`ETag`) e `If-Modified-Since` (`Last-Modified`).
  - Na **Reconciliação**, todos os arquivos mensais são reconsultados com headers condicionais (`304 Not Modified` quando inalterados), detectando eventuais correções antigas sem baixar novamente meses intactos.
  - Limitação oficial: contas privadas/encerradas ou partidas excluídas/sem campo `pgn` não são retornadas pela API pública; o aplicativo limita cada arquivo mensal a 64 MiB de JSON.
- **Lichess Public API:**
  - Apenas partidas públicas concluídas com `variant == "standard"` são importadas (`pgnInJson=true&opening=true&clocks=true&ongoing=false&finished=true&sort=dateAsc`).
  - Na sincronização incremental/ao abrir, usa janela sobreposta de 7 dias (`checkpoint - 7d`); na **Reconciliação**, amplia para 90 dias (`checkpoint - 90d`).
  - O checkpoint definitivo (`lichess_checkpoints`) só avança após confirmação da persistência de todo o fluxo. Durante a execução, cada lote gravado atualiza `sync_runs.resume_cursor`, permitindo **Retomar** importações interrompidas por queda de rede ou cancelamento sem perder partidas já salvas.
  - Registros NDJSON malformados ou PGNs inválidos são isolados em `sync_rejected_games` com motivo explícito e possibilidade de nova tentativa, sem abortar o restante do fluxo.
  - Em `HTTP 429`, o aplicativo respeita `Retry-After` (mínimo 60 s) e persiste o prazo em `sync_cooldowns`.
  - Limitação oficial: contas com perfil privado ou sem permissão pública retornam erro/lista vazia (o ChessForge não exige token OAuth nas rotinas locais essenciais); partidas muito antigas sem relógios gravados na origem chegam sem tags `[%clk]`.

Na importação futura de puzzles do Lichess, o primeiro lance registrado deve ser aplicado ao FEN de origem antes de exibir a posição ao jogador.
