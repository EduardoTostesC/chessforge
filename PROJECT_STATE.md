# Estado Consolidado do Projeto — ChessForge (`PROJECT_STATE.md`)

**Última auditoria e atualização:** `2026-12-15` (Etapa 19 concluída — Release Candidata **`v1.0.0-rc.4`**)  
**Repositório oficial:** `https://github.com/EduardoTostesC/chessforge`  
**Versão nos manifests:** `1.0.0-rc.4` (`package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/tauri.android.conf.json` com `versionCode = 1000004`)  
**Branch principal:** `main` · **Tag:** `v1.0.0-rc.4`  
**Schema SQLite atual:** `v19` (`001_initial.sql` → `019_onboarding_goals_and_training.sql`, WAL + FTS5)  
**Navegação ativa:** **14 áreas + Treino de Hoje / Onboarding Personalizado**, com barra lateral por intenção no desktop e barra inferior 5-abas (`Início`, `Treinar`, `Analisar`, `Estudar`, `Mais`) com safe-area nativa no Android.

---

## 1. Resumo de Etapas Concluídas

| Etapa | Escopo Real Verificado | Evidência Principal |
| --- | --- | --- |
| **Prompts 00–16 & 16-A/B.1** | Fundação Tauri 2 + SQLite `v1 → v18`, 4 Academias, Biblioteca Histórica, 13 Livros Interativos offline, Player Intelligence, Adaptive Coach, Preparação Pro, Backup `.cfbackup` e Book Content Processor (`tools/book_pipeline`, *Xadrez Vitorioso: Táticas* `40/212` = `18,87%`). | `IMPLEMENTATION_STATUS.md`, `BOOK_PIPELINE.md`, `BOOKS_COVERAGE_REPORT.md` |
| **Prompt 17 (`1.0.0-rc.2`)** | Auditoria global, empacotamento tudo-em-um com **Stockfish 19 oficial embarcado** (Windows x64 + Android `arm64-v8a`), conformidade GPLv3 (`licenses/stockfish/`), Visão Geral real e diagnóstico técnico JSON. | `FEATURE_MATRIX.md`, `THIRD_PARTY_LICENSES.md` |
| **Prompt 18 (`1.0.0-rc.3`)** | Correção da `EvalBar` em exploração de variantes (`useInteractiveAnalysis` + `WhiteEval`), navegação por intenção, Modo de concentração, Configurações categorizadas e correção de CI `setup-android@v3`. | [`ENGINE_REGRESSION_REPORT.md`](ENGINE_REGRESSION_REPORT.md), [`UX_AUDIT.md`](UX_AUDIT.md), [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md) |
| **Prompt 19 (`1.0.0-rc.4`)** | **19.1:** Correção forense do crash Android (`R8/ProGuard`), alinhamento ELF 16 KB em `libchessforge.so` e `libstockfish.so` (Stockfish 19 PIE NDK 27), safe-area/EvalBar mobile e validação ao vivo em emuladores Android 15 (4 KB e 16 KB) incluindo execução UCI real. **19.2–19.3:** Migração SQLite `v19`, Onboarding de 11 etapas offline, Treino de hoje, Rotina semanal e Minha evolução isolados por perfil e compatíveis com `cf-backup-v1`. **19.4:** Modo Simples (padrão) vs. Modo Avançado (`Mostrar informações técnicas avançadas`) com limpeza de terminologia técnica. | [`ANDROID_CRASH_REPORT.md`](ANDROID_CRASH_REPORT.md), [`ONBOARDING.md`](ONBOARDING.md), [`PERSONALIZED_TRAINING.md`](PERSONALIZED_TRAINING.md), [`TERMINOLOGY_GUIDE.md`](TERMINOLOGY_GUIDE.md), [`FINAL_RELEASE_REPORT.md`](FINAL_RELEASE_REPORT.md) |

---

## 2. Baseline Verificada (`2026-12-15`, `1.0.0-rc.4`)

- **Segurança & SBOM:** `npm audit` (`0`) · `cargo audit` (`0`) · SBOM CycloneDX (`659` componentes, `0` GPL/AGPL runtime).
- **Testes:** `npm run build` OK · Vitest **`45/45`** · Playwright **`33/33`** · `cargo fmt --check` OK · `cargo clippy --locked -D warnings` (`0`) · `cargo test --locked` **`138/138`** + Stockfish 19 real **`3/3`** · `ruff` (`0`) · `pytest` **`9/9`**.
- **Validação Android Real (Emuladores Android 15 API 35 — 4 KB e 16 KB):** cold boot sem crash (`0` crashes ChessForge), reabertura, rotação, offline, `100%` dos segmentos `PT_LOAD` em `align 2**14` e **`libstockfish.so` UCI real aprovado (`exit 0`, `id name Stockfish 19` → `bestmove`)**.
- **Artefatos locais (`dist-release/`):** NSIS (`78,22 MiB`), Portátil ZIP (`87,09 MiB`) e APK Android `arm64-v8a` (`90,10 MiB`, `versionCode 1000004`, `apksigner` OK).

---

## 3. Pendências Reais Pós-`1.0.0-rc.4`

1. Validação presencial do proprietário no Windows x64 e em smartphone Android `arm64-v8a` físico ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)).
2. Retomar curadoria incremental de *Xadrez Vitorioso: Táticas* pelo lote físico **`41–50`** (Cap. 3 — *A cravada*, a partir do *Diagrama 29*).
3. Pré-`1.0.0` estável: certificado Authenticode (Windows), keystore de produção (Android) e definição do arquivo `LICENSE` raiz.
