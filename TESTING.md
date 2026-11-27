# Testes

No Windows, com Node.js 24 LTS, Rust estável, Visual Studio Build Tools e Microsoft Edge disponíveis:

```powershell
npm ci
npm run build
npm test
npm run test:e2e
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Vitest cobre roque, en passant, promoção, mate, empate, legalidade, importação, reconstrução de histórico, sinais da avaliação e separação de partidas PGN em blocos. Playwright cobre os fluxos do tabuleiro, importação, exportação, navegação e tema no Edge. O teste do catálogo usa o Web Worker real e substitui o transporte Tauri no navegador. Rust testa a migração v1→v2, a persistência da sessão, a deduplicação, a paginação, a rejeição atômica de lote ilegal, o parsing UCI e o controle da análise concorrente.

A validação com Stockfish real usa o executável oficial instalado localmente:

```powershell
$env:CHESSFORGE_TEST_STOCKFISH = 'C:\caminho\stockfish.exe'
cargo test --locked --manifest-path src-tauri/Cargo.toml stockfish_smoke -- --ignored
```

Antes de distribuir, verifique a inicialização do executável, o salvamento e recuperação da sessão e o reconhecimento da engine na máquina-alvo.

## Auditoria das integrações

Os testes Rust cobrem a migração v2→v3, a vinculação da origem sem repetir o PGN, a identidade remota, os endereços mensais aceitos, a interpretação de `Retry-After`, a persistência de pausas e a rejeição de respostas de lotes obsoletos. O teste Playwright usa o worker real e um canal IPC simulado para validar importação, catálogo e cancelamento.

O teste no executável usou um identificador Tauri e um banco separados. Foi realizada uma importação e uma repetição em cada API e um cancelamento. O teste do Lichess usou um cursor inicial para verificar uma janela recente. A pausa de HTTP 429 foi verificada em testes locais, sem provocar limitação no serviço real.

```powershell
npm audit --audit-level=low
cargo install cargo-audit --locked --version 0.23.0
cargo audit --file src-tauri/Cargo.lock
cargo tree --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc -i glib
```

A atualização para rusqlite 0.43.0 e libsqlite3-sys 0.40.0 corrigiu a versão afetada por RUSTSEC-2026-0459. O npm reportou zero vulnerabilidades. O RustSec reportou zero vulnerabilidades após a atualização, com avisos de manutenção para chrono e proc-macro-error e de segurança de memória para glib. Os três pacotes constam no lockfile multiplataforma, fora do grafo Windows x64 verificado com `cargo tree`. [SQLite](https://rustsec.org/advisories/RUSTSEC-2026-0459) · [chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543) · [proc-macro-error](https://rustsec.org/advisories/RUSTSEC-2024-0370) · [glib](https://rustsec.org/advisories/RUSTSEC-2024-0429)
