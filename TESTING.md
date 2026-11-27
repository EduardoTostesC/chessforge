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
