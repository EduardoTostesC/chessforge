# Relatório de Testes e Verificações — ChessForge `1.0.0-rc.4`

**Data da execução:** `2026-12-15`  
**Ambiente de teste:** Windows x64 (`Node.js 24.22.3`, `Rust/Cargo` estável, `Microsoft Edge` via Playwright, `Stockfish 19` oficial, `Python 3.12` venv isolado, `Android Emulator 37.3.10` com imagens oficiais Android 15 API 35 4 KB e 16 KB, `Android NDK 27.2.12479018`)  
**Schema SQLite:** `v19` (`001_initial.sql` → `019_onboarding_goals_and_training.sql`, WAL + FTS5)

---

## 1. Resumo Executivo (`1.0.0-rc.4`)

| Camada / Verificação | Comando Executado | Resultado Real | Observações |
| --- | --- | --- | --- |
| **Auditoria npm** | `npm audit --audit-level=low` | **0 vulnerabilidades** | Aprovado |
| **Auditoria Cargo** | `cargo audit --file src-tauri/Cargo.lock` | **0 vulnerabilidades** | 0 CVEs; avisos informativos transitivos permitidos (`chrono`, `proc-macro-error`, `glib`, etc.). |
| **SBOM CycloneDX 1.5** | `node scripts/generate-sbom.mjs` | **659 componentes / 0 GPL/AGPL em runtime** | 524 crates Rust + 135 pacotes npm gravados em [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json). Stockfish 19 distribuído como sidecar isolado GPLv3. |
| **Build TypeScript + Vite** | `npm run build` (`tsc --noEmit && vite build`) | **Aprovado (`0` erros)** | 2.216 módulos compilados + 2 Web Workers. |
| **Testes Unitários Frontend (Vitest)** | `npm test` | **45 / 45 aprovados (11 arquivos)** | Inclui nova suíte `src/domain/terminology.test.ts` (5 testes de linguagem natural e tradução de modos) + `evaluation.test.ts` (`WhiteEval`). |
| **Testes E2E Multi-Viewport (Playwright)** | `npx playwright test` | **33 / 33 aprovados (30,2s)** | Inclui nova suíte [`tests/prompt19-onboarding-and-simple-mode.spec.ts`](tests/prompt19-onboarding-and-simple-mode.spec.ts) (onboarding 11 etapas, Treino de hoje, ausência de `RD ±` / `FSRS-5` no Modo Simples, ativação do Modo Avançado), `variant-analysis-regression.spec.ts` (13 cenários) e matriz de 7 resoluções desktop + mobile. |
| **Formatação e Lint Rust** | `cargo fmt --check` + `cargo clippy --locked --all-targets -- -D warnings` | **Aprovado (`0` avisos)** | Verificado com `--locked`. |
| **Testes Rust Nativos** | `cargo test --locked` | **138 / 138 aprovados** (`62` unitários + `76` integração) | Inclui 4 novos testes em `onboarding::tests` (isolamento por perfil, orçamento semanal respeitando dias de descanso, ratings separados por plataforma, progresso diário), migração `v1 → v19`, backup `.cfbackup` (`7/7`), livros (`7/7`) e academias. |
| **Integração Real com Stockfish 19 (Windows)** | `CHESSFORGE_TEST_STOCKFISH=... cargo test --locked -- --ignored` | **3 / 3 aprovados** | Sessão persistente, regressão real de variantes com histórico e benchmark de partida completa. |
| **Validação Nativa Android 15 (4 KB e 16 KB)** | Emuladores oficiais `chessforge_api35_4k` (`PAGE_SIZE=4096`) e `chessforge_api35_16k` (`PAGE_SIZE=16384`) | **Aprovado (`0` crashes ChessForge)** | Reprodução forense do crash da `rc.3`, validação da correção R8/ProGuard na `rc.4` (`COLD` boot `1022 ms`, `force-stop` + reabertura `767 ms`, rotação retrato ↔ paisagem, modo offline, `0` avisos 16 KB). |
| **Stockfish 19 PIE 16 KB Real no Android 15** | `adb shell` executando `lib/arm64/libstockfish.so` dentro de `chessforge_api35_16k` | **Aprovado (código `0`)** | `id name Stockfish 19` → `uciok` → `readyok` → `bestmove a7a6 ponder f3e5` (`depth 8`). 100% dos 8 segmentos `PT_LOAD` (`libchessforge.so` + `libstockfish.so`) em `align 2**14` (16 KB). |
| **Lint e Testes Python (Book Pipeline)** | `ruff check tools/book_pipeline` + `pytest tools/book_pipeline/tests -q` | **`0` avisos / 9 / 9 aprovados** | Pipeline incremental de livros intacto. |

---

## 2. Evidências Forenses, Visuais e de Regressão

- **Android Crash & 16 KB:** [`ANDROID_CRASH_REPORT.md`](ANDROID_CRASH_REPORT.md) + capturas nativas reais dos emuladores em [`docs/screenshots/android-native-api35-16k-boot.png`](docs/screenshots/android-native-api35-16k-boot.png) e [`docs/screenshots/android-native-api35-4k-settled.png`](docs/screenshots/android-native-api35-4k-settled.png).
- **UX / Onboarding / Modo Simples:** capturas reais da `1.0.0-rc.4` em [`docs/screenshots/desktop-onboarding.png`](docs/screenshots/desktop-onboarding.png), [`docs/screenshots/desktop-today-workout.png`](docs/screenshots/desktop-today-workout.png), [`docs/screenshots/desktop-overview.png`](docs/screenshots/desktop-overview.png), [`docs/screenshots/desktop-tactics.png`](docs/screenshots/desktop-tactics.png), [`docs/screenshots/desktop-analysis.png`](docs/screenshots/desktop-analysis.png) e [`docs/screenshots/android-mobile.png`](docs/screenshots/android-mobile.png).
- **Regressão de Variantes (Etapa 18.1):** mantida 100% verde ([`ENGINE_REGRESSION_REPORT.md`](ENGINE_REGRESSION_REPORT.md)).

---

## 3. O Que Ainda Requer Validação Presencial pelo Proprietário ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md))

- **Smartphone Android `arm64-v8a` físico:** embora o APK `1.0.0-rc.4` tenha sido validado ao vivo nos emuladores oficiais Android 15 (4 KB e 16 KB) incluindo execução real do `libstockfish.so`, ainda não houve conexão USB com um smartphone físico neste ambiente. Validar instalação/atualização (`versionCode 1000004`), abertura sem crash, onboarding, Treino de hoje, análise com Stockfish 19, rotação e backup `.cfbackup` via SAF no aparelho real.
- **Windows x64 em uso diário real:** validar o instalador limpo `1.0.0-rc.4`, fluxo completo de onboarding, Treino de hoje, Modo Simples vs. Modo Avançado e revisão de partidas do Chess.com/Lichess.
