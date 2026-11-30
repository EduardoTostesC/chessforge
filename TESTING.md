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

- **Vitest (17 testes em 4 arquivos):** cobre roque, en passant, promoção, mate, empate, legalidade, exigência de `SetUp "1"` com `FEN`, reconstrução de histórico, sinais/limites/`mate 0` e curva logística da barra de avaliação, cálculo de material e peças capturadas, extração/formatação de metadados de catálogo e parser streaming PGN (bytes UTF-8, stubs sem lances e recuperação após aspas abertas).
- **Playwright (7 fluxos no Microsoft Edge sobre `vite preview`):** testa o bundle de produção e os Web Workers compilados reais (eliminando flakiness de inicialização a frio do servidor de desenvolvimento). Cobre tabuleiro, promoção, exportação, navegação, tema, cancelamento automático de engine sem erro vermelho, linha de exploração temporária, anel de captura *en passant*, PVs clicáveis, catálogo com ECO/ratings/exclusão, visão geral e sincronização online.
- **Rust (21 testes unitários + 1 smoke test Stockfish):** cobre migrações v1→v4 (incluindo backfill de PGN local e remoto), revalidação de banco substituído no mesmo caminho, persistência da sessão, deduplicação local e remota, pré-filtro `existing_source_ids`, busca multi-termo sem acentos, filtro por origem, contagem total em snapshot transacional, exclusão, `overview`, rejeição atômica de lote ilegal, `MultiPvTracker` (snapshots completos e proteção de scores exatos), `PositionHistory` multi-lance, posições terminais sem PV, controle de análise concorrente, validação de endereços mensais, `Retry-After`, cooldowns e rejeição de lotes obsoletos.

A validação com Stockfish real usa o executável oficial instalado localmente e exercita posição inicial, análise com histórico multi-lance (`1. e4 e5 2. Nf3 Nc6`) e cancelamento:

```powershell
$env:CHESSFORGE_TEST_STOCKFISH = 'C:\caminho\stockfish.exe'
cargo test --locked --manifest-path src-tauri/Cargo.toml stockfish_smoke -- --ignored
```

Antes de distribuir, verifique a inicialização do executável nativo em WebView2, o salvamento/recuperação da sessão, a migração de bancos existentes e o reconhecimento da engine na máquina-alvo.

## Auditoria de dependências e integrações

```powershell
npm audit --audit-level=low
cargo install cargo-audit --locked --version 0.23.0
cargo audit --file src-tauri/Cargo.lock
cargo tree --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc -i glib
```

- Na `0.4.0`, a remoção da dependência não utilizada `@fontsource/noto-sans-symbols-2` manteve `npm audit --audit-level=low` com **0 vulnerabilidades**.
- O `cargo audit` reporta **0 vulnerabilidades conhecidas** (mantendo os 3 avisos informativos fora do grafo Windows x64: `chrono`, `proc-macro-error` e `glib`).
- Os testes de integração remota com APIs reais (Chess.com e Lichess) e validação de instalação NSIS em máquina limpa seguem os critérios registrados na auditoria da versão `0.3.0` e permanecem como verificação de release antes de distribuição pública. [SQLite](https://rustsec.org/advisories/RUSTSEC-2026-0459) · [chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543) · [proc-macro-error](https://rustsec.org/advisories/RUSTSEC-2024-0370) · [glib](https://rustsec.org/advisories/RUSTSEC-2024-0429)
