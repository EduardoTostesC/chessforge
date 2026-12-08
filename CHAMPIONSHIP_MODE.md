# Modo Campeonato & Preparação Competitiva — ChessForge (`CHAMPIONSHIP_MODE.md`)

**Módulo:** Aba **`Campeonatos`** (`src/components/CompetitivePrepView.tsx` + `src-tauri/src/{tournaments,opponents,engines_hub,reports,pro_db}.rs`)  
**Plataformas:** Windows x64 e Android `arm64-v8a` (100% offline para planos/análise local; sincronização opcional de partidas públicas de adversários).

---

## 1. Escopo Implementado e Validado

- **Cadastro completo de campeonatos:** nome, datas de início/término, modalidade (**Blitz**, **Rápidas** ou **Pensadas**), número de rodadas, meta diária de estudo, objetivos e anotações.
- **Programas específicos por modalidade:**
  - **Blitz:** ênfase em reconhecimento instantâneo de padrões táticos, velocidade de cálculo, automatização de repertório, gestão de relógio e finais frequentes.
  - **Rápidas:** equilíbrio entre cálculo intermediário, estratégia de meio-jogo, repertório principal, conversão de vantagens e controle prático do tempo.
  - **Pensadas (Classical):** cálculo profundo sem mover peças, repertório aprofundado por cor, avaliação posicional, planejamento de longo prazo, finais técnicos avançados e resistência competitiva.
- **Cronograma adaptativo pré-torneio (`TournamentPrepItem`):** lista priorizada de tarefas com carga horária alvo, tempo concluído, progresso percentual real e vínculo às evidências de jogo.
- **Gestão de rodadas e revisão pós-partida (`TournamentRound`):** registro por rodada de adversário, rating, cor, resultado, partida vinculada do catálogo, observações de gestão de tempo e lições aprendidas.
- **Preparação contra adversários públicos (`opponents.rs`):** perfil de repertório do adversário por cor e modalidade a partir de partidas públicas importadas/sincronizadas, com detecção de aberturas recorrentes e lacunas.
- **Hub Multi-Engine UCI (`engines_hub.rs`):** comparação de linhas entre múltiplas engines UCI configuradas no Windows (e Stockfish 19 embutido pronto no primeiro acesso em Windows e Android).
- **Relatórios pós-campeonato e busca profissional (`reports.rs`, `pro_db.rs`):** exportação de dossiê Markdown/PGN e filtros FTS5/posicionais.

---

## 2. Transparência e Política Anti-Trapaça (Fair Play)

- **Uso estritamente voltado para preparação e estudo:** todas as telas do Modo Campeonato exibem aviso explícito (*study-only disclaimer*). O ChessForge **não oferece assistência durante partidas competitivas reais**.
- **Simulações avaliativas:** durante treinos avaliativos e exercícios de domínio/transferência, a barra de avaliação e dicas permanecem desabilitadas conforme os critérios pedagógicos de cada atividade.
- **Sistemas de rodadas simplificados:** o registro e simulação de rodadas no aplicativo serve ao treinamento pessoal e **não substitui sistemas oficiais de emparceiramento suíço homologados pela FIDE** (como Swiss-Manager ou Vega). Essa distinção permanece explicitada na interface e documentação.
