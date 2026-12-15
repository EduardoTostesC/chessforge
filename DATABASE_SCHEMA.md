# Banco SQLite

Arquivo `chessforge.sqlite3` no diretório de dados locais do aplicativo, normalmente `%LOCALAPPDATA%\app.chessforge.desktop` no Windows. O SQLite distribuído com `rusqlite` opera com WAL, `PRAGMA synchronous = NORMAL`, chaves estrangeiras habilitadas e tempo de espera de 5 segundos para bloqueios. A preparação do banco é cacheada em memória por caminho com verificação rápida de `PRAGMA user_version` para evitar contenção de `journal_mode = WAL` em conexões subsequentes e ainda detectar substituições externas do arquivo.

A versão é registrada em `PRAGMA user_version`. A preparação executa as migrações pendentes de forma não destrutiva em uma transação imediata (`TransactionBehavior::Immediate`):
- **v2:** adiciona o catálogo local (`games`).
- **v3:** adiciona sincronização online (`game_sources`, `chesscom_archives`, `lichess_checkpoints`, `sync_cooldowns`).
- **v4:** adiciona metadados de catálogo (`eco`, `white_elo`, `black_elo`, `time_control`, `search_folded`) com backfill automático.
- **v5:** adiciona tombstones de exclusão (`deleted_game_sources`).
- **v6:** adiciona perfis locais (`player_profiles`), múltiplas contas vinculadas (`player_accounts`), preferência `sync_on_startup`, histórico de sincronizações (`sync_runs`), partidas rejeitadas (`sync_rejected_games`), snapshots restauráveis em `deleted_game_sources` e metadados ricos normalizados em `games` e `game_sources` com backfill automático.
- **v7:** adiciona limites configuráveis de recursos em `application_settings` (`analysis_threads`, `analysis_hash_mb`, `background_analysis_threads`), cache persistente de avaliações (`position_eval_cache`), resultados de análise lance a lance (`game_analyses`, `game_move_analyses`) e fila persistente de processamento (`analysis_queue_jobs`).
- **v8:** adiciona as tabelas do **ChessForge Player Intelligence** (`game_intelligence_index` e `move_diagnostic_tags`), persistindo fase da partida, marcos de vantagem/inferioridade, contagem de oportunidades relevantes e múltiplos rótulos verificáveis de erro com confiança e evidência (`intel_version = 'cf-intel-v1'`).
- **v9:** adiciona as tabelas do **ChessForge Opening Intelligence e FSRS-5** (`game_opening_index`, `game_opening_positions`, `repertoires`, `repertoire_nodes`, `repertoire_edges`, `repertoire_reference_games`, `srs_cards` e `srs_review_logs`), com índice parcial único `srs_cards_opening_error_unique` para deduplicar cartões de erro de abertura (`source_kind = 'opening_error'`) onde `repertoire_id IS NULL`.
- **v10:** adiciona as tabelas da **ChessForge Academy e do ChessForge Adaptive Coach** (`academy_exercises`, `academy_attempts`, `academy_import_runs`, `coach_profiles`, `coach_plans` e `coach_session_logs`), unificando exercícios Lichess CC0, exercícios gerados das próprias partidas e currículo original sob o mesmo agendador FSRS-5 e persistindo planos adaptativos e aderência. Aplicativos anteriores não abrem bancos já migrados para a versão 10.

