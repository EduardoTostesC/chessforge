# Relatório Final de Consolidação e Lançamento — ChessForge `v1.0.0-rc.2`

**Data:** `2026-12-08`  
**Repositório:** `https://github.com/EduardoTostesC/chessforge`  
**Tag / Release:** `v1.0.0-rc.2` (`1.0.0-rc.2`, `versionCode=1000002`, `SQLite v18`)  
**Objetivo:** Primeira versão completa, auditada, instalável e autossuficiente (**tudo-em-um com Stockfish 19 embarcado**) para testes reais do proprietário em **Windows x64** e **Android (`arm64-v8a`)**.

---

## 1. Artefatos Reais Compilados e Verificados (Locais em `dist-release/`)

> Todos os binários grandes permanecem fora do Git (`.gitignore` bloqueia `dist-release/`, `*.exe`, `*.apk`, `*.pdf`, `*.sqlite*`) e são publicados via GitHub Releases pela tag `v1.0.0-rc.2` ([`.github/workflows/release.yml`](.github/workflows/release.yml)).

| Artefato | Plataforma | Tamanho Real | SHA-256 (Build Local Verificado) | Conteúdo Verificado |
| --- | --- | --- | --- | --- |
| `ChessForge-v1.0.0-rc.2-windows-x64-setup.exe` | Windows x64 (NSIS) | `78,04 MiB` (`81.831.672` bytes) | `E275AF96A80ABB81718F25BC2D954264F0074B799642688CF4F9769559561733` | `chessforge.exe` (`--release`), `stockfish/stockfish-windows-x86-64.exe` (Stockfish 19 oficial), `13` livros offline, `licenses/stockfish/{COPYING,AUTHORS}.txt` e `THIRD_PARTY_LICENSES.md`. |
| `ChessForge-v1.0.0-rc.2-windows-x64-portable.zip` | Windows x64 (Portátil) | `86,84 MiB` (`91.055.725` bytes) | `ED26F6BAC7AC741AEC561368192C071D3CD35413F719FD8345B4B74CA10EA1DC` | `ChessForge.exe` (`33,98 MiB`, SHA-256 `A8E7BEFBEC2AC093F7114F658CA1121075AF673A27B4052C01036E8A96FFDFFE`), `stockfish/stockfish-windows-x86-64.exe` (`103.046.300` bytes), `licenses/` e `THIRD_PARTY_LICENSES.md`. |
| `ChessForge-v1.0.0-rc.2-android-arm64-v8a-debug.apk` | Android `arm64-v8a` | `89,67 MiB` (`94.027.727` bytes) | `8C1216C02379F67D837D1B5710CAFD14953F05E286DD9F50C7C2B16D61E05777` | `lib/arm64-v8a/libchessforge.so` (`--release`, `42,36 MB` / `11,30 MB` comp.), `lib/arm64-v8a/libstockfish.so` (Stockfish 19 oficial `arm64-v8a`, `100,70 MB` / `79,93 MB` comp.), `0` arquivos `.exe`, `licenses/stockfish/COPYING.txt` e assinatura verificada por `apksigner verify`. |

*Nota sobre reprodutibilidade:* ao acionar o workflow `.github/workflows/release.yml` no GitHub Actions (runners limpos `windows-latest` e `ubuntu-latest`), os artefatos anexados à GitHub Release incluem seu próprio arquivo `SHA256SUMS.txt` correspondente àqueles builds de CI.

---

## 2. Evidências de Qualidade, Segurança e Testes ([TEST_REPORT.md](TEST_REPORT.md))

