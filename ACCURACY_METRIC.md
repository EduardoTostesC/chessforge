# Metodologia de Avaliação, Precisão e Classificação (`cf-eval-v1`)

Este documento especifica formalmente todas as fórmulas, limiares, regras de perspectiva, tratamento de mates, comparabilidade de orçamento e limitações adotados na versão **`cf-eval-v1`** do ChessForge (`src-tauri/src/analysis/metrics.rs` e `src/domain/evaluation.ts`).

> **Transparência e não equivalência:** a curva de conversão de centipeões para probabilidade esperada e a curva exponencial de precisão por lance são **inspiradas na metodologia pública do Lichess** ([lichess.org/page/accuracy](https://lichess.org/page/accuracy)). O ChessForge **não promete nem afirma equivalência numérica exata** com Lichess, Chess.com ou qualquer outra plataforma, pois engine, rede NNUE, orçamento de busca, janelas de volatilidade e critérios de categoria variam entre sistemas. Toda métrica própria do ChessForge é identificada abaixo com a versão `cf-eval-v1`.

---

## 1. Normalização de perspectiva

O protocolo UCI sempre informa pontuações (`cp`, `mate`), limites (`upperbound`, `lowerbound`) e `wdl` na perspectiva do **lado a jogar** (`stm`):

- **Perspectiva das Brancas** (usada no armazenamento `EvalSnapshot`, barra de avaliação e gráfico):
  - Se `stm = Brancas`: mantém sinal de `cp`/`mate`, mantém `bound` e mantém `wdl = [W, D, L]`.
  - Se `stm = Pretas`: inverte sinal (`-cp`, `-mate`), inverte `upper ↔ lower` e troca `wdl → [L, D, W]`.
- **Perspectiva do jogador que realiza o lance $i$** (`mover`):
  - `score_before_mover`: avaliação da posição **antes** do lance $i$, na perspectiva de `mover`.
  - `score_after_mover`: avaliação da posição **após** o lance $i$ (quando é a vez do oponente), invertida de volta para a perspectiva do mesmo `mover`.

---

## 2. Probabilidade esperada ($W$) e WDL

### 2.1 Curva logística de probabilidade esperada (referência Lichess)
Para avaliações em centipeões `cp` na perspectiva do jogador (limitadas ao intervalo $[-1000, +1000]$ para estabilidade numérica):

$$W(\text{cp}) = 50 + 50 \cdot \left(\frac{2}{1 + e^{-0{,}00368208 \cdot \text{cp}}} - 1\right) \in [0,\ 100]$$

### 2.2 Modelo WDL nativo do Stockfish (métrica auxiliar)
Quando a engine retorna `wdl = [w, d, l]` (em por mil), o ChessForge também persiste a pontuação esperada direta do modelo da engine:

$$E_{\text{WDL}} = \frac{w + 0{,}5 \cdot d}{w + d + l} \cdot 100$$

A perda de valor esperado principal ($\Delta W_i$) usa a curva logística de forma uniforme em todos os lances para garantir comparabilidade mesmo quando WDL não está disponível (ex.: mates ou engines sem `UCI_ShowWDL`).

### 2.3 Mates e posições terminais (tratamento separado)
Mates **não são convertidos artificialmente em centipeões** para ACPL:

- Mate a favor (`Mate(+n)` ou aplicar `Mate(0)` contra o adversário): $W = 100{,}0\%$.
- Mate contra (`Mate(-n)` ou receber `Mate(0)`): $W = 0{,}0\%$.
- Empate terminal (`depth 0 score cp 0`, afogamento/material insuficiente): $W = 50{,}0\%$.
- Transições mate → mate (ex.: `+M2 → +M4`, mantendo mate forçado a favor) **não são classificadas como capivaradas** (recebem `good` se o mate ficou mais lento, ou `best` se manteve/acelerou o mate mais rápido).
- Perder mate forçado para posição igualada/perdida, reverter mate a favor para mate sofrido ou permitir mate forçado a partir de posição jogável (`cp > -500`) recebe classificação explícita com motivo objetivo específico de mate.

---

## 3. Perda de probabilidade ($\Delta W$), CPL e ACPL

- **Perda de probabilidade esperada no lance $i$:**
  - Se o lance jogado coincide com o `best_move` (primeira linha) da engine: $\Delta W_i = 0{,}0$.
  - Caso contrário: $\Delta W_i = \max(0,\ W_{\text{antes}, i} - W_{\text{depois}, i})$.
- **Centipawn Loss ($\text{CPL}_i$) e ACPL (métrica ChessForge `cf-eval-v1`):**
  - Calculado **apenas** em transições `Cp → Cp` com orçamento comparável (mates excluídos da média para evitar distorção artificial).
  - Pontuações limitadas em $[-1000, +1000]$ cp (`ACPL_CAP_CP = 1000.0`):
    $$\text{CPL}_i = \max\big(0,\ \text{clamp}(\text{cp}_{\text{antes}}, -1000, 1000) - \text{clamp}(\text{cp}_{\text{depois}}, -1000, 1000)\big)$$
  - Se o lance coincide com o `best_move`: $\text{CPL}_i = 0{,}0$.
  - $\text{ACPL} = \frac{1}{|S_{\text{cp}}|} \sum_{i \in S_{\text{cp}}} \text{CPL}_i$, sempre exibindo o tamanho da amostra `n = |S_cp|` na interface.

---

## 4. Precisão por lance e precisão do jogador

- **Precisão do lance $i$** (curva exponencial inspirada no Lichess):
  $$A_i = \text{clamp}\left(103{,}1668 \cdot e^{-0{,}04354 \cdot \Delta W_i} - 3{,}1669,\ 0,\ 100\right)$$
- **Precisão agregada do jogador** (metodologia ChessForge `cf-eval-v1`, inspirada no Lichess):
  - Considera apenas os lances do jogador com orçamento comparável (`budget_comparable = true`).
  - Calcula uma janela deslizante de tamanho $k = \text{clamp}(\lfloor N / 10 \rfloor,\ 2,\ 8)$ e obtém o desvio padrão $\sigma_j$ de $W_{\text{antes}}$ em cada janela como peso de volatilidade $w_j = \text{clamp}(\sigma_j,\ 0{,}5,\ 12{,}0)$, dando maior peso a fases taticamente críticas.
  - Combina a média ponderada por volatilidade com a média harmônica (com piso $1{,}0$ para evitar divisão por zero):
    $$\text{Precisão} = \text{clamp}\left(\frac{\text{MédiaPonderada}(A, w) + \text{MédiaHarmônica}(A)}{2},\ 0,\ 100\right)$$

---

## 5. Classificação de lances (limiares ChessForge `cf-eval-v1`)

| Categoria | Rótulo UI | Símbolo / NAG PGN | Critério objetivo (`cf-eval-v1`) |
| --- | --- | --- | --- |
| `best` | Melhor lance | `★` | Coincide com o melhor lance da engine **ou** $\Delta W_i \le 1{,}5\%$ (sem perder mate forçado) |
| `good` | Bom lance | `✓` | $1{,}5\% < \Delta W_i \le 5{,}0\%$ (ou mate forçado mantido mais lentamente) |
| `inaccuracy` | Imprecisão | `?!` (`$6`) | $5{,}0\% < \Delta W_i \le 10{,}0\%$ |
| `mistake` | Erro | `?` (`$2`) | $10{,}0\% < \Delta W_i \le 20{,}0\%$ (ou perda de mate mantendo vantagem $\ge +4{,}00$) |
| `blunder` | Capivarada | `??` (`$4`) | $\Delta W_i > 20{,}0\%$, perda de mate para posição $< +4{,}00$, reversão de mate ou permitir mate em posição jogável |
| `incomplete` | Incompleto | `…` | Avaliação ausente, limite UCI parcial (`lowerbound`/`upperbound`) ou profundidades incompatíveis |

> **Regra anti-artifício ("Brilhante"):** o ChessForge **não** classifica um lance como "brilhante" apenas por coincidir com a primeira linha da engine. Coincidir com a primeira linha é classificado objetivamente como **Melhor lance** (`best`), com explicação factual.

---

## 6. Comparabilidade de orçamento, confiança e cobertura

Para impedir falsas capivaradas causadas por comparações entre profundidades incompatíveis:

- `MAX_COMPARABLE_DEPTH_GAP = 4`: se $|\text{depth}_{\text{antes}} - \text{depth}_{\text{depois}}| > 4$ (exceto quando uma posição é terminal com `depth = 0`) ou se houver limite parcial (`upperbound`/`lowerbound`), o lance é marcado com `budget_comparable = false`, `low_confidence = true` e `classification = incomplete`, sendo excluído de ACPL e precisão.
- `MIN_CONFIDENT_DEPTH = 8`: posições não terminais com `depth < 8` são explicitamente sinalizadas com `low_confidence = true` e aviso textual.
- **Cobertura percentual:** $\text{Cobertura} = \frac{\text{lances avaliados com orçamento comparável}}{\text{total de meios-lances}} \times 100\%$. Análises canceladas ou parciais exibem alerta explícito na tela de revisão e `status = "partial"`.

---

## 7. Integração com Player Intelligence (`cf-intel-v1`)

Os diagnósticos de longo prazo ([TRAINING_ALGORITHM.md](TRAINING_ALGORITHM.md)) consomem exclusivamente lances com `budget_comparable = true` e `classification != incomplete`, reportando explicitamente quantos lances de baixa confiança foram excluídos, a cobertura percentual de partidas analisadas no recorte, intervalos de confiança de Wilson (95%) para taxas de conversão/recuperação e janelas longitudinais de comparação com o histórico anterior do próprio jogador.

---

## 8. Referências

- [Lichess Accuracy Methodology](https://lichess.org/page/accuracy)
- [Stockfish UCI & WDL Model](https://official-stockfish.github.io/docs/stockfish-wiki/Useful-data.html)