| Tabela | Conteúdo |
| --- | --- |
| `application_settings` | Linha única com caminho da engine, tema (`dark`/`light`), `sync_on_startup`, `analysis_threads` (1–16), `analysis_hash_mb` (16–1024) e `background_analysis_threads` (1–8) |
| `analysis_workspace` | Linha única com PGN, cursor, orientação e data UTC da última gravação |
| `player_profiles` | Perfis locais de jogadores (`display_name`, `is_primary`) |
| `player_accounts` | Múltiplas contas públicas Chess.com e Lichess vinculadas a um perfil (`auto_sync`, `last_synced_at_ms`, `last_reconciled_at_ms`, `UNIQUE (platform, username)`) |
| `games` | PGN original (nunca mutado pela análise), FEN inicial, metadados de cabeçalho, `ownership`, `profile_id`, `player_color`, timestamps reais, modalidade bruta/normalizada/método, controle de tempo bruto/normalizado/inicial/incremento, ECO, abertura, término, `rated`, `source_url`, `has_clocks`, `clocks_json`, `analysis_status` (`pending`/`analyzed`), ratings e `search_folded` |
| `game_sources` | Proveniência por plataforma `(platform, external_id)` ligada a `games` (`ON DELETE CASCADE`) e opcionalmente a `player_accounts` |
| `deleted_game_sources` | Tombstones `(platform, external_id, deleted_at, white, black, played_on, source_url, pgn)` gravados na exclusão com snapshot restaurável |
| `sync_runs` | Histórico de execuções de sincronização (`mode`, `status`, contadores, `resume_cursor`, `error_message`) |
| `sync_rejected_games` | Partidas/registros NDJSON rejeitados com motivo, contagem de tentativas e `raw_pgn` para reprocessamento |
| `chesscom_archives` / `lichess_checkpoints` / `sync_cooldowns` | Cache mensal com validadores HTTP (`ETag`, `Last-Modified`), checkpoint temporal e prazo de cooldown após HTTP 429 |
| `position_eval_cache` | Cache persistente de avaliações UCI indexado por `cache_key` SHA-256, armazenando `position_fen`, `halfmove_clock`, `history_fingerprint`, `engine_name`, `nnue_network`, `options_json`, `budget_json`, `algo_version`, `best_move`, `depth`, `nodes`, `nps`, `time_ms`, `lines_json`, timestamps e `hit_count` |
| `game_analyses` | Resumo persistido por partida (`UNIQUE (game_id)`): engine, NNUE, `algo_version`, perfil, orçamento, status (`running`/`completed`/`partial`/`cancelled`/`failed`), cobertura %, lances de baixa confiança, precisão e ACPL individuais (com contagem de amostras), contagens por categoria, lances críticos, tempo decorrido, nós totais e acertos de cache |
| `game_move_analyses` | Avaliação detalhada por meio-lance (`PRIMARY KEY (analysis_id, ply)`): lance UCI/SAN, FEN antes/depois, snapshots de avaliação, profundidades, probabilidades esperadas e perda $\Delta W$, WDL esperado, CPL, precisão, classificação, `best_move_uci`, alternativas MultiPV, motivo objetivo, flags `is_critical`/`low_confidence`/`budget_comparable`, `clock_sec` e `time_spent_sec` |
| `analysis_queue_jobs` | Fila persistente de análise em lote/individual ordenada por `(status, priority_score DESC, id ASC)` priorizando partidas recentes (`played_at_ms`) e suportando pausa, retomada, cancelamento, `force_reprocess` e recuperação automática de jobs `running` após reinício do aplicativo |
| `game_intelligence_index` | Índice por análise (`analysis_id`, `game_id`, `intel_version`) registrando marcos de vantagem/inferioridade (`white/black_reached_winning`, `white/black_reached_inferior`) e contagem de oportunidades relevantes por padrão (`opportunities_json`) |
| `move_diagnostic_tags` | Rótulos verificáveis de erro por meio-lance (`UNIQUE (analysis_id, ply, pattern)`), armazenando `side`, `phase`, `pattern` (19 categorias), `confidence`, `win_pct_loss`, `cpl`, `evidence` textual objetiva, `under_time_pressure` e `intel_version` |
| `game_opening_index` | Índice por partida (`game_id`, `index_version`, `eco`, `full_name`, `opening_name`, `variation`, `subvariation`, `book_ply`, `matched_by_transposition`, `book_pos_key`) construído a partir da base oficial CC0 `lichess-org/chess-openings` sem depender apenas do cabeçalho `[ECO]` |
| `game_opening_positions` | Posições até 32 meios-lances por partida (`game_id`, `ply`, `pos_key`, `side_to_move`, `next_move_uci`, `next_move_san`, `next_pos_key`) indexadas em `(pos_key, next_move_uci)` para o Explorador de Aberturas com reconhecimento de transposições |
| `repertoires` | Repertórios editáveis por cor (`white`/`black`), nome, descrição, `root_fen` e timestamps |
| `repertoire_nodes` | Nós posicionais únicos por `(repertoire_id, pos_key)` (grafo dirigido acíclico que converge transposições sem duplicar subárvores), armazenando `fen`, `comment`, `markings_json`, `eco` e `opening_name` |
| `repertoire_edges` | Arestas `(repertoire_id, parent_pos_key, move_uci)` → `child_pos_key` com `move_san`, `is_mainline`, `is_preferred`, `priority_order`, `comment` e `nag` |
| `repertoire_reference_games` | Vínculo entre `(repertoire_id, pos_key, game_id)` e nota de referência para partidas modelo do catálogo |
| `srs_cards` | Cartões de revisão espaçada **FSRS-5** (`algo_version = 'fsrs-5-v1'`, `source_kind` = `repertoire` ou `opening_error`, `pos_key`, `fen`, `color`, `expected_moves_json` com alternativas equivalentes, `state`, `stability`, `difficulty`, `reps`, `lapses`, `due_at_ms`, `last_review_ms`, `scheduled_days`), com índice parcial único `srs_cards_opening_error_unique` |
| `srs_review_logs` | Histórico completo de revisões por cartão (`card_id`, `reviewed_at_ms`, `rating`, `played_move_uci`, `was_correct`, `stability_before/after`, `difficulty_before/after`, `elapsed_days`, `scheduled_days`, `algo_version`) |
| `academy_exercises` | Exercícios unificados (`source_kind`: `lichess_cc0`, `own_game`, `original_curriculum`) com procedência/licença explícitas, `prompt_fen` (sempre após aplicação de `setup_move_uci`), `solution_uci_json`, `equivalent_first_moves_json`, categoria/fase/temas/padrão de erro/tipo de final/ECO, pontuação pedagógica, prioridade e estado **FSRS-5** (`srs_state`, `srs_stability`, `srs_difficulty`, `srs_due_at_ms`, `srs_algo_version = 'fsrs-5-v1'`) |
| `academy_attempts` | Histórico completo de tentativas e avaliação (`exercise_id`, `mode`, `solved`, `attempts_count`, `hints_used`, `elapsed_ms`, `used_equivalent_alt`, `fsrs_rating`, `stability_before/after`, `difficulty_before/after`, `retrievability_before`, `scheduled_days`, `attempted_at_ms`) |
| `academy_import_runs` | Auditoria de importações streaming incrementais da base Lichess CC0 (`source_mode`, `source_ref`, `dataset_version`, linhas varridas/importadas/filtradas/inválidas, `filter_json`, status e timestamps) |
| `coach_profiles` | Configuração singleton do Treinador Adaptativo (`daily_minutes`, `training_days_json`, `primary_modality`, `chess_goal`, `next_tournament_name/date`, `study_preferences_json`, metas semanais configuráveis) |
| `coach_plans` | Snapshots persistidos dos planos adaptativos (`cf-coach-v1`), armazenando `trigger_reason`, alocação por pilar, rotina diária, semanal, marcos mensais, justificativas e sinais observados |
| `coach_session_logs` | Registro de sessões concluídas (`plan_id`, `date_ymd`, `block_pillar`, `title`, `planned_minutes`, `completed_minutes`, `completed`, `notes`) para cálculo de aderência |

