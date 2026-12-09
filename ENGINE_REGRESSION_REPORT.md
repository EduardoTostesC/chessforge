# Relatório de Correção e Regressão da Engine — ChessForge (`Etapa 18.1`)

**Data:** `2026-12-09`  
**Versão-alvo:** `1.0.0-rc.3` (sobre base `1.0.0-rc.2` / `54413e9`)  
**Problema relatado pelo proprietário:** Ao analisar uma partida importada do Chess.com em **Revisão de Partida** e movimentar peças para explorar variantes alternativas, a barra de avaliação do Stockfish permanecia congelada exibindo aproximadamente `0,1` de vantagem para o adversário independentemente das jogadas realizadas.

---

## 1. Causa Raiz Confirmada (Windows e Android)

A inspeção de [`src/components/GameReview.tsx`](src/components/GameReview.tsx), [`src/components/EvalBar.tsx`](src/components/EvalBar.tsx), [`src/domain/evaluation.ts`](src/domain/evaluation.ts) e [`src/App.tsx`](src/App.tsx) confirmou **sete defeitos encadeados** no código compartilhado (afetando tanto Windows quanto Android):

1. **Avaliação congelada e inversão artificial de perspectiva na exploração de variantes:**
   - `GameReview.tsx` reconstruía `position` corretamente ao mover peças (`exploration`), alternando `position.turn()` entre `'w'` e `'b'`.
   - Porém `currentPlyEval` permanecia travado em `detail.moves[cursor - 1]` (da partida original), `evalBarLine` convertia `whiteScore` para a perspectiva do turno original e `<EvalBar>` recebia `evalBarLine` junto com o **novo** `position.turn()` e `running={false}` fixo.
   - Resultado: nenhuma análise nova era disparada ao explorar variantes, e cada meio-lance ímpar invertia o sinal da avaliação congelada (ex.: `+0,10` virava `−0,10`, aparentando `0,1` de vantagem para o adversário mesmo após sacrifícios, erros graves ou xeque-mate).
2. **Posição inicial (`cursor === 0`) sem avaliação:** `evalBefore` de `detail.moves[0]` não era utilizado no cursor inicial.
3. **Seta do melhor lance incompatível com a posição exibida:** `bestArrow` desenhava `currentPlyEval.bestMoveUci` (lance de `fenBefore`) sobre o tabuleiro em `fenAfter`.
4. **Diagnóstico histórico vazado durante a exploração:** o painel lateral continuava exibindo precisão, classificação e motivo do lance original da partida enquanto o jogador explorava uma linha hipotética.
5. **Corridas de carregamento e reinício involuntário do cursor:** `loadDetail` não protegia contra respostas atrasadas ao trocar rapidamente de partida; `onAnalysisCompleted` recriado inline em `App.tsx` e conclusões de outros jobs na fila podiam resetar `cursor`/`exploration`.
6. **Colisão potencial de `requestId` e identidade somente por FEN:** cada consumidor tinha contador local de `requestId`, e a correspondência de resultado usava apenas `fen` (sem histórico completo `rootFen + uciMoves` para repetições).
7. **Verificação restrita a `settings.enginePath`:** `GameReview` checava `!settings.enginePath` diretamente, ignorando `platformInfo?.embeddedEngineAvailable` (Stockfish 19 embarcado em Windows e Android).

---

## 2. Arquitetura Corrigida

- **Contratos explícitos de perspectiva ([`src/domain/evaluation.ts`](src/domain/evaluation.ts) e [`src/components/EvalBar.tsx`](src/components/EvalBar.tsx)):**
  - Introduzido o tipo explícito `WhiteEval` (sempre na perspectiva das **Brancas**) com conversores dedicados `uciLineToWhiteEval(line, sideToMove)`, `evalSnapshotToWhiteEval(snapshot, sideToMove)` e `terminalWhiteEval(position)`.
  - `EvalBar` consome `whiteEval` diretamente (eliminando inversões duplicadas ao mudar `turn` ou inverter o tabuleiro), exibe estado neutro com carregamento (`…`) quando ainda não há resultado e mensagens explícitas para engine indisponível ou análise cancelada — **nunca** `0,0` ou `0,1` artificiais.
- **Controlador compartilhado ([`src/hooks/useInteractiveAnalysis.ts`](src/hooks/useInteractiveAnalysis.ts)):**
  - Usado tanto em **Análise** (`App.tsx`) quanto no **Modo Exploração de Variantes** (`GameReview.tsx`).
  - Gerador monotônico global `nextEngineRequestId()`, chave composta `rootFen|uciMoves|fen`, envio do histórico UCI completo (`position fen <root> moves ...`), streaming com proteção `displayToken + requestId`, cancelamento idempotente ao mover/trocar/sair/desmontar, detecção determinística de xeque-mate/empate e controle térmico Android (`mobileThermalController` + `registerBackgroundPause`).
- **Separação estrita de modos em [`src/components/GameReview.tsx`](src/components/GameReview.tsx):**
  - **Modo Revisão da Partida:** usa avaliações históricas (`evalBefore` em `cursor === 0`, `evalAfter` em `cursor > 0`), valida legalidade de setas sobre a posição efetivamente exibida e apresenta métricas legíveis em `pt-BR`.
  - **Modo Exploração de Variantes:** analisa automaticamente a posição da variante no Stockfish (com preempção interativa sobre a fila de fundo), exibe continuações clicáveis da posição alternativa, preserva o PGN original e restaura o contexto histórico exato ao clicar em **Voltar à partida**.

---

## 3. Evidências de Regressão

| Camada | Suíte / Teste | Resultado |
| --- | --- | --- |
| **Unitário (Vitest)** | [`src/domain/evaluation.test.ts`](src/domain/evaluation.test.ts) (`5` casos: `uciLineToWhiteEval`, `evalSnapshotToWhiteEval`, `terminalWhiteEval`, `formatEvalDelta`, classificações) | **40 / 40 aprovados** (10 arquivos) |
| **E2E (Playwright)** | [`tests/variant-analysis-regression.spec.ts`](tests/variant-analysis-regression.spec.ts), [`tests/review.spec.ts`](tests/review.spec.ts), [`tests/studio.spec.ts`](tests/studio.spec.ts) (variantes Brancas/Pretas, respostas lentas fora de ordem, mate `+M2`, inversão do tabuleiro, troca de perfil, conclusão de fila em fundo, troca rápida de partidas, engine embarcada `enginePath=null`, cancelamento idempotente) | **Aprovado** *(revalidado após correção de cancelamento idempotente)* |
| **Stockfish 19 Real (Rust)** | `src-tauri/tests/analysis_subsystem.rs::real_stockfish_variant_exploration_sign_coherence_and_history_regression` (`--ignored`) | **Aprovado (`0.59s`):** Ruy López equilibrada = `Cp(41)` · Damiano `4. Qh5+` (vantagem Brancas) = `Cp(303)` · Mate do Louco `1. f3 e5 2. g4` = `Mate(-1)` (`best=d8h4`) · Terminal `Qh4#` = `Mate(0)` |
