# Metodologia Pedagógica — Academia ChessForge (`cf-mastery-v1`)

Este documento formaliza os princípios pedagógicos, o algoritmo de medição de domínio real e a política ética da Academia Profissional ChessForge.

---

## 1. Regra de Ouro: Leitura Nunca Concede Domínio

Em plataformas tradicionais, abrir um texto ou clicar em "Concluir" marca a lição como 100% dominada. **No ChessForge isso é explicitamente proibido:**

- Registrar a leitura de uma lição (`mark_edu_lesson_read`) eleva o status apenas para **`reading`** com teto rígido de **`15%`** (`mastery_score = 15.0`).
- Todos os **4 critérios bloqueadores** permanecem visíveis até serem comprovados por evidência prática.

---

## 2. Política de Domínio em 4 Pilares (`compute_mastery_breakdown`)

Implementada em [src-tauri/src/education/mastery.rs](src-tauri/src/education/mastery.rs) e aplicada igualmente no Windows e no Android:

| Pilar | Peso | Limiar Obrigatório | O que Mede |
| --- | --- | --- | --- |
| **1. Exercícios Práticos Regulares** | 35% | `>= 80%` (mín. 1 acerto) | Capacidade de aplicar o conceito no tabuleiro ou em escolhas fundamentadas |
| **2. Independência de Dicas** | 20% | `>= 75%` dos acertos sem dica | Autonomia real de decisão sem depender de pistas |
| **3. Posições Inéditas / Prova de Domínio** | 25% | `>= 75%` (mín. 1 acerto, sem dicas) | Transferência real de conhecimento para uma posição nunca vista antes (`is_unseen = true`, `allow_hint = false`) |
| **4. Retenção Espaçada (FSRS-5)** | 20% | `srs_reps >= 2` e `srs_stability >= 1.5` | Confirmação de memória ativa ao longo do tempo pelo agendador FSRS-5 |

### Estados de Progresso

- `not_started` (0%): lição ainda não iniciada.
- `reading` (15%): leitura concluída; prática ainda não comprovada.
- `practicing` (até 79,9%): tentativas registradas, mas ao menos um dos pilares 1, 2 ou 3 ainda abaixo do limiar.
- `needs_retention` (até 89,9%): pilares 1, 2 e 3 atingidos; aguardando confirmação de retenção via revisão espaçada FSRS-5.
- `mastered` (até 100%): **todos os 4 pilares simultaneamente satisfeitos** (`blocking_criteria` vazio).

---

## 3. Agendamento Espaçado FSRS-5 Unificado

Cada tentativa avaliada aciona `step_lesson_fsrs`, reutilizando a implementação determinística do **FSRS-5** em [src-tauri/src/openings/fsrs.rs](src-tauri/src/openings/fsrs.rs) (19 pesos padrão, retenção-alvo de 90%):

- Erro → `FsrsRating::Again` (reaprendizagem curta e incremento de lapsos)
- Acerto com dica → `FsrsRating::Hard` (intervalo conservador)
- Acerto sem dica → `FsrsRating::Good`
- Acerto em posição inédita sem dica → `FsrsRating::Easy`

Lições vencidas aparecem automaticamente na aba **Revisões → Revisões Espaçadas FSRS-5 (Academia)** com atalho direto para retomada.

---

## 4. Avaliação Diagnóstica Inicial (Orientativa, Nunca Bloqueadora)

Localizada em **Biblioteca → Avaliação diagnóstica inicial**:

- Apresenta 5 posições reais verificadas (uma por domínio: Táticas, Aberturas, Meio-jogo, Finais e Campeonatos).
- Calcula recomendação individual por domínio e nível geral sugerido (`basic`, `intermediate`, `advanced` ou `competitive`).
- Destaca o nível sugerido com `★` nos filtros dos módulos, **mas nunca bloqueia o acesso voluntário** a nenhum curso ou nível.

---

## 5. Honestidade Estatística, Procedência e Fair Play

- **Zero dados inventados:** todas as lições iniciais são autorais em português brasileiro (`pt-BR`), com posições e variantes verificadas por `cozy-chess`.
- **Sem promessas artificiais de rating:** a Academia e o Treinador Pessoal exibem progresso verificável (precisão, autonomia, retenção, aderência) sem prometer ganhos numéricos de Elo.
- **Uso exclusivo para estudo e preparação ética:** módulos de engine, multi-engine e Syzygy destinam-se exclusivamente ao estudo offline e preparação pós/pré-partida, jamais assistência em partidas ao vivo.
- **Paridade Windows × Android:** domínio pedagógico, validação `cozy-chess`, schema SQLite v12, critérios de domínio e FSRS-5 são 100% idênticos nas duas plataformas; apenas o layout (barra lateral desktop vs. navegação inferior mobile) e o orçamento térmico/armazenamento modular se adaptam ao dispositivo.
