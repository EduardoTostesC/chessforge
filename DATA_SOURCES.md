# Fontes de dados e normalização

| Fonte | Uso | Situação |
| --- | --- | --- |
| PGN/FEN do usuário | Posição/partida na mesa e arquivos PGN UTF-8 no catálogo (incluindo partidas presenciais com controles simples ou compostos) | Disponível |
| [Stockfish](https://github.com/official-stockfish/Stockfish/releases) | Análise de posição via processo UCI local | Disponível mediante seleção do executável |
| [Chess.com Published Data API](https://www.chess.com/news/view/published-data-api) | Importação pública de arquivos mensais por nome de usuário (sem senha/token) | Disponível |
| [API Lichess](https://lichess-org.github.io/api/#tag/Games/operation/apiGamesUser) | Exportação pública de partidas concluídas em NDJSON com PGN, aberturas e relógios | Disponível |
| [Base aberta Lichess](https://database.lichess.org/#puzzles) e [projeto do exportador](https://github.com/lichess-org/database) | Base aberta de puzzles sob licença **CC0-1.0** (`lichess_db_puzzle.csv.zst`, `Last-Modified: 2026-11-01`, `ETag: 6ae6f0f4-12766d85`, ~295 MiB compactado) via importação streaming incremental (arquivo local `.csv`/`.csv.zst` ou subconjunto remoto limitado) | Disponível (streaming incremental offline) |
| [Lichess chess-openings](https://github.com/lichess-org/chess-openings) | Base oficial ECO (3.865 linhas `a.tsv`–`e.tsv`, licença CC0-1.0, commit `48a8c0e733facfdc9a3723fe882e51ec28014074`) para identificação por lances e transposições | Disponível (embutido localmente) |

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

### Base aberta de puzzles do Lichess (`database.lichess.org/#puzzles`)

- **Origem verificada:** [`https://database.lichess.org/#puzzles`](https://database.lichess.org/#puzzles) (`https://database.lichess.org/lichess_db_puzzle.csv.zst`)
- **Licença:** **CC0-1.0** (Domínio Público — Creative Commons Zero v1.0 Universal)
- **Cabeçalho / Versão verificada:** `HTTP 200`, `Content-Length: 309.751.173 bytes`, `Last-Modified: Sun, 01 Nov 2026 07:57:40 GMT`, `ETag: "6ae6f0f4-12766d85"`
- **Formato:** CSV (`PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags[,DailyDate]`), suportado nativamente sem compressão (`.csv`) ou compactado em Zstandard (`.csv.zst`) via decodificador streaming em Rust puro (`ruzstd`, licença MIT, zero dependência C — compatível com Windows x64 e Android NDK).
- **Regra obrigatória de apresentação:** o `FEN` publicado no registro precede o lance inicial do adversário (`Moves[0]`). O importador (`src-tauri/src/academy/lichess_import.rs`) valida o FEN e toda a sequência com `cozy-chess`, aplica `Moves[0]` antes de persistir `prompt_fen` e preserva `setup_fen`/`setup_move_uci` para rastreabilidade.
- **Uso eficiente de memória e armazenamento (Desktop e Android):** a importação lê linha por linha em memória constante (`BufRead`) e commita em lotes de 200 registros; o download remoto interrompe o stream assim que a cota de subconjunto (`maxPuzzles`) ou o teto de segurança (32 MiB) é atingido, mantendo o treino 100% offline após a obtenção dos dados.

---

## Base oficial de aberturas (`lichess-org/chess-openings`)

- **Origem verificada:** [`https://github.com/lichess-org/chess-openings`](https://github.com/lichess-org/chess-openings)
- **Versão / Commit SHA:** `48a8c0e733facfdc9a3723fe882e51ec28014074` (`2026-11-20T22:34:56Z`)
- **Licença:** `CC0-1.0` (Creative Commons Zero v1.0 Universal, texto integral preservado em `src-tauri/data/lichess-openings/COPYING.txt`)
- **Manifesto de integridade SHA-256:** [`src-tauri/data/lichess-openings/MANIFEST.json`](src-tauri/data/lichess-openings/MANIFEST.json) (3.865 entradas oficiais distribuídas em `a.tsv`–`e.tsv`, embutidas em tempo de compilação via `include_str!` para funcionamento 100% offline no Desktop Windows e no futuro APK Android):
  - `a.tsv`: `3282e4c9155289a29224f9a85fba0decb46efa35c2fa5e39662d2ac48fb0f793`
  - `b.tsv`: `2744a3890879bd9dce79093147fe5b6c3a9d9d42a3388af698e67b6829be1c48`
  - `c.tsv`: `447bbd4b15d68067b150faf12bf66aa14b18582cf80d736aaa7c0081131806ef`
  - `d.tsv`: `1cf4057a8aece94f27bb3f278ad410ee2844831a642364eeceaafa091dbcceda`
  - `e.tsv`: `48c6f6645b031a5937c8386839debab0e2e48837251687ba1afb6369677f8546`
  - `COPYING.txt`: `a2010f343487d3f7618affe54f789f5487602331c0a8d03f49e9a7c547cf0499`

### Regra explícita de equivalência posicional (Transposições vs. Cache da Engine)

O ChessForge mantém **duas regras distintas e explicitamente separadas**:

1. **Equivalência de abertura/repertório (`repertoire_pos_key` em `src-tauri/src/openings/book.rs`):** usa os **4 primeiros campos da FEN canônica** normalizada pelo `cozy-chess` (*posicionamento das peças, vez de jogar, direitos de roque e casa de en passant legalmente capturável*), ignorando a ordem dos lances, o relógio de 50 lances e o número do lance. Isso unifica transposições legítimas (por exemplo, `1. d4 Nf6 2. c4 e6 3. Nc3 Bb4` e `1. c4 e6 2. Nc3 Nf6 3. d4 Bb4` → `E20 Nimzo-Indian Defense`) no explorador e no grafo dirigido acíclico do repertório sem duplicar subárvores.
2. **Equivalência completa para cache da engine (`position_eval_cache` em `DATABASE_SCHEMA.md`):** combina os 4 campos da FEN + `halfmove_clock` exato + `history_fingerprint` (SHA-256 do segmento desde o último lance irreversível) + engine + rede NNUE + opções + orçamento + `cf-eval-v1`, preservando rigorosamente a **regra dos 50 lances** e a **repetição tripla**.
