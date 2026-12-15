# Relatório Final de Consolidação e Lançamento — ChessForge `v1.0.0-rc.4`

**Data:** `2026-12-15`  
**Repositório:** `https://github.com/EduardoTostesC/chessforge`  
**Tag / Release:** `v1.0.0-rc.4` (`1.0.0-rc.4`, `versionCode = 1000004`, `SQLite v19`)  
**Objetivo:** Correção definitiva do crash de inicialização no Android (`Fase 19.1`), compatibilidade nativa ELF de 16 KB (incluindo Stockfish 19 Android PIE), onboarding personalizado de 11 etapas (`Fase 19.2`), Treino de hoje / Rotina semanal / Minha evolução (`Fase 19.3`), Modo Simples vs. Modo Avançado (`Fase 19.4`) e publicação dos artefatos **tudo-em-um** para Windows x64 e Android `arm64-v8a`.

---

## 1. Artefatos Reais Compilados e Verificados (Locais em `dist-release/`)

| Artefato | Plataforma | Tamanho Real | SHA-256 (Build Local Verificado) | Conteúdo Verificado |
| --- | --- | --- | --- | --- |
| `ChessForge-v1.0.0-rc.4-windows-x64-setup.exe` | Windows x64 (NSIS) | `78,22 MiB` (`82.019.821` bytes) | `4c2c7883aa4f586dbc04a5b51fdf114cd27d7278ed280844551440109c18166e` | `chessforge.exe` (`--release`), `stockfish/stockfish-windows-x86-64.exe` (Stockfish 19 oficial), `13` livros offline, `licenses/stockfish/{COPYING,AUTHORS}.txt` e `THIRD_PARTY_LICENSES.md`. |
| `ChessForge-v1.0.0-rc.4-windows-x64-portable.zip` | Windows x64 (Portátil) | `87,09 MiB` (`91.319.385` bytes) | `a96257170e2c3ba5ba14ded8e966c4026f31c25adef3843c8b4dabe208411041` | `ChessForge.exe` (`34,87 MiB`, SHA-256 `bc944cc5f3094ae2e8eb2a1f3910cced2e90e40a389c781f24f3995695f9ed97`), `stockfish/stockfish-windows-x86-64.exe`, `licenses/` e `THIRD_PARTY_LICENSES.md`. |
| `ChessForge-v1.0.0-rc.4-android-arm64-v8a-debug.apk` | Android `arm64-v8a` | `90,10 MiB` (`94.481.572` bytes) | `e7f1d89d18261ee0a41eff3d240be36df6cdc48a6c04c90f4194a3f35b98edbf` | `versionName=1.0.0-rc.4`, `versionCode=1000004`, `minSdk=24`, `targetSdk=36`, R8/ProGuard corrigido, `lib/arm64-v8a/libchessforge.so` (`align 2**14`), `lib/arm64-v8a/libstockfish.so` (Stockfish 19 PIE `99.895.848` bytes, `align 2**14`), `0` `.exe`, `COPYING.txt` e `apksigner verify` OK (`Android Debug`). |

---

## 2. Evidências de Estabilidade Android, Qualidade e Segurança (`2026-12-15`)

- **Android P0 Crash + 16 KB + Stockfish 19 PIE:** ver [`ANDROID_CRASH_REPORT.md`](ANDROID_CRASH_REPORT.md) — causa raiz comprovada em `adb logcat` (`NoSuchMethodException: SerializationFeature.values []` por ausência de regras R8/ProGuard), corrigida e validada ao vivo em emuladores Android 15 (4 KB e 16 KB) com `0` crashes do ChessForge, `0` avisos 16 KB, `100%` dos segmentos `PT_LOAD` em `align 2**14` e execução UCI real de `libstockfish.so` (`id name Stockfish 19` → `uciok` → `bestmove`, código `0`).
- **Segurança & SBOM:** `npm audit --audit-level=low` = **`0` vulnerabilidades** · `cargo audit --file src-tauri/Cargo.lock` = **`0` vulnerabilidades** · SBOM CycloneDX 1.5 (`659` componentes, `0` GPL/AGPL em runtime).
- **Frontend & E2E:** `npm run build` (`0` erros) · Vitest **`45/45`** · Playwright **`33/33`** (incluindo `prompt19-onboarding-and-simple-mode.spec.ts`, `variant-analysis-regression.spec.ts` e matriz de 7 resoluções desktop/mobile).
- **Backend Rust & Python:** `cargo fmt --check` OK · `cargo clippy --locked --all-targets -- -D warnings` (`0` avisos) · `cargo test --locked` **`138/138`** + Stockfish 19 real **`3/3`** · `ruff` (`0` avisos) · `pytest` **`9/9`**.
- **Documentação & Capturas:** [`ANDROID_CRASH_REPORT.md`](ANDROID_CRASH_REPORT.md), [`ONBOARDING.md`](ONBOARDING.md), [`PERSONALIZED_TRAINING.md`](PERSONALIZED_TRAINING.md), [`ADAPTIVE_COACH.md`](ADAPTIVE_COACH.md), [`RATING_GOALS.md`](RATING_GOALS.md), [`TERMINOLOGY_GUIDE.md`](TERMINOLOGY_GUIDE.md), [`UX_RESEARCH.md`](UX_RESEARCH.md) e capturas atualizadas em [`docs/screenshots/`](docs/screenshots/).

---

## 3. Auditoria Git, CI/CD e Limitações Honestas

- **CI/CD Android endurecido:** `.github/workflows/android.yml` passou a compilar o APK `--release` (exercitando R8/ProGuard na CI!) e ambos `.github/workflows/android.yml` e `.github/workflows/release.yml` validam automaticamente o alinhamento ELF de 16 KB (`align 2**14`) em `libchessforge.so` e `libstockfish.so` antes da publicação.
- **Zero vazamento privado:** 0 PDFs comerciais, 0 arquivos de `C:\ChessForge-Private\`, 0 bancos SQLite pessoais, 0 chaves/credenciais e 0 binários compilados no Git.
- **Branch preservada:** `feat/persistent-uci-streaming` (`a42554b`) preservada sem exclusão.
- **Limitações honestas pré-`1.0.0` estável:**
  1. Validação presencial em smartphone Android `arm64-v8a` físico pelo proprietário (testado ao vivo em emuladores Android 15 4 KB e 16 KB).
  2. Certificado Authenticode (Windows), keystore de produção (Android) e arquivo `LICENSE` raiz aguardando definição do proprietário.
  3. Curadoria incremental privada de *Xadrez Vitorioso: Táticas* mantida no checkpoint seguro (`40/212` págs.; próximo lote `41–50`).