### Chave canônica do cache de avaliações (`position_eval_cache`)

Para nunca reutilizar indevidamente uma avaliação quando a **regra dos 50 lances** ou a **repetição tripla** alteram o valor da posição, a `cache_key` (SHA-256) combina obrigatoriamente:
1. Os 4 primeiros campos da FEN (`position_fen`);
2. O contador exato `halfmove_clock` (5º campo da FEN);
3. `history_fingerprint`: hash SHA-256 do multiconjunto de posições ocorridas desde o último lance irreversível (lance de peão ou captura);
4. `engine_name` (ex.: `Stockfish 19`) e `nnue_network` (ex.: `nn-1a298aa575a0.nnue`);
5. `options_json` (`multiPv`, threads efetivas, `hashMb`, `uciShowWdl`);
6. `budget_json` (`depth`, `timeMs`, `nodes`, `multiPv`);
7. `algo_version` (`cf-eval-v1`).

Qualquer entrada corrompida (JSON inválido em `lines_json`) é removida automaticamente na leitura e reavaliada sem abortar a análise da partida.

### Deduplicação, filtros combináveis e paginação estável

- A chave SHA-256 (`chessforge-local-game-v1`) e a desambiguação remota (`chessforge-remote-game-v2`) preservam o PGN original sem mutação (a exportação de PGN anotado gera um novo arquivo a partir de `game_analyses`/`game_move_analyses`).
- `catalog::list` combina simultaneamente filtros por busca livre, perfil, conta, propriedade, plataforma, modalidade, período, resultado absoluto e relativo, cor, rating, abertura/ECO, adversário e status de análise (`pending`/`analyzed`), com paginação keyset determinística (`PageCursor { sortValue, id }`).


