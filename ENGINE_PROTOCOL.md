# Protocolo da Engine UCI e Serviço Persistente

O subsistema de análise do ChessForge (`src-tauri/src/engine.rs`) mantém uma **sessão Stockfish UCI persistente** gerenciada por uma thread dedicada fora da thread da interface, apoiada em uma abstração independente de plataforma preparada para futura extensão mobile (Android/iOS).

---

## 1. Abstração independente de plataforma

| Trait / Tipo | Papel |
| --- | --- |
| `EngineBackend` | Fábrica `Send + Sync` que valida o alvo (`validate_target`) e inicia uma sessão (`start`). |
| `EngineSession` | Canal orientado a linhas UCI (`send_line`, `recv_line`, `try_drain`, `is_alive`, `pid`, `terminate`). |
| `DesktopProcessBackend` / `ProcessSession` | Implementação Windows/POSIX via processo filho sem shell (`CREATE_NO_WINDOW` no Windows) vinculado a um **Windows Job Object** com `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. |
| Futuro backend mobile | Poderá implementar `EngineBackend` + `EngineSession` sobre JNI/NDK (Android) ou FFI/XCFramework (iOS) reutilizando 100% do protocolo UCI, cache, fila e métricas. |

---

## 2. Ciclo de vida seguro da sessão UCI

Fluxo gerenciado exclusivamente pela thread proprietária (`chessforge-uci-session`) em `EngineSlot`:

1. **Inicialização única por executável (`uci` → `uciok` → `isready` → `readyok`):**
   - Prazo máximo de `10 s` para `uciok` e `10 s` para `readyok`.
   - Captura `id name`, opções suportadas (até 128 entradas) e assinatura da rede **NNUE** (`option name EvalFile type string default ...` e `info string NNUE evaluation using ...`).
2. **Reutilização da sessão entre buscas:**
   - Buscas subsequentes no mesmo executável reaproveitam o processo ativo sem reiniciar o Stockfish nem recarregar a rede NNUE.
   - Alterações de `Threads`, `Hash`, `MultiPV` ou `UCI_ShowWDL` aplicam **apenas os diffs** via `setoption` seguidos de `isready` → `readyok`.
   - Ao iniciar uma nova partida ou quando `new_game = true`, o serviço envia `ucinewgame` → `isready` → `readyok`.
   - Ao trocar o executável em Configurações, a sessão anterior é encerrada graciosamente (`quit` + drenagem + `terminate`) antes de abrir o novo binário.
3. **Execução de busca (`position` → `go` → `info` → `bestmove`):**
   - Validação independente de FEN e histórico de lances (`PositionHistory`, até 2.048 meios-lances) com `cozy-chess` antes de tocar na engine.
   - Quando há histórico, envia `position fen <root_fen> moves <uci...>` para preservar a detecção de repetições e regra dos 50 lances.
   - Orçamento via `go depth <D> [nodes <N>] movetime <T>`, respeitando os tetos configuráveis do usuário (`analysis_threads`, `analysis_hash_mb`, `background_analysis_threads`) e limitando threads ao paralelismo real do host.
4. **Preempção interativa, cancelamento e prevenção de respostas obsoletas:**
   - Cada requisição recebe um `request_id: u64` monotônico e uma prioridade (`SearchPriority::Interactive` ou `SearchPriority::Background`).
   - Uma caixa postal de dois slots (`interactive` e `background`) garante que uma busca **interativa** preempte imediatamente qualquer busca anterior (interativa ou de fundo).
   - Ao cancelar ou preemptar, o worker interrompe a emissão de eventos da requisição antiga, envia `stop` e drena `stdout` até receber `bestmove` (prazo de `1.500 ms`). Se `bestmove` chegar dentro da janela, o mesmo processo Stockfish permanece saudável e limpo; caso contrário, a sessão é terminada e recriada na busca seguinte.
   - No frontend (`App.tsx`), eventos de `Channel` com `requestId` diferente da requisição ativa são descartados.
5. **Recuperação após crash/timeout e prevenção de vazamentos:**
   - Se a engine desconectar inesperadamente (`SessionReadError::Disconnected`), a sessão corrompida é descartada, `restarts` é incrementado e o serviço realiza 1 reinício automático transparente.
   - Em timeout, envia `stop` e drena `bestmove`; se a engine não responder, força `terminate()` (`quit` → drenagem de `stdout` por até 200 ms → `kill()` + `wait()`).
   - Leitura de `stdout` usa `sync_channel(128)` com descarte seguro de linhas acima de `16 KiB` (`MAX_UCI_LINE_BYTES`) e limite de `128` profundidades no `MultiPvTracker`, impedindo crescimento ilimitado de buffers ou bloqueio de pipe.
   - No encerramento do app (`ExitRequested | Exit`), `AnalysisQueueState` encerra preservando jobs pendentes em SQLite e `EngineSlot::shutdown()` encerra o processo filho com `JobGuard` garantindo zero processos `stockfish.exe` órfãos.

---

## 3. Streaming por Tauri `Channel`

O comando IPC `analyze_position` recebe um `tauri::ipc::Channel<AnalysisStreamEvent>` e envia eventos tipados identificados por `requestId`:

- `started`: `{ requestId, engine, nnueNetwork }`
- `progress`: `{ requestId, engine, nnueNetwork, depth, seldepth, nodes, nps, elapsedMs, bestMove, lines }` (com throttling de ~75 ms ou avanço de profundidade completa)
- `completed`: `{ requestId, analysis }`
- `cancelled`: `{ requestId }`
- `error`: `{ requestId, message }`

---

## 4. `MultiPvTracker` e posições terminais

- Preserva o snapshot completo mais profundo de variantes (`MultiPV 1..N`) quando o prazo encerra uma iteração pela metade, desde que o melhor lance coincida.
- Impede que avaliações parciais (`lowerbound`/`upperbound`) sobrescrevam avaliações exatas na mesma profundidade.
- Aceita e preserva posições terminais (`depth 0 score mate 0` e `depth 0 score cp 0` sem `pv`), além de `seldepth`, `nodes`, `nps`, `time` e `wdl`.

[Orientação oficial para integração do Stockfish](https://official-stockfish.github.io/docs/stockfish-wiki/Developers.html) · [Dados UCI e WDL](https://official-stockfish.github.io/docs/stockfish-wiki/Useful-data.html)
