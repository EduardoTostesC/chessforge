# Estado Consolidado do Projeto — ChessForge (`PROJECT_STATE.md`)

**Última auditoria e atualização:** `2026-12-09` (Etapa 18 concluída — Release Candidata **`v1.0.0-rc.3`**)  
**Repositório oficial:** `https://github.com/EduardoTostesC/chessforge`  
**Versão nos manifests:** `1.0.0-rc.3` (`package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/tauri.android.conf.json` com `versionCode=1000003`)  
**Branch principal:** `main` · **Tag:** `v1.0.0-rc.3`  
**Schema SQLite atual:** `v18` (`001_initial.sql` → `018_interactive_books.sql`, WAL + FTS5)  
**Navegação ativa:** **14 módulos** organizados em 6 grupos por intenção no desktop e barra inferior 5-abas (`Início`, `Treinar`, `Analisar`, `Estudar`, `Mais`) no Android.

---

## 1. Resumo de Etapas Concluídas

| Etapa | Escopo Real Verificado | Evidência Principal |
| --- | --- | --- |
| **Prompts 00–16 & 16-A/B.1** | Fundação Tauri 2 + SQLite `v1 → v18`, 4 Academias, Biblioteca Histórica, 13 Livros Interativos offline, Player Intelligence, Adaptive Coach, Preparação Pro, Backup `.cfbackup` e Book Content Processor (`tools/book_pipeline`, *Xadrez Vitorioso: Táticas* `40/212` = `18,87%`). | `IMPLEMENTATION_STATUS.md`, `BOOK_PIPELINE.md`, `BOOKS_COVERAGE_REPORT.md` |
| **Prompt 17 (`1.0.0-rc.2`)** | Auditoria global, empacotamento tudo-em-um com **Stockfish 19 oficial embarcado** (Windows x64 + Android `arm64-v8a`), conformidade GPLv3 (`licenses/stockfish/`), Visão Geral real e diagnóstico técnico JSON. | `FEATURE_MATRIX.md`, `THIRD_PARTY_LICENSES.md` |
| **Prompt 18 (`1.0.0-rc.3`)** | **18.1:** Correção definitiva do bug de variantes na Revisão (`useInteractiveAnalysis` + `WhiteEval` + separação Modo Revisão vs. Modo Exploração + regressão Stockfish 19 real). **18.2–18.4:** Auditoria UX, Design System, navegação desktop/mobile por intenção, métricas em `pt-BR` claro, Modo de concentração, Configurações em 5 categorias e correção de CI/CD Android/Release (`setup-android@v3` + `versionCode=1000003`). | [`ENGINE_REGRESSION_REPORT.md`](ENGINE_REGRESSION_REPORT.md), [`UX_AUDIT.md`](UX_AUDIT.md), [`UX_FEATURE_MIGRATION.md`](UX_FEATURE_MIGRATION.md), [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md), [`FINAL_RELEASE_REPORT.md`](FINAL_RELEASE_REPORT.md) |

---

## 2. Baseline Verificada (`2026-12-09`, `1.0.0-rc.3`)

- **Segurança & SBOM:** `npm audit` (`0`) · `cargo audit` (`0`) · SBOM CycloneDX (`659` componentes, `0` GPL/AGPL runtime).
- **Testes:** `npm run build` OK · Vitest **`40/40`** · Playwright **`30/30`** (7 resoluções Windows + Android + regressão de variantes) · `cargo fmt --check` OK · `cargo clippy -D warnings` (`0`) · `cargo test --locked` **`134/134`** + Stockfish 19 real **`3/3`** · `ruff` (`0`) · `pytest` **`9/9`**.
- **Artefatos locais (`dist-release/`):** NSIS (`78,06 MiB`), Portátil ZIP (`86,84 MiB`) e APK Android `arm64-v8a` otimizado (`89,67 MiB`, `versionCode 1000003`, `0 .exe`, `apksigner` OK).

---

## 3. Pendências Reais Pós-`1.0.0-rc.3`

1. Testes presenciais do proprietário no Windows x64 (incluindo variantes em partidas importadas do Chess.com) e em smartphone Android `arm64-v8a` físico ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)).
2. Retomar curadoria incremental de *Xadrez Vitorioso: Táticas* pelo lote físico **`41–50`** (Cap. 3 — *A cravada*, a partir do *Diagrama 29*).
3. Pré-`1.0.0` estável: certificado Authenticode (Windows), keystore de produção + alinhamento ELF 16 KiB (Android 15+) e definição do arquivo `LICENSE` raiz.