### Migração v11 — Preparação Competitiva Pro (`011_competitive_prep_pro.sql`)

| Tabela / Índice | Responsabilidade |
| --- | --- |
| `game_position_hashes` | Índices B-tree de 64 bits (`pos_hash`, `pawn_hash`) acompanhados das chaves canônicas completas (`pos_key`, `pawn_key`) por `(game_id, ply)` para busca por posição exata e estrutura de peões com zero falsos positivos por colisão |
| `game_move_sequences` | Sequência canônica UCI validada (`moves_uci`), classificação de abertura CC0 (`opening_pos_key`, `opening_eco`, `opening_name`) e versão de indexação incremental (`indexed_version`) |
| `games_fts` (**SQLite FTS5**) | Tabela virtual `fts5` com `tokenize='unicode61 remove_diacritics 2'` para busca textual tolerante a acentos em bases grandes, sincronizada incrementalmente e limpa na exclusão de partidas |
| `tournaments`, `tournament_prep_items`, `tournament_rounds` | Cadastro de torneios, checklist pré-torneio gerado por evidências reais e acompanhamento/revisão pós-rodada |
| `opponent_profiles`, `opponent_game_links` | Perfis de adversários vinculados exclusivamente a partidas `games.ownership = 'opponent'`, mantendo isolamento total das métricas pessoais |
| `configured_engines`, `syzygy_settings` | Cadastro máquina-local de múltiplas engines UCI (com perfis de recursos, `UCI_Elo` e `Skill Level`) e pastas locais de tablebases Syzygy (`.rtbw`/`.rtbz`) |

### Migração v12 — Plataforma Educacional & Academia Profissional (`012_educational_academy_platform.sql`)

| Tabela / Índice | Responsabilidade |
| --- | --- |
| `edu_packages` | Registro de pacotes curriculares versionados (`cf-edu-pack-v1`): manifesto, versão SemVer, domínio, autor, licença, origem, idioma, nível, `review_status`, `content_sha256`, tamanho em bytes, flag `is_optional` e `is_installed` |
| `edu_courses`, `edu_modules`, `edu_chapters`, `edu_lessons` | Hierarquia educacional completa armazenando objetivos pedagógicos, pré-requisitos orientativos, explicação `pt-BR`, diagramas FEN, exemplos PGN, árvore de variantes, atividades (todos os 12 tipos), referências bibliográficas e status de revisão editorial |
| `edu_lesson_progress` | Progresso e domínio de 4 pilares por `lesson_id` (`read_completed`, acertos/tentativas regulares, independência de dicas, acertos em posições inéditas, estado **FSRS-5** completo e `user_notes`). **Sem `ON DELETE CASCADE`** para `edu_lessons`, garantindo preservação total em atualizações ou desinstalações de pacotes |
| `edu_activity_attempts` | Histórico completo de tentativas avaliadas por atividade (`activity_kind`, `is_unseen`, `passed`, `used_hint`, `submitted_answer`, `elapsed_ms`, `score_pct`, `attempted_at_ms`), também preservado independentemente do ciclo de vida do pacote |
| `edu_diagnostic_assessments` | Avaliações diagnósticas iniciais recomendando nível inicial por domínio sem bloquear acesso voluntário a qualquer curso |

### Migração v13 — ChessForge Tactical Academy (`013_tactical_academy.sql`)

