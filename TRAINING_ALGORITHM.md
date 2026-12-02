# ChessForge Player Intelligence — Algoritmo de Diagnóstico e Priorização (`cf-intel-v1`)

Este documento formaliza o sistema **ChessForge Player Intelligence** (`src-tauri/src/intelligence/*`), projetado para transformar partidas reais e análises Stockfish (`cf-eval-v1`) do jogador em diagnósticos verificáveis, prioridades explicáveis de treinamento e evolução longitudinal.

> **Princípios obrigatórios:**
> - **100% local e determinístico:** nenhuma API de IA generativa é necessária para detectar erros, motivos táticos ou prioridades. Qualquer explicação opcional por IA no futuro deverá ser opt-in e estritamente fundamentada nas evidências produzidas pelo motor e pelo classificador determinístico.
> - **Zero inferência psicológica não observável:** o sistema nunca atribui "tilt", "medo", "preguiça" ou "excesso de confiança". Todos os rótulos baseiam-se em geometria de tabuleiro (`cozy-chess`), variações de avaliação da engine e dados objetivos de relógio (`[%clk ...]`).
> - **Não equivalência de ratings entre plataformas:** ratings brutos do Chess.com (Glicko-1) e do Lichess (Glicko-2) **jamais são comparados como equivalentes**; são exibidos separadamente por plataforma com aviso explícito sempre que o recorte combina ambas as origens.

---

## 1. Arquitetura modular (`src-tauri/src/intelligence/`)

| Módulo | Responsabilidade |
| --- | --- |
| `features.rs` | Extração verificável de características por posição (`cozy-chess`): fase (`Opening`, `Middlegame`, `Endgame`), material, mapas de ataque/defesa, peças penduradas/ameaçadas, segurança do rei (escudo de peões, colunas abertas, atacantes no anel do rei), estrutura de peões (dobrados, isolados, passados), mobilidade/desenvolvimento e indicadores objetivos de relógio. |
| `tactics.rs` | Detecção geométrica e via replay legal de PV (refutação adversária e melhor alternativa perdida) para: `HangingPiece`, `MaterialLoss`, `Fork`, `Pin`, `Skewer`, `DiscoveredAttack`, `MissedMate` e `UnansweredThreat`. |
| `classifier.rs` | Classificação **multi-rótulo** sustentada por evidência nos 19 padrões abaixo, registrando confiança individual (`0.40..=0.99`), justificativa factual e contagem de oportunidades relevantes por posição. |
| `indexer.rs` | Persistência incremental em `game_intelligence_index` e `move_diagnostic_tags` (migração SQLite v8), executada automaticamente ao concluir análises ou sob demanda para partidas v7 ainda não indexadas. |
| `aggregator.rs` | Auditoria de qualidade/cobertura/compatibilidade, filtros combináveis (modalidade, plataforma, cor, faixa de rating, adversário, abertura, período, fase, disponibilidade de relógio), taxas estatísticas, intervalos de confiança de Wilson (95%), janelas longitudinais e comparação consigo mesmo. |
| `recommender.rs` | Cálculo explicável da pontuação de prioridade (`0..=100`), encolhimento de amostra pequena, pontos fortes verificados e geração de diagnósticos com referências clicáveis (`game_id`, `ply`) para revisão direta. |

---

## 2. Os 19 padrões diagnosticados e regras verificáveis

Um mesmo erro pode receber **múltiplos rótulos** simultâneos quando cada um possuir evidência independente (ex.: um lance sob pressão do relógio que ignora ameaça prévia, deixa torre pendurada e desperdiça vantagem decisiva). Lances classificados como `best` ou `good` nunca recebem rótulos de erro.

