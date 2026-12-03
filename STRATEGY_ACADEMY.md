# ChessForge Strategy Academy

Academia independente e aprofundada de **meio-jogo, avaliação posicional e cálculo estratégico**, acessível na aba própria **`Meio-jogo`** tanto no **Windows x64** quanto no **Android (`arm64-v8a`)**, operando 100% localmente sobre SQLite (migração v16) e `cozy-chess` + `chess.js`.

## 1. Currículo Completo — 28 Conceitos Obrigatórios

Todo o conteúdo explicativo, critérios de avaliação, planos das Brancas e Pretas, erros comuns e questões de compreensão são **100% originais em `pt-BR`**, acompanhados de **28 partidas modelo históricas de domínio público** verificadas lance a lance por `cozy-chess` (Rust) e `chess.js` (TypeScript).

### Grupo 1 — Avaliação & Estruturas de Peões (12 conceitos)
1. **Princípios de avaliação posicional** (`positional_evaluation`) — Capablanca vs. Tartakower (Nova York, 1924)
2. **Estruturas de peões** (`pawn_structures`) — Pillsbury vs. Tarrasch (Hastings, 1895)
3. **Peão isolado da dama (IQP)** (`iqp`) — Rubinstein vs. Tarrasch (San Sebastián, 1912)
4. **Peões pendentes** (`hanging_pawns`) — Euwe vs. Alekhine (Campeonato Mundial, 1935)
5. **Estrutura Carlsbad** (`carlsbad`) — Botvinnik vs. Flohr (Match, 1933)
6. **Estrutura Maroczy** (`maroczy`) — Maróczy vs. Teichmann (Viena, 1908)
7. **Estruturas típicas da Siciliana** (`sicilian_structures`) — Najdorf vs. Ståhlberg (Mar del Plata, 1942)
8. **Estruturas da Francesa** (`french_structures`) — Nimzowitsch vs. Capablanca (São Petersburgo, 1914)
9. **Estruturas da Caro-Kann** (`caro_kann_structures`) — Alekhine vs. Capablanca (AVRO, 1938)
10. **Estruturas da Índia do Rei** (`kings_indian_structures`) — Euwe vs. Bogoljubow (Zurique, 1934)
11. **Maiorias de peões** (`pawn_majorities`) — Lasker vs. Capablanca (São Petersburgo, 1914)
12. **Peões passados no meio-jogo** (`passed_pawns_middlegame`) — Nimzowitsch vs. Rubinstein (Dresden, 1926)

### Grupo 2 — Peças, Espaço & Dinâmica Posicional (10 conceitos)
13. **Colunas abertas e semiabertas** (`open_semiopen_files`) — Rubinstein vs. Schlechter (San Sebastián, 1912)
14. **Postos avançados** (`outposts`) — Pillsbury vs. Lasker (São Petersburgo, 1896)
15. **Bispos bons e ruins** (`good_bad_bishops`) — Capablanca vs. Marshall (Nova York, 1918)
16. **Par de bispos** (`bishop_pair`) — Tarrasch vs. Steinitz (Viena, 1898)
17. **Mobilidade** (`mobility`) — Capablanca vs. Lasker (Havana, 1921)
18. **Espaço** (`space`) — Botvinnik vs. Capablanca (AVRO, 1938)
19. **Profilaxia** (`prophylaxis`) — Modelo Clássico Ruy López (`9.h3!`)
20. **Restrição** (`restriction`) — Nimzowitsch vs. Sämisch (Copenhague, 1923)
21. **Iniciativa** (`initiative`) — Morphy vs. Anderssen (Paris, 1858)
22. **Compensação** (`compensation`) — Marshall vs. Capablanca (Nova York, 1918)

### Grupo 3 — Operações Estratégicas & Transições (6 conceitos)
23. **Sacrifícios posicionais** (`positional_sacrifices`) — Alekhine vs. Réti (Baden-Baden, 1925)
24. **Ataques ao rei** (`king_attacks`) — Steinitz vs. Von Bardeleben (Hastings, 1895)
25. **Defesa** (`defense_strategy`) — Lasker vs. Schlechter (Campeonato Mundial, 1910)
26. **Contrajogo** (`counterplay`) — Euwe vs. Grünfeld (Karlsbad, 1929)
27. **Trocas estratégicas** (`strategic_exchanges`) — Capablanca vs. Janowski (Nova York, 1916)
28. **Transição para finais** (`endgame_transition`) — Capablanca vs. Bernstein (San Sebastián, 1911)

## 2. Laboratório de Cálculo Estratégico (9 Categorias)

O laboratório implementa todas as **9 categorias obrigatórias** sem limitar o cálculo à reprodução mecânica de uma única PV da engine:

1. `candidate_moves` — Identificação de lances candidatos
2. `variation_visualization` — Visualização de variantes
3. `blind_calculation` — Cálculo sem mover peças (`is_blind_mode = true`, tabuleiro bloqueado para arrasto)
4. `resulting_evaluation` — Avaliação de posições resultantes
5. `alternative_comparison` — Comparação de alternativas
6. `opponent_threats` — Ameaças adversárias
7. `forcing_moves` — Lances forçados
8. `intermediate_moves` — Lances intermediários (*Zwischenzug*)
9. `unexpected_defenses` — Defesas inesperadas