| Tabela / Índice | Responsabilidade |
| --- | --- |
| `tactical_theme_index` | Índice incremental normalizado `(exercise_id, theme_slug)` mapeando todos os exercícios locais (Lichess CC0, próprios e originais) às 31 trilhas táticas por dificuldade e popularidade |
| `tactical_offline_packs` | Catálogo dos 3 pacotes táticos offline opcionais (leves para Android e Windows), controlando instalação/remoção sob demanda sem exigir base milionária |
| `tactical_user_profile` | Rating tático adaptativo (`tactical_rating`, `rating_rd`), recorde sem dicas/velocidade e métricas **estritamente separadas** entre reconhecimento de posições conhecidas (`known_*`) e resolução de posições inéditas (`novel_*`) |
| `tactical_sessions` | Persistência integral de sessões nos 12 modos de treinamento (suportando pausa/interrupção, retomada, vidas, cronômetro, bloqueio de dicas e filtro de posições inéditas) |
| `tactical_repetition_sets`, `tactical_repetition_cycles`, `tactical_repetition_cycle_items` | Sistema original de ciclos de repetição intensiva (tamanhos configuráveis 50–500+, metas progressivas adaptadas por precisão, tempo, erros, dicas e delta de retenção entre ciclos) |

### Migração v14 — ChessForge Opening Academy (`014_opening_academy.sql`)

| Tabela / Coluna | Responsabilidade |
| --- | --- |
| `repertoires.modality_scope` | Escopo de ritmo do repertório pessoal (`all`, `blitz`, `rapid`, `classical`), preservado também na exportação/restauração portátil `.cfbackup` |
| `opening_course_progress` | Progresso pedagógico por família de abertura (`studied_levels_json`, lições, exercícios, prova de domínio, pontuação/status de domínio, estado completo **FSRS-5** e anotações pessoais `user_notes`) |
| `opening_line_retention` | Retenção **FSRS-5** individual por posição/linha `(opening_slug, pos_key, expected_move_uci)` com rastreamento da política de prática adaptativa e cartões gerados por desvios reais |
| `opening_editorial_items` | Pipeline editorial local de conteúdo original em `pt-BR` (`draft` → `auto_validated` → `under_review` → `published` / `rejected`), notas de validação `cozy-chess`, auditoria opcional no Stockfish (`stockfish_checked`, `stockfish_eval_note`), nota do revisor e data de revisão teórica |

### Migração v15 — ChessForge Endgame Academy (`015_endgame_academy.sql`)

| Tabela / Índice | Responsabilidade |
| --- | --- |
| `endgame_module_progress` | Progresso pedagógico nos 40 módulos (`demo_completed`, `interactive_completed`, acertos gerais, sem dicas, defesa, conversão, prática contra engine, pontuação/status de domínio com teto 20% para leitura/demo isolada, estado **FSRS-5** e `user_notes`) |
| `endgame_exercise_retention` | Retenção **FSRS-5** por exercício/posição de final (`exercise_key`, `module_slug`, `fen`, `goal`, `expected_moves_json`, `last_validation_source` e agendamento) |
| `endgame_sessions` | Persistência integral de sessões nos 10 modos de estudo de finais (incluindo avaliação sem dicas, defesa, conversão, treinamento cronometrado, FSRS-5 e finais das próprias partidas) |
| `endgame_personal_exercises` | Exercícios de finais convertidos automaticamente das partidas pessoais analisadas (`game_id`, `ply`, `fen`, `endgame_class`, `recommended_module_slug`, `loss_kind` `'wasted_win' \| 'unpreserved_draw' \| 'endgame_error'`, `best_move_uci`/`san` e evidência) |

### Migração v16 — ChessForge Strategy Academy (`016_strategy_academy.sql`)

| Tabela / Índice | Responsabilidade |
| --- | --- |
| `strategy_concept_progress` | Progresso pedagógico nos **28 conceitos** de meio-jogo (`lesson_completed`, `model_game_completed`, `guess_attempts`, `guess_good_decisions`, `calc_attempts`, `calc_defensible`, pontuação/status de domínio com teto 20% para leitura/partida modelo isolada, estado completo **FSRS-5** e anotações pessoais `user_notes`) |
| `strategy_calculation_logs` | Histórico do **Laboratório de Cálculo** (todas as 9 categorias): variante livre proposta (`proposed_line_uci`/`san`), `resulting_fen` validado via `cozy-chess`, avaliação posicional e raciocínio registrados pelo usuário, veredito (`primary_plan`, `defensible_alternative`, `practical_acceptable`, `objective_error`) e `validation_source` |
| `strategy_guess_logs` | Histórico do modo **Adivinhe o Lance** nas 28 partidas modelo, registrando cada decisão classificada estritamente em uma das 5 categorias (`master_played`, `engine_preferred`, `equivalent_alternative`, `practical_acceptable`, `objective_error`) |

