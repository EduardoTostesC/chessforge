# Treinador Adaptativo Integrado (`ADAPTIVE_COACH.md`)

> **Versão:** `1.0.0-rc.4` (integração `src-tauri/src/coach/mod.rs` + `src-tauri/src/onboarding.rs`)

---

## 1. Arquitetura Unificada (Sem Duplicar Treinadores)

Em vez de criar um segundo treinador paralelo, a versão `1.0.0-rc.4` estende o ecossistema existente (`coach_profiles`, `coach_plans`, `coach_session_logs` da migração `v10` + `onboarding_profiles`, `training_availability`, `daily_training_tasks`, `coach_plan_adjustments` da migração `v19`):

- Ao finalizar o onboarding ou editar a disponibilidade, o perfil do treinador (`coach_profiles`) e o plano adaptativo são sincronizados automaticamente.
- A aba **Treinador pessoal** organiza a experiência em três níveis progressivos:
  1. **Treino de hoje e evolução** (`TodayWorkoutView`): foco diário, rotina semanal e *Minha evolução*.
  2. **Plano detalhado** (`AdaptiveCoachView`): distribuição por pilares, ajustes manuais de peso e metas semanais.
  3. **Diagnóstico do jogador** (`PlayerIntelligence`): análise baseada em partidas reais avaliadas pelo Stockfish.

---

## 2. Sinais Utilizados e Proteção Contra Amostras Pequenas

O ajuste adaptativo combina sinais locais (100% offline, sem IA externa paga):
- Objetivo principal e modalidades prioritárias (`Blitz`, `Rápidas`, `Pensadas`).
- Preferências de aprendizado declaradas pelo jogador.
- Revisões espaçadas vencidas (`academy_exercises` e `book_review_items`).
- Campeonatos futuros cadastrados em `tournaments`.
- Erros recorrentes detectados no Diagnóstico do jogador (`Player Intelligence`).

**Suavização e cautela estatística:**
- Ajustes fortes com base em partidas só são ativados quando existem **pelo menos 3 partidas analisadas** e detecções com confiança e prioridade suficientes (`priority_score >= 30`, `avg_confidence >= 0.45`).
- Quando faltam amostras, o treinador mantém uma distribuição conservadora e explica isso com clareza na **Revisão semanal**.
- Toda alteração relevante de foco registra uma explicação legível em `coach_plan_adjustments` (ex.: *"Aumentamos seu treino de finais esta semana porque encontramos dificuldades recorrentes em finais nas suas partidas analisadas."*).
