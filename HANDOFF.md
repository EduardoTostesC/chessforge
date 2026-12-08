# Guia Compacto de Continuidade (`HANDOFF.md`)

Documento enxuto para recuperar 100% do contexto operacional do **ChessForge** em novas conversas sem desperdício de tokens. Detalhes completos em [PROJECT_STATE.md](PROJECT_STATE.md) e [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md).

---

## 1. Identificação Técnica Atual (`2026-12-08`)

- **Workspace:** `c:\Users\Eduardo Tostes\Desktop\chessforge\chessforge`
- **Repositório:** `https://github.com/EduardoTostesC/chessforge` (branch `main` sincronizada + tag `v1.0.0-rc.2`)
- **Versão / Banco:** `1.0.0-rc.2` (`versionCode=1000002`) · **SQLite `v18`** (`001_initial.sql` → `018_interactive_books.sql`, WAL + FTS5, 14 módulos em `pt-BR`, 13 livros interativos offline)
- **Empacotamento Tudo-em-Um:** **Stockfish 19 oficial embarcado** no Windows (`stockfish/stockfish-windows-x86-64.exe`) e no Android (`jniLibs/arm64-v8a/libstockfish.so`), com staging reproduzível via `scripts/prepare-bundled-stockfish.{ps1,sh}` e conformidade GPLv3 em `licenses/stockfish/` + [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
- **Pasta privada de livros (fora do Git):** `C:\ChessForge-Private\Books` (com `_pipeline/` ativo; *Xadrez Vitorioso: Táticas* em `40/212` págs. = `18,87%`).
- **Artefatos locais prontos (fora do Git):** `dist-release/` (`ChessForge-v1.0.0-rc.2-windows-x64-setup.exe` `78,04 MiB`, `ChessForge-v1.0.0-rc.2-windows-x64-portable.zip` `86,84 MiB`, `ChessForge-v1.0.0-rc.2-android-arm64-v8a-debug.apk` `89,67 MiB`, `SHA256SUMS.txt`).

---

## 2. Onde Paramos e Próximas Etapas

- **Concluído:** Prompts `00` a `17` (incluindo `16-A`, `16-B.1`, págs. `1–40` de *Xadrez Vitorioso: Táticas*, auditoria global, empacotamento tudo-em-um Windows x64 + Android `arm64-v8a` com Stockfish 19, documentação completa, workflows CI/CD + `release.yml` e publicação `v1.0.0-rc.2`).
- **Próximas ações recomendadas:**
  1. **Coletar feedback dos testes reais do proprietário** no Windows x64 e no smartphone Android `arm64-v8a` físico ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)) e corrigir eventuais achados antes de promover para `v1.0.0` estável.
  2. **Retomar processamento incremental de *Xadrez Vitorioso: Táticas*** pelo intervalo físico **`41 a 50`** (Cap. 3 — *A cravada*, a partir do *Diagrama 29*), mantendo **1 livro por tarefa**, lotes `<= 10` páginas e zero arquivos privados no Git.
  3. **Pré-`1.0.0`:** definir `LICENSE` raiz, assinatura Authenticode (Windows) e keystore de produção (Android).

---

## 3. Ambientes e Comandos Essenciais (Windows PowerShell 5.1)

*(PowerShell 5.1 — use `;` e `$LASTEXITCODE`, nunca `&&`.)*

```powershell
# Frontend, Rust, Auditoria e Stockfish
$env:PATH = "$env:LOCALAPPDATA\ChessForgeDev\node-v24.22.3-win-x64;$env:LOCALAPPDATA\ChessForgeDev\audit\bin;$env:PATH"
$env:CHESSFORGE_TEST_STOCKFISH = "$env:LOCALAPPDATA\ChessForgeDev\stockfish\stockfish-windows-x86-64-universal.exe"

# Android SDK 36 + NDK 27.2.12479018 + JDK 17
$env:JAVA_HOME = "$env:LOCALAPPDATA\ChessForgeDev\android\jdk17"
$env:ANDROID_HOME = "$env:LOCALAPPDATA\ChessForgeDev\android\sdk"
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
$env:NDK_HOME = "$env:ANDROID_HOME\ndk\27.2.12479018"
$env:CHESSFORGE_TEST_SIGN_RELEASE = "1"

# Book Content Processor (Python 3.12 venv isolado — 0 GPL/AGPL)
$Py = "$env:LOCALAPPDATA\ChessForgeDev\book-pipeline-venv\Scripts\python.exe"
```

**Baseline verificada (`2026-12-08`, `1.0.0-rc.2`):** `npm audit` `0` · `cargo audit` `0` (`serde_json 1.0.157`) · SBOM `659` (`0` GPL/AGPL runtime) · `npm run build` OK · Vitest **`38/38`** · Playwright **`29/29`** · Clippy **`0`** · Rust **`134/134`** + Stockfish 19 real **`2/2`** · `ruff` **`0`** · `pytest` **`9/9`** · NSIS (`78,04 MiB`) + Portátil ZIP (`86,84 MiB`) + APK Android (`89,67 MiB`, `apksigner` OK).

---

## 4. Documentos-Chave de Referência

- **Lançamento & Qualidade:** [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md) · [RELEASE_NOTES.md](RELEASE_NOTES.md) · [TEST_REPORT.md](TEST_REPORT.md) · [FEATURE_MATRIX.md](FEATURE_MATRIX.md) · [ROADMAP.md](ROADMAP.md)
- **Guias & Testes Reais:** [USER_GUIDE.md](USER_GUIDE.md) · [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md) · [CHAMPIONSHIP_MODE.md](CHAMPIONSHIP_MODE.md) · [BUILD_WINDOWS.md](BUILD_WINDOWS.md) · [BUILD_ANDROID.md](BUILD_ANDROID.md) · [PLATFORM_PARITY.md](PLATFORM_PARITY.md)
- **Livros & Pipeline:** [BOOK_PIPELINE.md](BOOK_PIPELINE.md) · [BOOKS_AUDIT_REPORT.md](BOOKS_AUDIT_REPORT.md) · [BOOKS_COVERAGE_REPORT.md](BOOKS_COVERAGE_REPORT.md)