### Migração v17 — ChessForge Library (`017_chessforge_library.sql`)

| Tabela / Índice | Responsabilidade |
| --- | --- |
| `library_collections`, `library_authors`, `library_players`, `library_tournaments` | Entidades pesquisáveis com metadados obrigatórios de procedência, autoria, edição, licença, data de importação, permissão de distribuição e nota jurisdicional (incluindo os 12 grandes mestres prioritários com meta editorial somando 825 partidas) |
| `library_reference_books` | Fichas bibliográficas dos 14 livros de referência clássicos e modernos com `copyright_status`, `open_source_url` (Gutenberg `#33870`, `#5614`), `jurisdiction_note` e trava `reference_metadata_only` para obras protegidas |
| `library_games`, `library_studies`, `library_diagrams`, `library_exercises` | Partidas históricas verificadas via `cozy-chess` (com `commentary_author` explicitamente editorial, planos, momentos críticos e variantes), estudos clássicos (Saavedra, Réti, Lucena, Philidor), diagramas e exercícios derivados |
| `library_comments`, `library_cross_refs`, `library_favorites`, `library_study_progress` | Comentários originais vs. pessoais por meio-lance, referências cruzadas (livros ↔ partidas ↔ academias), favoritos universais e progresso de leitura/estudo/Adivinhe o Lance |
| `library_private_pdfs`, `library_private_pdf_links`, `library_notation_conversions` | **Biblioteca Privada de PDFs locais** (`CHECK (is_private = 1)` e `CHECK (distribution_permission = 'private_local_only')`, bloqueio anti-DRM `/Encrypt`, marcadores, notas, PGNs/FENs/exercícios por página) e **Conversor de Notação** (algébrica + descritiva histórica EN/PT) com fluxo obrigatório de revisão humana |
| `library_editorial_packages` | Manifestos de procedência e licença (`content_sha256`, `manifest_json`, status `draft` / `validated` / `reviewed` / `published` / `blocked`) com bloqueio automatizado contra PDFs privados, textos protegidos e falsa atribuição |

### Migração v18 — ChessForge Interactive Books (`018_interactive_books.sql`)