1. `opening_error` — Erro de abertura (`phase == Opening` com $\Delta W \ge 7\%$ ou $\text{CPL} \ge 90$).
2. `hanging_piece` — Peça (N/B/R/Q) indefesa ou atacada por peça estritamente mais barata após o lance.
3. `material_loss` — Queda líquida de material $\ge 2{,}0$ peões imediata ou na refutação da engine (até 4 meios-lances).
4. `fork` — Peça ataca simultaneamente $\ge 2$ alvos valiosos (Rei, peça superior ou peça indefesa) sem poder ser capturada de graça sem xeque.
5. `pin` — Alinhamento em raio de deslizante contra peça de frente + peça estritamente mais valiosa/Rei atrás sem bloqueios intermediários.
6. `skewer` — Deslizante ataca Rei/Dama/Torre forçando sua saída e expondo peça valiosa ($\ge 300$ cp) diretamente atrás no mesmo raio.
7. `discovered_attack` — Saída de peça de casa intermediária libera raio de deslizante aliado contra Rei ou peça inimiga valiosa.
8. `missed_mate` — Mate forçado perdido para posição sem mate, reversão de mate ou permitir mate forçado em posição jogável.
9. `unanswered_threat` — Peça já pendurada/ameaçada antes do lance permanece desprotegida após o lance.
10. `king_safety` — Danos ao escudo de peões do rei, abertura de colunas junto ao rei ou aumento de atacantes no anel do rei.
11. `pawn_structure` — Criação de novos peões dobrados ou isolados acompanhada de perda de avaliação.
12. `passed_pawn` — Criação de peão passado adversário, falha de contenção ou perda de peão passado próprio.
13. `piece_activity` — Queda acentuada de mobilidade ($\ge 4$ casas) ou atraso persistente de desenvolvimento.
14. `unfavorable_trade` — Captura/troca de peças equivalentes ($\Delta \text{valor} \le 30$ cp) com perda $\Delta W \ge 7\%$.
15. `advantage_conversion` — Erro ($\Delta W \ge 10\%$) partindo de vantagem clara ($W_{\text{antes}} \ge 75\%$).
16. `inferior_defense` — Erro ($\Delta W \ge 8\%$) em posição inferior defensável ($5\% \le W_{\text{antes}} \le 30\%$).
17. `endgame_error` — Imprecisão/erro/capivarada na fase `Endgame`.
18. `time_management` — Erro/capivarada após lance precipitado ($\le 2\text{ s}$ com $> 25\%$ do relógio restante) ou reflexão excessiva ($\ge \text{clamp}(12\% \cdot T_0,\ 25\text{ s},\ 300\text{ s})$).
19. `clock_pressure_error` — Erro cometido com tempo restante $\le \text{clamp}(10\% \cdot T_0,\ 15\text{ s},\ 120\text{ s})$ (ou $\le 30\text{ s}$ se $T_0$ for desconhecido).

---

## 3. Critérios matemáticos dos indicadores

Sejam $M$ os lances comparáveis do jogador (`budget_comparable = 1`, excluindo `incomplete`) e $E$ os lances com erro (`inaccuracy`, `mistake` ou `blunder`):

- **Erros por 100 lances:** $\text{E100} = 100 \cdot \frac{E}{M}$.
- **Erros por oportunidade relevante (padrão $p$):** $\text{EOpp}_p = \frac{n_p}{\max(O_p,\ n_p)}$, onde $O_p$ é o número de posições do recorte em que a condição de oportunidade para $p$ estava presente (ex.: lances em abertura, posições sob pressão de tempo, posições com vantagem $\ge 75\%$, posições com ameaça ativa etc.; quando não há oportunidade restrita, $O_p = M$).
- **Frequência relativa:** $\text{Share}_p = 100 \cdot \frac{n_p}{E}$.
- **Gravidade média:** $\overline{\Delta W}_p = \frac{1}{n_p}\sum \Delta W_i$ e $\overline{\text{CPL}}_p$ (quando aplicável).
- **Taxa de conversão de vantagem:** proporção de partidas concluídas em que o jogador atingiu $\ge +250\text{ cp}$ (ou mate a favor) em ao menos um lance comparável e venceu a partida, acompanhada do **intervalo de confiança de Wilson a 95%** ($z = 1{,}96$):
  $$\text{IC}_{95\%}(k, n) = \frac{\hat{p} + \frac{z^2}{2n} \pm z\sqrt{\frac{\hat{p}(1-\hat{p})}{n} + \frac{z^2}{4n^2}}}{1 + \frac{z^2}{n}}$$
- **Taxa de recuperação defensiva:** proporção de partidas concluídas em que o jogador caiu a $\le -250\text{ cp}$ (ou mate contra) e obteve empate ou vitória, também com IC 95% de Wilson.
- **Evolução longitudinal e comparação consigo mesmo:** as partidas analisadas do recorte são ordenadas cronologicamente e divididas em até 4 janelas equilibradas; a comparação consigo mesmo contrasta a metade mais recente com a metade anterior (exigindo no mínimo 4 partidas analisadas).

---

## 4. Pontuação explicável de prioridade de treinamento (`0..=100`)

Para cada padrão $p$ com $n$ ocorrências em $G$ partidas analisadas:

