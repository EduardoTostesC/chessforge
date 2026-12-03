# ChessForge Endgame Academy

Módulo educacional independente e aprofundado de finais de xadrez na aba própria **`Finais`**, funcionando integralmente no **Windows x64** e no **Android (`arm64-v8a`)**, com conteúdo original em português brasileiro (`pt-BR`), posições clássicas em domínio público verificadas e avaliação transparente por **Tablebases Syzygy** e **Stockfish**.

---

## 1. Política de autoria e referências pedagógicas

Todo o texto teórico, listas de princípios, checklists, comentários lance a lance e perguntas interativas são de **autoria original do ChessForge em `pt-BR`**. Obras clássicas servem estritamente como referências pedagógicas bibliográficas — sem reprodução de seleções, diagramas protegidos ou comentários autorais:

- *100 Endgames You Must Know* — Jesús de la Villa.
- *Silman's Complete Endgame Course* — Jeremy Silman.
- *Dvoretsky's Endgame Manual* — Mark Dvoretsky.
- *Chess Fundamentals* — José Raúl Capablanca.
- *Endgame Strategy* — Mikhail Shereshevsky.

Estudos clássicos históricos em domínio público (como **Saavedra, 1895** e **Réti, 1921**) são validados independentemente via `cozy-chess` (Rust) e `chess.js` (TypeScript).

---

## 2. Currículo estruturado: 40 módulos em 4 níveis

Implementado em `src-tauri/src/endgames/catalog_40.rs`:

### Nível Básico (8 módulos)
1. Mate de rei e dama (`kq_vs_k`)
2. Mate de rei e torre (`kr_vs_k`)
3. Mate de duas torres (`krr_vs_k`)
4. Evitar afogamento (`avoid_stalemate`)
5. Oposição (`opposition`)
6. Regra do quadrado (`rule_of_square`)
7. Promoção (`pawn_promotion`)
8. Casas-chave (`key_squares`)

### Nível Fundamental e Intermediário (12 módulos)
9. Rei e peão contra rei (`kp_vs_k`)
10. Peões passados (`passed_pawns`)
11. Peões distantes (`outside_passed_pawn`)
12. Peão de torre (`rook_pawn_endgame`)
13. Zugzwang (`zugzwang_endgame`)
14. Triangulação (`triangulation`)
15. Casas correspondentes (`corresponding_squares`)
16. Posição de Lucena (`lucena`)
17. Posição de Philidor (`philidor`)
18. Finais básicos de torres (`basic_rook_endgames`)
19. Finais de bispos (`bishop_endgames`)
20. Finais de cavalos (`knight_endgames`)

### Nível Avançado e Competitivo (14 módulos)
21. Posição de Vancura (`vancura`)
22. Defesa de lado curto (`short_side_defense`)
23. Finais de torres com múltiplos peões (`rook_multi_pawn`)
24. Finais de bispos da mesma cor e cores opostas (`same_opposite_bishops`)
25. Bispo contra cavalo (`bishop_vs_knight`)
26. Torre contra peça menor (`rook_vs_minor`)
27. Dama contra peão (`queen_vs_pawn`)
28. Dama contra torre (`queen_vs_rook`)
29. Finais de damas (`queen_endgames`)
30. Fortalezas (`fortresses`)
31. Finais de peças menores (`minor_piece_endgames`)
32. Conversão de vantagem material e posicional (`converting_advantage`)
33. Transição do meio-jogo para o final (`middlegame_to_endgame`)
34. Defesa de posições difíceis (`defending_difficult`)

### Nível Especialista (6 módulos)
35. Mate de bispo e cavalo (`kbn_vs_k`)
36. Estudos clássicos: Saavedra e Réti (`classic_studies_saavedra_reti`)
37. Finais complexos (`complex_endgames`)
38. Técnicas avançadas de defesa (`advanced_defense`)
39. Problemas de cálculo preciso (`precise_calculation`)
40. Posições críticas de partidas de grandes mestres (`gm_critical_endgames`)