| Tabela / Índice | Responsabilidade |
| --- | --- |
| `books` | Catálogo da aba independente **`Livros`** nas **11 categorias obrigatórias** (`Fundamentos`, `Aberturas`, `Táticas`, `Combinações`, `Meio-jogo`, `Estratégia`, `Ataque`, `Defesa`, `Finais`, `Partidas de mestres`, `Preparação competitiva`), nível recomendado, idioma, `bibliographic_id`, `package_id`/`package_version` (`cf-book-pack-v1`), `content_sha256`, `is_installed` e `is_favorite` |
| `book_editions`, `book_sources` | Edições (ano, editora/repositório, sistema de notação, total de páginas impressas) e fontes (`original_chessforge_pack`, `public_domain_verified`, `authorized_pack`, `private_user_pdf` vinculado sem duplicar binário a `library_private_pdfs.id`, `bibliographic_reference`) |
| `content_permissions`, `content_validation` | Permissões multinível (`book`, `package`, `unit`, `position`, `annotation`) e validação enxadrística (`cozy_chess_and_chessjs`, `cozy_chess`, `stockfish_uci`, `syzygy`, `human_review`), registrando explicitamente em `missing_fen_fields_json` campos não informados na fonte impressa (`partial_metadata` / `inferred_partial`) sem inventar roque, *en passant*, contadores ou histórico de repetição |
| `book_sections`, `book_page_references` | Capítulos/seções hierárquicas e mapeamento entre página física do PDF (`physical_pdf_page`), página impressa (`printed_page_label`), identificador do diagrama e posição associada |
| `book_study_units` | Unidades interativas cobrindo todos os **20 tipos pedagógicos obrigatórios**, separando `conceptual_explanation_original`, `author_commentary_authorized` + `author_quote_source_page`, `engine_analysis_summary`, `concepts_json` e `cross_links_json` |
| `book_positions`, `book_game_references` | Posições com `original_fen`, flags explícitas de metadados (`fen_has_explicit_castling`/`ep`/`clocks`), `known_move_history_uci`, lado a jogar, orientação, linha principal SAN/UCI, variantes, setas, casas destacadas, identificação de peças (`piece_callouts_json`), comentários por lance, soluções/alternativas e vínculos sem duplicação a `library_games.id` / `games.id` |
| `book_annotations` | Camadas explícitas de comentários e variantes pessoais separadas (`author_authorized`, `page_reference`, `chessforge_editorial`, `engine_analysis`, `personal_note`, `personal_variation`) — **sem `ON DELETE CASCADE`** para preservar dados do usuário |
| `book_exercises`, `book_training_methods` | Exercícios com critérios específicos por modalidade (`evaluation_criteria_json` — não apenas múltipla escolha), dicas progressivas, linhas de refutação, flag `is_unseen_transfer` e metodologias específicas de aprendizagem literária |
| `book_progress`, `book_attempts`, `book_review_schedule`, `book_import_jobs` | Progresso separado (leitura %, atividades %, domínio demonstrado % com teto 15% para mera leitura, retenção FSRS-5 %, precisão %, tempo médio, tentativas, dicas, conceitos dominados/deficientes e retomada exata `last_unit_id`/`last_position_id`/`last_ply`/`last_physical_pdf_page`), histórico de tentativas, fila **FSRS-5** (`fsrs-5-v1`) e jobs auditados de importação; transportados via `cf-backup-v1` (schema `v19`) entre Windows e Android |

### Migração v19 — Onboarding Personalizado, Metas, Treino de Hoje e Modo Simples/Avançado (`019_onboarding_goals_and_training.sql`)

| Tabela / Coluna | Responsabilidade |
| --- | --- |
| `application_settings` (extensão não destrutiva) | Novas preferências portáveis: `show_advanced_technical` (padrão `0` — Modo Simples), `enable_gamification` (padrão `1`), `reduce_animations` (padrão `0`), `sound_effects` (padrão `1`), `informal_blunder_label` (padrão `0`) e `active_profile_id` |
| `onboarding_profiles` | Estado e rascunho persistido do onboarding por `profile_key` (`status`: `not_started`/`in_progress`/`skipped`/`completed`, `current_step` `1..11`, objetivo principal/secundários, nível de experiência, modalidades prioritárias, preferências de estudo, horário preferido, duração máxima de sessão, `draft_json` e link opcional `diagnostic_assessment_id`) |
| `player_rating_history` | Histórico de ratings por `profile_key` rigorosamente separado por `(platform, modality)`, com `rating_value`, `source` (`manual`/`public_import`/`diagnostic`/`system`), `is_provisional`, `reference_date` e `notes` — jamais misturando escalas incompatíveis |
| `training_goals` | Metas de curto/médio/longo prazo (`goal_kind` de rating ou aprendizado prático, `horizon`, `horizon_months`, `baseline_rating`, `target_rating`, `target_date`, `priority`, `status` e `realism_note` construtiva sem promessas automáticas) |
| `training_availability` | Orçamento real por dia da semana `(profile_key, day_of_week 0..6)` com `minutes`, `is_rest_day` (protegido na sequência de estudo) e `preferred_slot` |
| `daily_training_tasks` | Atividades concretas do **Treino de hoje** vinculadas diretamente a módulos reais (`target_view`), com `planned_minutes`, `actual_minutes`, `status` (`pending`/`in_progress`/`paused`/`partial`/`completed`/`skipped`), `reason` explicativa e ordenação `sort_order` |
| `coach_plan_adjustments` | Registro transparente de cada ajuste adaptativo do treinador com justificativa em português natural e evidências (`evidence_json`) |
| `pedagogical_achievements` | Marcos discretos de aprendizado real (`achievement_key`, `title`, `description`, `category`, `unlocked_at_ms`), ocultáveis via `enable_gamification = 0` |
