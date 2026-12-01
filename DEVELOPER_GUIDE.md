# Guia do Desenvolvedor — ChessForge (`1.0.0-rc.1`)

Este guia documenta o ambiente de desenvolvimento, a organização modular, os comandos de verificação, geração de SBOM e empacotamento multiplataforma (Windows x64 e Android `arm64-v8a`).

---

## 1. Pré-requisitos

### Desktop Windows x64
- **Node.js 24 LTS** (`>=24 <25`)
- **Rust estável** (`rustc`, `cargo`, `rustfmt`, `clippy`) + Visual Studio Build Tools (MSVC x64)
- **Microsoft Edge** (usado pelo Playwright para testes E2E)
- **NSIS 3.13** validado via `scripts/prepare-nsis-tools.ps1` (para empacotamento de instalador Windows)
- Opcional: **Stockfish** oficial para os testes de integração marcados `#[ignore]` (`CHESSFORGE_TEST_STOCKFISH`)

### Android (`arm64-v8a`)
- **JDK 17**, **Android SDK** (API 36), **Android NDK 27** (`27.2.12479018`) e target Rust `aarch64-linux-android` (`rustup target add aarch64-linux-android`). Consulte [BUILD_ANDROID.md](BUILD_ANDROID.md).

---

## 2. Arquitetura e separação de camadas

Consulte [ARCHITECTURE.md](ARCHITECTURE.md) e [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md):
- `src/components/`: componentes React 19 em `pt-BR` (sem regras enxadrísticas pesadas nem acesso direto ao SQLite).
- `src/domain/`: regras puras de xadrez (`chess.js`), saldo material, métricas `cf-eval-v1`, parser streaming PGN e metadados de catálogo.
- `src/infrastructure/`: adaptador de capacidades multiplataforma (`platform.ts`), ponte tipada Tauri IPC/Channel (`desktop.ts`), controle térmico/bateria mobile (`mobile-engine.ts`), sincronização (`sync.ts`) e Web Workers.
- `src-tauri/src/`: núcleo nativo Rust off-thread (`spawn_blocking`), SQLite WAL com migrações v1–v11 (`migrations/`), UCI persistente (`engine.rs`), análise/fila/cache (`analysis/`), diagnóstico (`intelligence/`), aberturas/FSRS-5 (`openings/`), Academia (`academy/`), Treinador (`coach/`), Backup portátil `cf-backup-v1` (`backup/`) e Preparação Competitiva Pro (`pro_db.rs`, `tournaments.rs`, `opponents.rs`, `engines_hub.rs`, `syzygy.rs`, `reports.rs`).

### Regras essenciais (`AGENTS.md`)
- Todos os textos de interface em português brasileiro (`pt-BR`).
- Validar toda FEN, lance UCI e entrada externa em Rust (`cozy-chess`) antes de persistir ou enviar a engines.
- Executar todo trabalho SQLite, criptografia e UCI fora da thread de interface (`spawn_blocking`).
- Jamais copiar arquivos SQLite WAL abertos diretamente (use `rusqlite::backup::Backup`).
- Manter **0 dependências GPL/AGPL** no binário compilado; Stockfish permanece processo externo.

---

## 3. Comandos principais de verificação

```powershell
# Frontend: tipagem, build, testes unitários (Vitest) e E2E (Playwright)
npm ci
npm run build
npm test
npm run test:e2e
npm audit --audit-level=low

# Backend Rust: formatação, clippy estrito, testes e auditoria de segurança
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo audit --file src-tauri/Cargo.lock

# Testes reais com Stockfish oficial (opcional, requer binário local)
$env:CHESSFORGE_TEST_STOCKFISH = "C:\caminho\stockfish-windows-x86-64-universal.exe"
cargo test --locked --manifest-path src-tauri/Cargo.toml --test analysis_subsystem --test native_integration -- --ignored --nocapture

# Benchmarks reais de escala (100, 1.000 e 10.000 partidas em --release)
cargo test --release --locked --manifest-path src-tauri/Cargo.toml --test release_audit_benchmarks -- --ignored --nocapture

# Geração de SBOM CycloneDX 1.5 e verificação de licenças GPL/AGPL
node scripts/generate-sbom.mjs
```

---

## 4. Empacotamento Windows e Android

```powershell
# Windows x64 (executável + instalador NSIS)
npm run tauri -- build --bundles nsis --config src-tauri/tauri.windows.conf.json

# Android arm64-v8a (APK e AAB)
npm run tauri -- android build --apk --target aarch64 --config src-tauri/tauri.android.conf.json
npm run tauri -- android build --aab --target aarch64 --config src-tauri/tauri.android.conf.json
```

Consulte [BUILD_WINDOWS.md](BUILD_WINDOWS.md) e [BUILD_ANDROID.md](BUILD_ANDROID.md) para variáveis de ambiente, assinatura e workflows GitHub Actions (`.github/workflows/windows.yml` e `.github/workflows/android.yml`).