---

## 3. Os 10 modos de estudo suportados

1. **Lição demonstrativa (`demo_lesson`):** navegação lance a lance sobre `<Board>` com explicação técnica e dupla validação `cozy-chess` + `chess.js`.
2. **Explicação interativa (`interactive_explanation`):** checkpoints conceituais para testar reconhecimento de casas-chave, planos e recursos defensivos.
3. **Exercício de escolha de lance (`move_choice`):** validação multicamada aceitando todas as soluções equivalentes que preservam o resultado exigido.
4. **Prática completa contra engine (`vs_engine`):** partida completa a partir da posição do final contra o **Stockfish local** (usando `SyzygyPath` quando instalado) ou contra o **oponente determinístico de finais embutido** quando 100% offline sem binário configurado.
5. **Avaliação sem dicas (`no_hints_exam`):** dicas bloqueadas; contabiliza independência de dicas para o domínio do módulo.
6. **Defesa de posições inferiores (`defense_inferior`):** foco em segurar empates, fortalezas, Philidor, Vancura e lado curto.
7. **Conversão de posições ganhas (`convert_winning`):** conversão técnica evitando afogamentos e estouro da regra dos 50 lances.
8. **Treinamento cronometrado (`timed_training`):** cronômetro configurável medindo tempo e precisão sob pressão competitiva.
9. **Revisão espaçada (`spaced_repetition`):** prioriza posições vencidas no agendador **FSRS-5** (`endgame_exercise_retention`).
10. **Finais das próprias partidas (`own_games_endgames`):** sessões montadas automaticamente com posições extraídas dos finais reais do usuário (`endgame_personal_exercises`).

---

## 4. Metodologia de avaliação, Tablebases Syzygy e Stockfish

A avaliação de cada lance em `src-tauri/src/endgames/evaluator.rs` segue uma hierarquia explícita de autoridade e transparência:

### Camada 1 — Regras exatas e estado da partida (`cozy-chess`)
- Validação rigorosa de legalidade da FEN e do lance UCI (incluindo subpromoções como `c7c8r` e `e7e8n`).
- Rastreamento explícito do **relógio da regra dos 50 lances (`halfmove_clock`)**: lances de peão e capturas zeram o relógio para `0`; lances quietos incrementam `+1`. Ao atingir `100` meios-lances, aplica empate oficial FIDE (rejeitando lances que desperdiçam vitória e aceitando empates defensivos).
- Detecção imediata de xeque-mate (`GameStatus::Won`, `DTM = 0`, `DTZ = 0`), afogamento (`GameStatus::Drawn`) e material insuficiente (`KvK`, `KNvK`, `KBvK`, `KBvKB` mesma cor).

### Camada 2 — Distinção rigorosa entre WDL, DTZ, Mate e Regra dos 50 lances
- **WDL (*Win / Draw / Loss*):** classificação teórica exata em 5 níveis considerando a regra dos 50 lances (`Win`, `CursedWin`, `Draw`, `BlessedLoss`, `Loss`).
  - *Vitória amaldiçoada (`CursedWin`)*: posição teoricamente ganha que exige mais de 100 meios-lances sem captura/avanço de peão (`halfmove_clock + |dtz| > 100`), empatando pela regra dos 50 lances.
  - *Derrota abençoada (`BlessedLoss`)*: lado defensivo salvo pela regra dos 50 lances.
- **DTZ (*Distance to Zero*):** distância em meios-lances até a próxima captura ou lance de peão — **nunca confundida com distância até o mate (DTM)**.
- **Mate (*DTM*):** número exato de lances inteiros até o xeque-mate quando conhecido.
- Posições com direito de roque ativo ou mais de 7 peças são sinalizadas explicitamente como fora de escopo Syzygy.

