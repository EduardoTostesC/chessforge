# Relatório Final de Consolidação e Lançamento — ChessForge `v1.0.0-rc.3`

**Data:** `2026-12-09`  
**Repositório:** `https://github.com/EduardoTostesC/chessforge`  
**Tag / Release:** `v1.0.0-rc.3` (`1.0.0-rc.3`, `versionCode=1000003`, `SQLite v18`)  
**Objetivo:** Correção definitiva do bug de avaliação de variantes (`Etapa 18.1`), refinamento completo de UX/UI com preservação de 100% das funcionalidades (`Etapas 18.2–18.4`), correção dos workflows CI/CD Android/Release e entrega dos novos pacotes **tudo-em-um (Stockfish 19 embarcado)** para Windows x64 e Android `arm64-v8a`.

---

## 1. Artefatos Reais Compilados e Verificados (Locais em `dist-release/`)

| Artefato | Plataforma | Tamanho Real | SHA-256 (Build Local Verificado) | Conteúdo Verificado |
| --- | --- | --- | --- | --- |
| `ChessForge-v1.0.0-rc.3-windows-x64-setup.exe` | Windows x64 (NSIS) | `78,06 MiB` (`81.847.034` bytes) | `D8186CB6D673A7834314CB95D9E990FF28F7E23C4E5A7A074C3AF2E8A1333743` | `chessforge.exe` (`--release`), `stockfish/stockfish-windows-x86-64.exe` (Stockfish 19 oficial), `13` livros offline, `licenses/stockfish/{COPYING,AUTHORS}.txt` e `THIRD_PARTY_LICENSES.md`. |
| `ChessForge-v1.0.0-rc.3-windows-x64-portable.zip` | Windows x64 (Portátil) | `86,84 MiB` (`91.057.680` bytes) | `178318228FAA1147D97996015FFA40BEBB435F571F5E304843068E8980E8E9B9` | `ChessForge.exe` (`33,98 MiB`, SHA-256 `7ADD9B37DA69B98AE71380518B4CDA4A2C7D41FF049651C80ABA5B8A5C3A6149`), `stockfish/stockfish-windows-x86-64.exe`, `licenses/` e `THIRD_PARTY_LICENSES.md`. |
| `ChessForge-v1.0.0-rc.3-android-arm64-v8a-debug.apk` | Android `arm64-v8a` | `89,67 MiB` (`94.028.711` bytes) | `19D7A77F6FC1836E3A5FE3DB313B777AFDF7824F72D9BE81FE8B7B676A6FDD46` | `versionName=1.0.0-rc.3`, `versionCode=1000003`, `lib/arm64-v8a/libchessforge.so` (`--release`, `42,36 MB` / `11,30 MB` comp.), `lib/arm64-v8a/libstockfish.so` (`100,70 MB` / `79,93 MB` comp.), `0` `.exe`, `COPYING.txt` e `apksigner verify` OK (`Android Debug`). |

---

## 2. Evidências de Qualidade, Regressão e Segurança (`2026-12-09`)

- **Etapa 18.1 (Engine & Variantes):** ver [`ENGINE_REGRESSION_REPORT.md`](ENGINE_REGRESSION_REPORT.md) — causa raiz confirmada e corrigida; `useInteractiveAnalysis` compartilhado + contrato `WhiteEval` + `variant-analysis-regression.spec.ts` (13 cenários) + regressão real Stockfish 19 (`balanced_ruy_lopez_white=Cp(31)`, `damiano_white_winning_white=Cp(423)`, `fools_mate_in_1_white=Mate(-1)` `best=d8h4`, terminal `Mate(0)`).
- **Segurança & SBOM:** `npm audit --audit-level=low` = **`0` vulnerabilidades** · `cargo audit --file src-tauri/Cargo.lock` = **`0` vulnerabilidades** · SBOM CycloneDX 1.5 (`659` componentes, `0` GPL/AGPL em runtime).
- **Frontend & Multi-Viewport:** `npm run build` (`0` erros) · Vitest **`40/40`** · Playwright **`30/30`** (incluindo matriz de 7 resoluções: `1280×720`, `1366×768`, `1920×1080`, `360×800`, `390×844`, `412×915`, `844×390`, temas Claro/Escuro, Configurações categorizadas, Modo de concentração e offline).
- **Backend Rust & Python:** `cargo fmt --check` OK · `cargo clippy --locked --all-targets -- -D warnings` (`0` avisos) · `cargo test --locked` **`134/134`** + Stockfish 19 real **`3/3`** · `ruff` (`0` avisos) · `pytest` **`9/9`**.
- **UX/UI & Preservação:** [`UX_AUDIT.md`](UX_AUDIT.md), [`UX_FEATURE_MIGRATION.md`](UX_FEATURE_MIGRATION.md), [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md), [`UX_GUIDELINES.md`](UX_GUIDELINES.md) e novas capturas reais em [`docs/screenshots/`](docs/screenshots/).

---

## 3. Auditoria Git, Workflows e Limitações Honestas

- **Workflows corrigidos:** `.github/workflows/android.yml` e `.github/workflows/release.yml` corrigidos para não solicitar o pacote legado `tools` no `android-actions/setup-android@v3`, com `contents: write` restrito ao job de publicação, validação estrita de tag, verificação de APK e `sha256sum -c`.
- **Zero vazamento privado:** 0 PDFs comerciais, 0 arquivos de `C:\ChessForge-Private\`, 0 bancos SQLite pessoais, 0 chaves/credenciais e 0 binários grandes no Git.
- **Branch preservada:** `feat/persistent-uci-streaming` (`a42554b`, protótipo superado) mantida sem exclusão.
- **Limitações honestas pré-`1.0.0` estável:**
  1. Validação presencial em smartphone Android `arm64-v8a` físico (`adb devices` vazio no ambiente) + validação de compatibilidade ELF 16 KiB no Android 15+.
  2. Teste de instalação limpa em Windows sem ferramentas dev + certificado Authenticode (Windows) e keystore de produção (Android).
  3. Definição do arquivo `LICENSE` raiz e continuidade editorial de *Xadrez Vitorioso: Táticas* (`40/212` págs.; próximo lote `41–50`).