- **Recorrência ($R$):** $0{,}5 \cdot \min(1, \text{E100}_p / 6) + 0{,}5 \cdot \min(1, \text{EOpp}_p / 0{,}35)$
- **Gravidade ($S$):** $\min(1, \overline{\Delta W}_p / 25)$
- **Atualidade ($T$):** fração de ocorrências na metade mais recente das partidas (`0.5` se $G < 4$)
- **Confiança ($C$):** média da confiança dos detectores nas $n$ ocorrências
- **Oportunidade de melhoria ($O$):** $\min\left(1, \frac{\sum \Delta W_i}{15 \cdot G}\right)$
- **Encolhimento de amostra pequena (anti-overfitting):**
  $$\text{Shrinkage}(n) = \frac{n}{n + 5}$$
- **Pontuação final:**
  $$\text{Prioridade}(p) = 100 \cdot \text{Shrinkage}(n) \cdot (0{,}28 R + 0{,}26 S + 0{,}16 T + 0{,}14 C + 0{,}16 O)$$

Amostras com $n < 3$ ou $G < 5$ recebem o selo explícito **"Amostra preliminar (alta incerteza)"** e nunca superam padrões realmente recorrentes.

---

## 5. Revisão espaçada ativa de repertório e erros de abertura — FSRS-5 (`fsrs-5-v1`)

