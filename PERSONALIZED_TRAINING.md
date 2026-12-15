# Treinamento Personalizado e "Treino de hoje" (`PERSONALIZED_TRAINING.md`)

> **Versão:** `1.0.0-rc.4` (SQLite `v19`)  
> **Arquivos:** `src/components/TodayWorkoutView.tsx`, `src-tauri/src/onboarding.rs`

---

## 1. Orçamento Real de Tempo e Dias de Descanso

O algoritmo de alocação diária (`allocate_daily_blocks` em `src-tauri/src/onboarding.rs`) garante invariantes verificados por testes unitários:

1. **Soma estritamente limitada ao orçamento do dia:** `Σ planned_minutes ≤ minutes_disponiveis_hoje` (testado para 15 min, 45 min e 180 min).
2. **Sessões curtas (15–20 min):** gera 1 bloco direto e focado (ex.: táticas ou revisões), evitando fragmentação artificial.
3. **Sessões médias e longas (45–240 min):** combina entre 2 e 5 áreas complementares equilibradas ao longo da semana (Táticas, Aberturas, Meio-jogo, Finais, Livros, Revisões, Análise de partidas e Campeonatos).
4. **Respeito absoluto aos dias de descanso:** em dias marcados como descanso (`is_rest_day = 1`), nenhuma carga obrigatória é gerada; a tela oferece apenas uma revisão leve opcional, e a sequência de estudo **não é quebrada**.
5. **Ausência de sobrecarga após um dia perdido:** se o dia anterior tiver atividades não concluídas, o sistema exibe uma mensagem acolhedora e mantém a carga de hoje dentro do tempo real configurado — jamais acumulando tarefas dobradas.

---

## 2. Atividades Vinculadas a Conteúdo Real

Cada cartão em **Treino de hoje** aponta diretamente para um módulo funcional real do aplicativo (`target_view`):

- `tactics` → Táticas (trilhas, temas, velocidade, cálculo e erros próprios)
- `openings` → Aberturas (lições, repertório e prática)
- `middlegame` → Meio-jogo (estratégia, cálculo e partidas modelo)
- `endgames` → Finais (finais essenciais e prática orientada)
- `books` → Livros interativos
- `reviews` → Revisões espaçadas e revisão de partidas
- `catalog` → Minhas partidas
- `tournaments` → Campeonatos

---

## 3. Controles Reais de Execução e Registro de Tempo

- **Iniciar / Retomar** ativa um cronômetro de sessão que conta apenas enquanto a janela está visível (`document.visibilityState === 'visible'`), evitando contabilizar tempo em segundo plano.
- **Pausar**, **Parcial**, **Concluir**, **Pular**, **Trocar atividade**, **Alterar duração** e **Reorganizar** atualizam imediatamente o SQLite (`daily_training_tasks`) e registram minutos reais em `coach_session_logs` sem duplicação.