- **Segurança de dependências:** `npm audit --audit-level=low` = **`0` vulnerabilidades** · `cargo audit --file src-tauri/Cargo.lock` = **`0` vulnerabilidades** (após patch `serde_json 1.0.154 → 1.0.157` corrigindo `RUSTSEC-2026-0649`/`0650` e `pin-project-lite 0.2.18 → 0.2.19`).
- **SBOM CycloneDX 1.5:** [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json) com **`659` componentes** (`524` Rust + `135` npm) e **`0` dependências de runtime GPL/AGPL**. Stockfish 19 é empacotado exclusivamente como sidecar isolado GPLv3 com conformidade documentada em [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
- **Frontend:** `npm run build` (`tsc --noEmit && vite build`) = **`0` erros** · Vitest = **`38/38`** (10 arquivos) · Playwright E2E = **`29/29`** (desktop `1440×900`, Android `390×844` / `844×390`, temas claro/escuro, acessibilidade, modo offline).
- **Backend Rust:** `cargo fmt --check` OK · `cargo clippy --locked --all-targets -- -D warnings` = **`0` avisos** · `cargo test --locked` = **`134/134`** (`58` unitários + `76` integração) + **`2/2` testes reais Stockfish 19** (`--ignored`).
- **Verificação UCI do Stockfish 19 embarcado:** `id name Stockfish 19` / `uciok` / `readyok` validados diretamente contra `src-tauri/bundled-stockfish/stockfish-windows-x86-64.exe`, e SHA-256 dos binários Windows (`45bc8e49...cbd0`) e Android (`ffd8fc20...daf8`) verificados estritamente pelos scripts `scripts/prepare-bundled-stockfish.{ps1,sh}`.
- **Book Content Processor (Python):** `ruff check tools/book_pipeline` = **`0` avisos** · `pytest` = **`9/9` aprovados**.

---

## 3. Cobertura de Funcionalidades e Livros

- **Matriz de funcionalidades:** [FEATURE_MATRIX.md](FEATURE_MATRIX.md) inventaria **42 funcionalidades** nas 14 áreas do aplicativo com estado objetivo real.
- **Livros interativos pré-instalados:** **`13`** livros offline prontos desde o 1º uso (11 categorias + *Caderno Tático I* e *Caderno Tático II*).
- **Curadoria de biblioteca privada (`C:\ChessForge-Private\Books`, fora do Git):** *Xadrez Vitorioso: Táticas* com **`40/212` páginas físicas processadas (`18,87%`)**, `49` posições reconstruídas (`43` validadas com Stockfish 19, `6` em `review_queue`) e `79` referências de leitura acompanhada ([BOOKS_AUDIT_REPORT.md](BOOKS_AUDIT_REPORT.md) e [BOOKS_COVERAGE_REPORT.md](BOOKS_COVERAGE_REPORT.md)).

---

## 4. Auditoria Git, Branches e Privacidade

- **Branch principal:** `main` consolidada e sincronizada com `origin/main` + tag anotada `v1.0.0-rc.2`.
- **Branch preservada sem exclusão nem merge forçado:** `feat/persistent-uci-streaming` (`a42554b`, protótipo inicial do Prompt 04 já superado por `feat/professional-analysis-engine` / `fefa8af`, que está integralmente em `main`). Preservada intacta conforme política de segurança Git.
- **Zero vazamento privado:** auditoria de `git status` e arquivos rastreados confirma **0** PDFs comerciais, **0** arquivos de `C:\ChessForge-Private\`, **0** bancos SQLite pessoais, **0** backups `.cfbackup`, **0** chaves/credenciais e **0** binários `.exe`/`.so`/`.apk` no histórico Git.

---

## 5. Limitações Honestas e Próximos Passos Pós-RC2

1. **Testes presenciais em aparelho Android físico (`adb devices` vazio neste ambiente):** validar no smartphone real usando [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md) (instalação, SQLite entre reinícios, execução real do `libstockfish.so`, rotação, SAF/backup `.cfbackup`, sincronização ao vivo e comportamento térmico).
2. **Teste de instalação limpa no Windows x64:** executar `ChessForge-v1.0.0-rc.2-windows-x64-setup.exe` em máquina limpa e validar primeiro clique com Stockfish 19 embarcado.
3. **Pré-requisitos para `v1.0.0` estável:** certificado Authenticode (Windows), keystore de produção / Play App Signing (Android) e decisão do proprietário sobre o arquivo `LICENSE` raiz.
4. **Continuidade incremental de livros:** próximo lote recomendado de *Xadrez Vitorioso: Táticas* é **páginas físicas `41–50`** (Cap. 3 — *A cravada*, a partir do *Diagrama 29*).
