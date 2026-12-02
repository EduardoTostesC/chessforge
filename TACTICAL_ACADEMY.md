# ChessForge Tactical Academy (`Táticas`)

A **ChessForge Tactical Academy** é a academia de treinamento tático do nível iniciante ao competitivo integrada diretamente na aba própria **`Táticas`**, com paridade completa entre **Windows x64** e **Android (`arm64-v8a`)**, 100% local-first e offline-first.

---

## 1. Base de Exercícios — Lichess CC0 e Pacotes Offline Opcionais

- **Fonte aberta oficial:** [Lichess Puzzle Database](https://database.lichess.org/#puzzles) (`https://database.lichess.org/lichess_db_puzzle.csv.zst`, licença **CC0-1.0 Domínio Público**).
- **Processamento streaming cancelável (`src-tauri/src/academy/lichess_import.rs`):**
  - Lê `.csv` e `.csv.zst` (`ruzstd`, MIT) linha a linha em memória constante (`64 KiB` buffer, commits em lotes de 200 linhas).
  - **Cancelamento seguro (`cancel_tactical_import`):** interrompe a importação no meio do stream preservando todos os lotes já confirmados no SQLite (`status = 'partial'`).
  - **Formato oficial obrigatório:** o primeiro lance (`Moves[0]`) é sempre validado via `cozy-chess` e aplicado ao `FEN` inicial antes de gravar `prompt_fen` e apresentar a posição ao jogador.
  - **Metadados preservados:** `PuzzleId` (`external_key`), `Themes`, `Rating`, `Popularity`, `GameUrl` (origem), `OpeningTags` (variantes/abertura) e licença `CC0-1.0`.
  - **Indexação incremental (`tactical_theme_index`):** mapeia incrementalmente cada exercício importado ou gerado às 31 trilhas canônicas sem reindexar registros antigos.
- **Controle de espaço no Android (sem exigir base milionária):**
  - O usuário escolhe entre baixar pequenos subconjuntos filtrados (ex.: 100–500 puzzles por faixa de rating/tema), selecionar um arquivo `.csv`/`.csv.zst` local ou usar os **3 pacotes táticos offline opcionais** (`cf-tac-pack-essentials`, `cf-tac-pack-mates-attack`, `cf-tac-pack-endgame-defense`), instaláveis e removíveis sob demanda em `Táticas → Lichess CC0 & Pacotes Offline`.

---

## 2. Currículo Tático — 31 Trilhas Progressivas (Cobertura Completa)

Implementado em [src-tauri/src/tactics/tracks.rs](src-tauri/src/tactics/tracks.rs), com todas as posições e lances verificados automaticamente por `cozy-chess`. Cada trilha oferece **lição introdutória em pt-BR**, **checklist prático**, **demonstração interativa no tabuleiro**, **exercícios básicos** e **progressão de dificuldade (Básico → Intermediário → Avançado → Competitivo)**:

| Grupo | Trilhas Incluídas |
| --- | --- |
| **Fundamentos** | Peças indefesas (`hanging_piece`), Ameaças (`threat`) |
| **Redes de Mate** | Mate em 1 lance (`mate_in_1`), Mate em 2 lances (`mate_in_2`), Mate em 3 e mais lances (`mate_in_3_plus`), Mate de corredor (`back_rank_mate`), Mate sufocado (`smothered_mate`) |
| **Ataques Táticos** | Garfos (`fork`), Ataques duplos (`double_attack`) |
| **Geometria de Raios** | Cravadas (`pin`), Espetos (`skewer`), Ataques descobertos (`discovered_attack`), Xeques descobertos (`discovered_check`), Xeques duplos (`double_check`) |
| **Destruição da Defesa** | Desvio (`deflection`), Atração (`attraction`), Sobrecarga (`overloading`), Eliminação do defensor (`removing_defender`) |
| **Geometria Avançada** | Interferência (`interference`), Bloqueio (`blocking`), Liberação de espaço (`clearance`) |
| **Cálculo Preciso** | Lances intermediários (`zwischenzug`), Lances silenciosos (`quiet_move`) |
| **Ataque e Cálculo** | Sacrifícios (`sacrifice`), Ataques ao rei (`kingside_attack`) |
| **Peões e Finais** | Promoção e subpromoção (`promotion`), Táticas em finais (`endgame_tactics`), Zugzwang (`zugzwang`) |
| **Defesa e Recursos** | Combinações defensivas (`defensive_combination`), Recursos de empate (`drawing_resource`), Contrajogo (`counterplay`) |

---

## 3. Os 12 Modos de Treinamento

Implementados em [src-tauri/src/tactics/mod.rs](src-tauri/src/tactics/mod.rs) com persistência completa de sessão (`tactical_sessions`, suportando pausa/interrupção e retomada sem perda de progresso):

1. **Aprendizado por tema (`by_theme`)** — treina qualquer uma das 31 trilhas em ordem crescente de dificuldade.
2. **Exercícios aleatórios adaptativos (`adaptive_random`)** — seleciona posições em torno do `tactical_rating` atual do jogador.
3. **Sessões cronometradas (`timed_session`)** — contagem regressiva real (padrão 10 min) medindo precisão e ritmo.
4. **Desafios de velocidade (`speed_challenge`)** — 3 minutos e 3 vidas com dificuldade crescente 100% offline.
5. **Cálculo profundo sem movimentação de peças (`blind_calculation`)** — tabuleiro travado; o jogador digita a variante completa em UCI e valida tudo de uma vez.
6. **Sequências sem dicas (`no_hints_streak`)** — dicas desabilitadas à força, medindo sequência máxima real (`best_no_hint_streak`).
7. **Revisão de exercícios errados (`missed_review`)** — foca exclusivamente em posições com falha ou lapsos FSRS-5.
8. **Exercícios das próprias partidas (`own_games`)** — posições extraídas das partidas sincronizadas do Chess.com/Lichess com botão direto **"Abrir partida original (lance X)"**.
9. **Treinamento de defesa (`defense_training`)** — combinações defensivas, recursos de empate e contrajogo.
10. **Avaliação de retenção (`retention_eval`)** — fila FSRS-5 de revisões vencidas (`srs_due_at_ms <= now`).
11. **Provas de domínio (`mastery_exam`)** — seleciona **exclusivamente posições inéditas** (0 tentativas prévias), bloqueia dicas e exige `>= 80%` para aprovação.
12. **Treinamento por ciclos repetidos (`repetition_cycles`)** — ciclos intensivos progressivos sobre conjuntos próprios.

---

## 4. Ciclos de Repetição Intensiva (Original)

Implementado em [src-tauri/src/tactics/cycles.rs](src-tauri/src/tactics/cycles.rs):

- **Originalidade estrita:** inspirado no princípio pedagógico de repetição em ciclos progressivamente mais rápidos popularizado pelo *The Woodpecker Method*, **sem jamais copiar** seleção, comentários ou organização protegida de livros comerciais.
- **Conjuntos configuráveis pelo usuário:** `50`, `100`, `200`, `300`, `500` ou tamanho personalizado, combinando posições abertas (Lichess CC0), autorais ChessForge e/ou das próprias partidas. Quando a base local possui menos exercícios do que o tamanho solicitado, o sistema informa com transparência o total real disponível sem fabricar posições falsas.
- **Adaptação realista entre ciclos:** o prazo/tempo-alvo do ciclo seguinte adapta-se à precisão obtida no ciclo anterior (evitando metas impraticáveis quando a precisão ainda é `< 70%`).
- **Separação rigorosa de métricas (`tactical_user_profile`):**
  - **Reconhecimento (posições conhecidas):** precisão % e tempo médio em posições repetidas (`is_known_position = 1`).
  - **Resolução real (posições inéditas):** precisão % e tempo médio na **1ª tentativa absoluta** (`is_known_position = 0`).

---

## 5. Validação Multicamada e Integração com Análise Pessoal

- **5 camadas de validação ([validator.rs](src-tauri/src/tactics/validator.rs)):**
  1. Legalidade obrigatória via `cozy-chess`.
  2. Linha principal exata (`solution_uci`).
  3. Alternativas equivalentes registradas (`equivalent_first_moves`, MultiPV).
  4. Qualquer xeque-mate imediato legal em posição de mate-em-1.
  5. **Tablebases Syzygy / oráculo de finais (<= 7 peças):** aceita automaticamente lances alternativos que preservem integralmente o mesmo resultado WDL vencedor (ou empate salvador em recursos de empate), além de auditoria sob demanda por Stockfish MultiPV ($\Delta W \le 2{,}0\%$).
- **Prioridades por modalidade ([priorities.rs](src-tauri/src/tactics/priorities.rs)):** segmenta prioridades por `All`, `Classical`, `Rapid` e `Blitz` com links diretos para abrir a partida original no lance exato do erro.