O módulo **ChessForge Opening Intelligence** (`src-tauri/src/openings/fsrs.rs` e `src-tauri/src/openings/training.rs`) implementa deterministicamente em Rust puro o algoritmo **FSRS-5** ([Open Spaced Repetition](https://github.com/open-spaced-repetition), licença MIT compatível, 19 pesos padrão `FSRS5_DEFAULT_WEIGHTS`), registrando `algo_version = 'fsrs-5-v1'` em cada cartão (`srs_cards`) e em cada revisão (`srs_review_logs`).

### 5.1 Equações centrais do FSRS-5

- **Retenção prevista (curva de esquecimento em lei de potência, fator $F = 19/81$, decaimento $C = -0{,}5$):**
  $$R(t, S) = \left(1 + \frac{19}{81}\cdot\frac{t}{S}\right)^{-0{,}5}$$
  onde $t$ é o tempo decorrido em dias e $S$ é a estabilidade (em dias), ancorada em $R(S, S) = 0{,}90$.
- **Intervalo agendado para retenção alvo $R_d = 0{,}90$:**
  $$I(S, R_d) = \operatorname{clamp}\!\left(\operatorname{round}\!\left(\frac{S}{F}\cdot\left(R_d^{-2} - 1\right)\right),\ 1,\ 36500\right)$$
- **Primeira revisão (estado `New`):** $S_0(G) = w_{G-1}$ ($G \in \{1\text{ (Novamente)}, 2\text{ (Difícil)}, 3\text{ (Bom)}, 4\text{ (Fácil)}\}$) e dificuldade inicial $D_0(G) = \operatorname{clamp}(w_4 - e^{w_5(G-1)} + 1,\ 1,\ 10)$.
- **Revisões subsequentes:** atualiza a dificuldade com reversão à média em direção a $D_0(4)$ e amortecimento linear; em acerto ($G \in \{2, 3, 4\}$) aplica o ganho de estabilidade do FSRS-5 (ou fórmula de mesmo dia quando $t < 1$ dia); em lapso ($G = 1$) aplica a fórmula de estabilidade pós-lapso e incrementa `lapses`.

### 5.2 Validação de alternativas equivalentes e integração com erros reais

1. **Cartões de repertório (`source_kind = 'repertoire'`):** agrupam todos os lances marcados como `is_preferred = 1` em um nó do repertório da cor do jogador (aceitando múltiplas respostas válidas equivalentes configuradas pelo usuário na mesma posição).
2. **Cartões de erros reais de abertura (`source_kind = 'opening_error'`):** sincronizados diretamente das partidas analisadas (`move_diagnostic_tags` com `pattern = 'opening_error'` ou `phase = 'Opening'`). Além do melhor lance da engine (`best_move_uci`), qualquer alternativa MultiPV legal cuja diferença de probabilidade esperada frente à melhor opção seja $\le 1{,}5\%$ de $\Delta W$ é aceita como **alternativa equivalente**, evitando falsos negativos em posições com múltiplas boas continuações.
3. **Fluxo ativo no tabuleiro:** o aplicativo exibe a posição na orientação do jogador, solicita o lance diretamente no tabuleiro, valida legalidade via `cozy-chess` contra `expected_moves`, exibe explicação objetiva (abertura ECO, comentário ou motivo/alternativas da engine), oferece avaliação FSRS-5 com prévia real de intervalos e persiste o log completo em `srs_review_logs`.

---

## 6. Gerador de Exercícios das Próprias Partidas — 7 Critérios de Verificação (`src-tauri/src/academy/generator.rs`)

Cada erro analisado (`mistake`, `blunder` ou `inaccuracy` crítica) das partidas pessoais (`ownership = 'personal'`) passa obrigatoriamente por **7 barreiras de qualidade** antes de se tornar exercício em `academy_exercises` (com auditoria de rejeição por barreira em `ExerciseGenerationAudit`):

1. **Legalidade da posição e da solução:** `fen_before` validado via `cozy-chess`, estado `Ongoing` (não terminal) e `best_move_uci` legal.
2. **Qualidade da análise Stockfish:** exige `budget_comparable = 1`, `low_confidence = 0` e `depth_before >= 10`.
3. **Existência de solução relevante:** exige queda real $\Delta W \ge 10\%$ (ou mate forçado perdido) e descarta posições já perdidas antes do lance ($\text{cp}_{\text{antes}} < -550$ sem recurso de mate).
4. **Alternativas equivalentes:** toda alternativa MultiPV legal com diferença $|\Delta W| \le 2{,}0\%$ frente ao melhor lance (ou mate forçado vencedor do mesmo sinal) é registrada em `equivalent_first_moves_json`.
5. **Clareza do objetivo:** se houver $\ge 4$ lances igualmente bons em posição sem mate imediato, o candidato é rejeitado como ambíguo.
6. **Valor pedagógico ($P_{\text{ped}} \in [0, 100]$, mínimo $45{,}0$):**
   $$P_{\text{ped}} = 45 \cdot \min\!\left(1,\ \frac{\Delta W_{\text{gap}}}{35}\right) + 20 \cdot \min\!\left(1,\ \frac{\max(0,\ d - 8)}{12}\right) + C_{\text{clareza}} + 15 \cdot \text{conf}_{\text{motivo}}$$
   onde $C_{\text{clareza}} \in \{20,\ 16,\ 11\}$ conforme $0,\ 1,\ \ge 2$ alternativas equivalentes.
7. **Ausência de soluções incorretamente rejeitadas:** quando a posição permite mate em 1, o gerador e o avaliador aceitam automaticamente **todo lance legal** que entregue xeque-mate imediato, mesmo que não listado no MultiPV da engine.

---

## 7. ChessForge Adaptive Coach — Alocação Matemática Adaptativa (`cf-coach-v1`)

O módulo [coach/mod.rs](src-tauri/src/coach/mod.rs) distribui o tempo diário $T_{\text{dia}} \in [10, 360]$ min entre os 6 pilares $k \in \{\text{tactics}, \text{calculation}, \text{opening}, \text{middlegame}, \text{endgame}, \text{review}\}$ sem jamais prometer ganhos específicos de rating:

$$W_k = \operatorname{clamp}\!\left(\left(b_k(m) + 0{,}30\,D_k + 0{,}22\,B_k + \tau_k(d_{\text{torneio}})\right) \cdot P_k,\ 0{,}05,\ 0{,}45\right)$$

$$p_k = \frac{W_k}{\sum_j W_j}, \qquad M_k = \operatorname{round}(T_{\text{dia}} \cdot p_k) \quad \text{com} \quad \sum_k M_k = T_{\text{dia}}$$

onde:
- $b_k(m)$ é a distribuição de base da modalidade competitiva principal $m \in \{\text{Classical}, \text{Rapid}, \text{Blitz}\}$ (Clássica reforça cálculo e finais; Blitz reforça agudeza tática e aberturas);
- $D_k \in [0, 1]$ é o sinal diagnóstico ponderado pela prioridade e pela confiança do **Player Intelligence**: $(\text{Prioridade}_w / 100) \cdot (0{,}5 + 0{,}5\,\text{conf}_w)$;
- $B_k \in [0, 1]$ é o sinal de backlog de revisões FSRS-5 vencidas (`srs_cards` + `academy_exercises`), partidas pessoais ainda não analisadas e reforço para pilares com taxa de acerto $< 70\%$ nos últimos 7 dias;
- $\tau_k(d_{\text{torneio}})$ aplica ajuste de reta final quando há torneio cadastrado em $\le 14$ dias ($+0{,}06$ em abertura/repertório, $+0{,}05$ em tática, $+0{,}04$ em revisão, $-0{,}05$ em reconstrução pesada de meio-jogo);
- $P_k \in [0{,}5,\ 1{,}5]$ é o multiplicador de preferência configurado pelo usuário.

O plano persiste snapshots em `coach_plans`, gera rotinas diárias, semanais (nos dias escolhidos) e marcos mensais de 4 semanas, recalcula automaticamente ao detectar novas análises, tentativas ou revisões FSRS-5 e calcula aderência semanal real a partir de `coach_session_logs`.

---

## 8. ChessForge Tactical Academy — Rating Adaptativo, Ciclos Progressivos e Validação Multicamada (`src-tauri/src/tactics/*`)

A **ChessForge Tactical Academy** ([TACTICAL_ACADEMY.md](TACTICAL_ACADEMY.md), migração SQLite v13) estende o núcleo de treinamento com quatro mecanismos matemáticos verificáveis:

### 8.1 Separação Estrita entre Reconhecimento (Conhecidas) e Resolução Real (Inéditas)

Toda tentativa classifica a posição de forma determinística antes da avaliação:
- `is_known_position = false` (**Inédita**): 0 tentativas prévias em `academy_attempts` e `cycle_number <= 1`.
- `is_known_position = true` (**Conhecida**): posição já vista anteriormente ou repetida a partir do Ciclo 2 em diante.

Os contadores (`novel_attempts`, `novel_solved`, `novel_total_ms` vs. `known_attempts`, `known_solved`, `known_total_ms`) permanecem separados em `tactical_user_profile`, impedindo que a memorização de ciclos mascare a capacidade real de cálculo em posições novas.

### 8.2 Rating Tático Adaptativo com Proteção Anti-Inflação

Seja $R$ o rating tático atual do jogador (`tactical_rating`), $RD$ sua incerteza (`rating_rd`) e $R_e$ a dificuldade do exercício:

$$E = \frac{1}{1 + 10^{(R_e - R)/400}}, \qquad K = \operatorname{clamp}\!\left(\frac{RD}{6},\ 16,\ 42\right)$$

$$\Delta R = \operatorname{clamp}\!\left(K \cdot w_{\text{nov}} \cdot (S - E),\ -38,\ +38\right)$$

onde $S = 1{,}0$ (acerto sem dica), $S = 0{,}55$ (acerto com dica) ou $S = 0{,}0$ (erro), e o peso de novidade é $w_{\text{nov}} = 1{,}0$ em posições inéditas e $w_{\text{nov}} = 0{,}15$ em posições já conhecidas — evitando inflação artificial do rating por repetição.

### 8.3 Adaptação Realista de Ciclos de Repetição Intensiva (`compute_adaptive_cycle_target`)

Para um conjunto próprio de tamanho $N$ com orçamento diário $B \in [5, 250]$:
- **Ciclo 1:** $D_1 = \operatorname{clamp}(\lceil N / B \rceil,\ 1,\ 28)$ dias e meta de tempo $T_1 = 35 \cdot N$ segundos.
- **Ciclo $c \ge 2$:** o fator de aceleração $f_c$ depende da precisão observada $A_{c-1}$ no ciclo anterior:
  - $A_{c-1} \ge 85\% \Rightarrow f_c = 0{,}60$ (aceleração progressiva de ~40%);
  - $70\% \le A_{c-1} < 85\% \Rightarrow f_c = 0{,}78$ (aceleração moderada de ~22%);
  - $A_{c-1} < 70\% \Rightarrow f_c = 0{,}90$ (redução suave de ~10%, evitando metas impraticáveis).
  - $D_c = \operatorname{clamp}(\lceil D_{c-1} \cdot f_c \rceil,\ 1,\ D_{c-1})$ e $T_c = \max(4N,\ \operatorname{round}(T_{c-1}^{\text{efetivo}} \cdot f_c))$.

### 8.4 Priorização Tática por Modalidade e Validação Multicamada

Para cada tema tático $t$ com $n$ erros pessoais na modalidade selecionada (`All`, `Classical`, `Rapid` ou `Blitz`), perda média $\overline{\Delta W}_t$ e taxa local de acerto $r_t$ nos exercícios do tema:

$$\text{Prioridade}_{\text{tática}}(t) = 100 \cdot \frac{n}{n + 5} \cdot \left(0{,}40 \min\!\left(1, \frac{n}{12}\right) + 0{,}35 \min\!\left(1, \frac{\overline{\Delta W}_t}{25}\right) + 0{,}25\,d_t\right)$$

onde $d_t = \operatorname{clamp}((100 - r_t)/100,\ 0{,}15,\ 1{,}0)$ (ou $0{,}55$ sem amostras locais). A validação de respostas (`tactics/validator.rs`) nunca trata um único lance preferido pela engine como única solução: aceita alternativas MultiPV equivalentes ($\Delta W \le 2{,}0\%$), qualquer mate-em-1 legal e qualquer lance em finais ($\le 7$ peças) cujo resultado teórico WDL em **tablebases Syzygy / oráculo exato** preserve integralmente a vitória forçada ou o empate salvador.
