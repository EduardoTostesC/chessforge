# Relatório de Testes e Verificações — ChessForge `1.0.0-rc.3`

**Data da execução:** `2026-12-09`  
**Ambiente de teste:** Windows x64 (`Node.js 24.22.3`, `Rust/Cargo` estável, `Microsoft Edge` via Playwright, `Stockfish 19` oficial, `Python 3.12` venv isolado)  
**Schema SQLite:** `v18` (`001_initial.sql` → `018_interactive_books.sql`, WAL + FTS5)

---

## 1. Resumo Executivo (`1.0.0-rc.3`)

| Camada / Verificação | Comando Executado | Resultado Real | Observações |
| --- | --- | --- | --- |
| **Auditoria npm** | `npm audit --audit-level=low` | **0 vulnerabilidades** | Aprovado |
| **Auditoria Cargo** | `cargo audit --file src-tauri/Cargo.lock` | **0 vulnerabilidades** | 0 CVEs; avisos informativos transitivos permitidos (`chrono`, `proc-macro-error`, `glib`, `serde 1.0.229`). |
| **SBOM CycloneDX 1.5** | `node scripts/generate-sbom.mjs` | **659 componentes / 0 GPL/AGPL em runtime** | 524 crates Rust + 135 pacotes npm gravados em [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json). Stockfish 19 distribuído como sidecar isolado GPLv3. |
| **Build TypeScript + Vite** | `npm run build` (`tsc --noEmit && vite build`) | **Aprovado (`0` erros)** | 2.212 módulos compilados + 2 Web Workers. |
| **Testes Unitários Frontend (Vitest)** | `npm test` | **40 / 40 aprovados (10 arquivos)** | Inclui novos contratos `WhiteEval`, `uciLineToWhiteEval`, `evalSnapshotToWhiteEval`, `terminalWhiteEval`, `formatEvalDelta` e `classificationMeta` (`Erro grave` vs. `Capivarada`). |
| **Testes E2E Multi-Viewport (Playwright)** | `npx playwright test` | **30 / 30 aprovados** | Inclui nova suíte [`tests/variant-analysis-regression.spec.ts`](tests/variant-analysis-regression.spec.ts) (13 cenários de variantes/concorrência/respostas fora de ordem/engine embarcada) + matriz de 7 resoluções (`1280×720`, `1366×768`, `1920×1080`, `360×800`, `390×844`, `412×915`, `844×390`), temas Claro/Escuro, Configurações categorizadas, Modo de concentração e modo offline. |
| **Formatação e Lint Rust** | `cargo fmt --check` + `cargo clippy --locked --all-targets -- -D warnings` | **Aprovado (`0` avisos)** | Verificado com `--locked`. |
| **Testes Rust Nativos** | `cargo test --locked` | **134 / 134 aprovados** (`58` unitários + `76` integração) | Cobre SQLite `v1 → v18`, backup `.cfbackup`, academias, livros (13 embutidos), Syzygy e autodescoberta do Stockfish embarcado. |
| **Integração Real com Stockfish 19** | `cargo test --locked --test native_integration -- --ignored` e `--test analysis_subsystem -- --ignored` | **3 / 3 aprovados** | Inclui nova regressão real de variantes (`balanced_ruy_lopez_white=Cp(31)`, `damiano_white_winning_white=Cp(423)`, `fools_mate_in_1_white=Mate(-1)` `best=d8h4`, terminal `Mate(0)`). |
| **Lint e Testes Python (Book Pipeline)** | `ruff check tools/book_pipeline` + `pytest tools/book_pipeline/tests -q` | **`0` avisos / 9 / 9 aprovados** | Pipeline incremental de livros intacto. |

---

## 2. Evidências de Regressão da Etapa 18.1

Relatório completo em [`ENGINE_REGRESSION_REPORT.md`](ENGINE_REGRESSION_REPORT.md). Todos os cenários obrigatórios (variantes Brancas/Pretas, respostas fora de ordem, navegação para frente/trás, inversão do tabuleiro, troca de perfil, cancelamento idempotente, conclusão de fila em fundo sem resetar variante, troca rápida de partidas, engine embarcada sem `enginePath` manual e regressão com Stockfish 19 real) passaram integralmente.

---

## 3. O Que Requer Validação Presencial pelo Proprietário ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md))

- **Smartphone Android `arm64-v8a` físico:** não há aparelho/emulador conectado via `adb devices` neste ambiente; validar instalação/atualização (`versionCode 1000003`), abertura, `libstockfish.so` real, exploração de variantes no celular, rotação, backup `.cfbackup` via SAF e sincronização ao vivo.
- **Windows x64 em uso real:** validar o instalador `1.0.0-rc.3`, revisar uma partida importada do Chess.com, mover peças para variantes e confirmar atualização progressiva da `EvalBar`, além da nova navegação e do Modo de concentração.
