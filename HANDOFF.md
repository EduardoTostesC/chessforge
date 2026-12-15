# Guia Compacto de Continuidade (`HANDOFF.md`)

Documento enxuto para recuperar 100% do contexto operacional do **ChessForge** em novas conversas. Detalhes em [PROJECT_STATE.md](PROJECT_STATE.md), [ANDROID_CRASH_REPORT.md](ANDROID_CRASH_REPORT.md), [ENGINE_REGRESSION_REPORT.md](ENGINE_REGRESSION_REPORT.md) e [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md).

---

## 1. Identificação Técnica Atual (`2026-12-15`)

- **Workspace:** `c:\Users\Eduardo Tostes\Desktop\chessforge\chessforge`
- **Repositório:** `https://github.com/EduardoTostesC/chessforge` (`main` + tag `v1.0.0-rc.4`)
- **Versão / Banco:** `1.0.0-rc.4` (`versionCode = 1000004`) · **SQLite `v19`** (`019_onboarding_goals_and_training.sql`, WAL + FTS5, 14 áreas + Onboarding + Treino de hoje, 13 livros offline)
- **Tudo-em-Um (16 KB Ready):** **Stockfish 19 oficial embarcado** no Windows (`stockfish/stockfish-windows-x86-64.exe`) e no Android (`jniLibs/arm64-v8a/libstockfish.so`, compilado do código-fonte oficial `sf_19` com NDK 27 em modo PIE + 16 KB `align 2**14`, API 24+), conformidade GPLv3 em `licenses/stockfish/`.
- **Artefatos locais (`dist-release/`, fora do Git):**
  - `ChessForge-v1.0.0-rc.4-windows-x64-setup.exe` (`78,22 MiB`, SHA-256 `4c2c7883aa4f586dbc04a5b51fdf114cd27d7278ed280844551440109c18166e`)
  - `ChessForge-v1.0.0-rc.4-windows-x64-portable.zip` (`87,09 MiB`, SHA-256 `a96257170e2c3ba5ba14ded8e966c4026f31c25adef3843c8b4dabe208411041`)
  - `ChessForge-v1.0.0-rc.4-android-arm64-v8a-debug.apk` (`90,10 MiB`, `versionCode 1000004`, SHA-256 `e7f1d89d18261ee0a41eff3d240be36df6cdc48a6c04c90f4194a3f35b98edbf`)
- **Pasta privada de livros (fora do Git):** `C:\ChessForge-Private\Books` (*Xadrez Vitorioso: Táticas* em `40/212` = `18,87%`; próximo lote `41–50`).

---

## 2. Onde Paramos e Próximas Etapas

- **Concluído na Etapa 19 (`1.0.0-rc.4`):**
  1. **Crash P0 do Android corrigido e comprovado ao vivo:** causa raiz confirmada via `adb logcat` (`NoSuchMethodException: SerializationFeature.values []` por ausência de regras R8/ProGuard), corrigida em `build.gradle.kts` + `proguard-rules.pro`; alinhamento ELF 16 KB em `libchessforge.so` (`.cargo/config.toml`) e `libstockfish.so` (Stockfish 19 PIE NDK 27); validado ao vivo nos emuladores Android 15 (4 KB e 16 KB) com `0` crashes e execução UCI real de `libstockfish.so` (`exit 0`).
  2. **Onboarding Personalizado + Treino de Hoje + Minha Evolução:** migração `SQLite v19`, `onboarding.rs` (12 comandos IPC), `OnboardingWizard.tsx` (11 etapas offline), `TodayWorkoutView.tsx` (Treino de hoje, Rotina semanal, Minha evolução por plataforma) com isolamento por perfil e compatibilidade `cf-backup-v1`.
  3. **Modo Simples (padrão) vs. Modo Avançado:** preferência persistida *Mostrar informações técnicas avançadas* (desativada por padrão), `PreferencesContext.tsx`, `terminology.ts` e remoção de jargões de engenharia (`RD ±220`, `FSRS-5`, `ACPL`, `MultiPV`, `NNUE`) do uso cotidiano.
  4. **CI Android endurecida:** `.github/workflows/android.yml` compila `--release` (exercitando R8/ProGuard) e verifica alinhamento ELF 16 KB junto ao `release.yml`.
- **Próximas etapas:**
  1. Validar o instalador Windows e o APK `1.0.0-rc.4` no smartphone Android físico do proprietário ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)).
  2. Retomar curadoria incremental de *Xadrez Vitorioso: Táticas* (`págs. físicas 41–50`, Cap. 3 — *A cravada*).
  3. Pré-`1.0.0` estável: `LICENSE` raiz, certificado Authenticode (Windows) e Play App Signing (Android).

---

## 3. Baseline Verificada (`2026-12-15`)

`npm audit` `0` · `cargo audit` `0` · SBOM `659` (`0` GPL/AGPL runtime) · `npm run build` OK · Vitest **`45/45`** · Playwright **`33/33`** · Clippy **`0`** · Rust **`138/138`** + Stockfish 19 real **`3/3`** · Android 15 Emuladores 4 KB & 16 KB **`0` crashes + Stockfish PIE UCI real OK** · `ruff` **`0`** · `pytest` **`9/9`**.