**Como funciona a avaliação livre:**
- O jogador escreve sua **variante livre** (SAN com ou sem números de lance ou UCI, ex.: `9. Bb5+ Bd7 10. Bxd7+ Kxd7 11. Qxd4` ou `e1g1`), seleciona sua **avaliação posicional** da posição resultante e registra seu **raciocínio estratégico** em texto.
- O frontend pré-valida em tempo real via `chess.js` ([`strategyValidation.ts`](src/domain/strategyValidation.ts)); o backend Rust revalida integralmente via `cozy-chess` ([`calculation_lab.rs`](src-tauri/src/strategy/calculation_lab.rs)), calcula o `resulting_fen` exato e classifica entre:
  - `primary_plan` (Plano principal)
  - `defensible_alternative` (Alternativa defensável aceita)
  - `practical_acceptable` (Decisão prática aceitável)
  - `objective_error` (Erro objetivo)
- Quando uma variante livre foge das linhas curadas e há Stockfish local configurado, o backend audita objetivamente a variação de avaliação (sem jamais inventar planos fictícios). Todo registro é gravado em `strategy_calculation_logs` e atualiza o cronograma **FSRS-5** do conceito.

## 3. Partidas Modelo & Modo "Adivinhe o Lance" (5 Categorias)

Cada um dos 28 conceitos traz uma partida histórica de domínio público com momento crítico interativo no tabuleiro, questão de compreensão, variante ilustrativa verificada e o modo **Adivinhe o Lance** diferenciando estritamente todas as **5 categorias obrigatórias**:

1. `master_played` — **Lance jogado pelo mestre**
2. `engine_preferred` — **Lance preferido pela engine**
3. `equivalent_alternative` — **Alternativa equivalente**
4. `practical_acceptable` — **Decisão prática aceitável**
5. `objective_error` — **Erro objetivo**

## 4. Política Explícita sobre Limitações da Engine

> *Engines avaliam muito bem tática concreta de curto/médio prazo, mas podem subestimar complexidade prática humana, fortalezas de longo prazo e clareza de planos. O ChessForge nunca inventa justificativas estratégicas fictícias a partir de centipeões e distingue sempre lance do mestre, preferência da engine, alternativas equivalentes, decisões práticas e erros objetivos.*

- Toda explicação estratégica apresentada é curada editorialmente; quando o fallback Stockfish atua sobre uma variante livre adicional, o aplicativo exibe apenas o valor numérico/profundidade da engine e o diagnóstico objetivo da variação, **nunca** fabricando texto estratégico sintético.
- **Teto pedagógico de leitura:** marcar apenas a lição teórica (`10%`) e a partida modelo (`10%`) limita a pontuação de domínio a no máximo `20%` (`studying`); alcançar `mastered` exige decisões acertadas em *Adivinhe o Lance*, variantes defensáveis no *Laboratório de Cálculo* e revisões espaçadas **FSRS-5**.

## 5. Integração Cruzada (Aberturas, Finais e Partidas Reais)

- **Aberturas (`Opening Academy`):** cada conceito referencia slugs verificados de `openings::catalog_37` e contabiliza quantas partidas pessoais do usuário ocorrem nessas famílias (isolando estritamente `games.ownership != 'opponent'`).
- **Finais (`Endgame Academy`):** cada conceito referencia módulos verificados de `endgames::catalog_40`, ligando estruturas de meio-jogo diretamente aos finais técnicos resultantes (ex.: IQP → Bispo vs. Cavalo; Ruy López das Trocas → Peão passado distante; Transição para finais → Conversão de vantagem).
- **Erros recorrentes nas partidas reais:** `analyze_player_strategy_integration` ([`integration.rs`](src-tauri/src/strategy/integration.rs)) cruza `move_diagnostic_tags` (`phase = 'middlegame'`, excluindo `ownership = 'opponent'`) com `game_opening_index` e `games.eco`/`opening_name` para recomendar lições priorizadas com link direto à revisão da partida de origem.

## 6. Arquitetura e Persistência (Migração v16)

- **Backend Rust:** [`src-tauri/src/strategy/`](src-tauri/src/strategy/mod.rs) (`schema.rs`, `catalog_28.rs`, `calculation_lab.rs`, `integration.rs`, `mod.rs`), com 8 comandos Tauri IPC assíncronos em `spawn_blocking`.
- **Migração SQLite v16:** [`016_strategy_academy.sql`](src-tauri/migrations/016_strategy_academy.sql) (`strategy_concept_progress`, `strategy_calculation_logs`, `strategy_guess_logs`).
- **Frontend:** [`StrategyAcademyView.tsx`](src/components/StrategyAcademyView.tsx), [`strategyValidation.ts`](src/domain/strategyValidation.ts) e [`strategyAcademyPreview.ts`](src/domain/strategyAcademyPreview.ts), montado como subaba padrão **`Strategy Academy (28 Conceitos)`** dentro da aba independente **`Meio-jogo`** (preservando as subabas existentes `Currículo de Meio-jogo` e `Prática de Defesa & Conversão`).