### Camada 3 — Aceitação de todas as soluções equivalentes com Syzygy / Oráculo Exato
- Quando tablebases Syzygy locais estão instaladas para a assinatura material da posição (`piece_count <= probe_limit`) — ou quando o **oráculo elementar bilateral exato** cobre a posição (`mate-in-1`, `KQvK`, `KRvK`, empate imediato) — o avaliador consulta o estado **antes** e **após** o lance jogado, invertendo o WDL da perspectiva do adversário.
- **Todo lance legal que preserve exatamente o resultado exigido** (`Win` sem cair em `CursedWin`/`Draw` para objetivos de conversão; `Draw`/`BlessedLoss`/`Win` para objetivos de defesa) é **aceito automaticamente**, mesmo que diferente do lance curatorial principal.

### Camada 4 — Fallback transparente para Stockfish e limites de confiança
- Quando não há tablebase Syzygy local para a posição:
  1. Aceita o lance curatorial principal e todas as alternativas em `equivalent_moves_uci`;
  2. Se o usuário jogar outro lance legal e houver **Stockfish local** configurado, avalia a posição resultante (`depth = 14`, `nodes <= 200.000`) e compara o resultado com o objetivo exigido, marcando `validationSource = "stockfish_heuristic"` e exibindo explicitamente as **limitações de confiança** (efeito horizonte e ausência de certeza exata de DTZ para a regra dos 50 lances);
  3. Sem Syzygy nem Stockfish configurado, marca `validationSource = "offline_curated_only"` e informa honestamente que apenas o gabarito curatorial e as regras elementares exatas foram aplicados.

### Instalação opcional de pacotes Syzygy (Windows e Android)
- **3–4 peças (~70 MB, WDL+DTZ):** recomendado para Android e notebooks com pouco espaço.
- **3–5 peças (~1,0 GiB, WDL+DTZ):** equilíbrio ideal para Windows e Android com bom armazenamento.
- **6 peças (~68 GiB WDL / ~150 GiB WDL+DTZ):** expansão opcional somente para desktop Windows com SSD.
- **7 peças (seletiva — base completa > 18 TiB):** nunca exigida; apenas subconjuntos pontuais no desktop.
- Validação automática de cabeçalhos binários (`.rtbw` = `71 E8 23 5D`, `.rtbz` = `D7 66 0C A5`) e detecção de pares DTZ ausentes.

---

## 5. Integração com as partidas reais do jogador

Implementada em `src-tauri/src/endgames/player_analysis.rs`:
- Exclui estritamente partidas de preparação contra adversários (`games.ownership != 'opponent'`).
- Classifica cada posição real de final em `game_move_analyses` por composição material exata (`pawn`, `rook`, `bishop`, `opposite_bishops`, `knight`, `bishop_vs_knight`, `rook_vs_minor`, `queen`, `queen_vs_rook`, `complex`).
- Detecta automaticamente:
  - **Vitórias teóricas desperdiçadas** (`win_pct_before >= 82%` caindo para `<= 60%` sem vencer a partida);
  - **Empates não preservados** (`win_pct_before` entre `38%` e `62%` despencando para `<= 25%`);
  - **Erros recorrentes de final** (`mistake`/`blunder` com queda >= 12% ou tags `move_diagnostic_tags` com `phase = 'endgame'`).
- Mapeia deficiências diretamente para recomendações de módulos específicos dos 40 módulos e **converte automaticamente posições reais validadas via `cozy-chess`** em exercícios em `endgame_personal_exercises`, prontos para prática no modo **`Finais das próprias partidas`**.

---

## 6. Regra de domínio e persistência (SQLite v15)

- Concluir apenas a lição demonstrativa + checkpoint interativo limita a pontuação a **20%** (`studying`) — **nunca** concede domínio (`mastered`).
- Domínio real requer acertos práticos, acertos sem dicas e consolidação em revisões **FSRS-5** (`endgame_module_progress`, `endgame_exercise_retention`, `endgame_sessions`, `endgame_personal_exercises`).
