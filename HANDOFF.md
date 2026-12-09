# Guia Compacto de Continuidade (`HANDOFF.md`)

Documento enxuto para recuperar 100% do contexto operacional do **ChessForge** em novas conversas. Detalhes em [PROJECT_STATE.md](PROJECT_STATE.md), [ENGINE_REGRESSION_REPORT.md](ENGINE_REGRESSION_REPORT.md) e [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md).

---

## 1. Identificação Técnica Atual (`2026-12-09`)

- **Workspace:** `c:\Users\Eduardo Tostes\Desktop\chessforge\chessforge`
- **Repositório:** `https://github.com/EduardoTostesC/chessforge` (`main` + tag `v1.0.0-rc.3`)
- **Versão / Banco:** `1.0.0-rc.3` (`versionCode=1000003`) · **SQLite `v18`** (WAL + FTS5, 14 módulos em `pt-BR`, 13 livros offline)
- **Tudo-em-Um:** **Stockfish 19 oficial embarcado** no Windows (`stockfish/stockfish-windows-x86-64.exe`) e no Android (`jniLibs/arm64-v8a/libstockfish.so`), conformidade GPLv3 em `licenses/stockfish/`.
- **Artefatos locais (`dist-release/`, fora do Git):**
  - `ChessForge-v1.0.0-rc.3-windows-x64-setup.exe` (`78,06 MiB`, SHA-256 `D8186CB6D673A7834314CB95D9E990FF28F7E23C4E5A7A074C3AF2E8A1333743`)
  - `ChessForge-v1.0.0-rc.3-windows-x64-portable.zip` (`86,84 MiB`, SHA-256 `178318228FAA1147D97996015FFA40BEBB435F571F5E304843068E8980E8E9B9`)
  - `ChessForge-v1.0.0-rc.3-android-arm64-v8a-debug.apk` (`89,67 MiB`, `versionCode 1000003`, SHA-256 `19D7A77F6FC1836E3A5FE3DB313B777AFDF7824F72D9BE81FE8B7B676A6FDD46`)
- **Pasta privada de livros (fora do Git):** `C:\ChessForge-Private\Books` (*Xadrez Vitorioso: Táticas* em `40/212` = `18,87%`; próximo lote `41–50`).

---

## 2. Onde Paramos e Próximas Etapas

- **Concluído na Etapa 18 (`1.0.0-rc.3`):**
  1. Bug crítico da `EvalBar` em variantes corrigido via controlador compartilhado [`src/hooks/useInteractiveAnalysis.ts`](src/hooks/useInteractiveAnalysis.ts) + contrato `WhiteEval` + separação Modo Revisão / Modo Exploração em `GameReview.tsx` + regressão real Stockfish 19.
  2. Refinamento UX/UI com preservação de 100% das funcionalidades (`UX_AUDIT.md`, `UX_FEATURE_MIGRATION.md`, `DESIGN_SYSTEM.md`, `UX_GUIDELINES.md`), nova navegação desktop/mobile, Visão Geral orientada à ação, Configurações em 5 categorias, Modo de concentração e linguagem natural em `pt-BR`.
  3. Workflows CI/CD `.github/workflows/android.yml` e `.github/workflows/release.yml` corrigidos (sem pacote legado `tools`, `contents: write` mínimo, verificação de APK e `sha256sum -c`) + `versionCode=1000003`.
- **Próximas etapas:**
  1. Validar testes reais do proprietário no Windows x64 e smartphone Android físico ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)).
  2. Retomar curadoria incremental de *Xadrez Vitorioso: Táticas* (`págs. físicas 41–50`, Cap. 3 — *A cravada*).
  3. Pré-`1.0.0` estável: `LICENSE` raiz, Authenticode, Play App Signing e alinhamento ELF 16 KiB no Android 15+.

---

## 3. Baseline Verificada (`2026-12-09`)

`npm audit` `0` · `cargo audit` `0` · SBOM `659` (`0` GPL/AGPL runtime) · `npm run build` OK · Vitest **`40/40`** · Playwright **`30/30`** (7 resoluções) · Clippy **`0`** · Rust **`134/134`** + Stockfish 19 real **`3/3`** · `ruff` **`0`** · `pytest` **`9/9`**.
