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

## Camadas de teste automatizado (`0.4.1`)

- **Vitest (18 testes em 4 arquivos — `src/domain/*.test.ts`):** cobre regras de xadrez, roque, en passant, promoção, mate, empate, exigência de `SetUp "1"` com `FEN`, scanner PGN para variantes e anotações preservadas (`{` em cabeçalhos, tags na mesma linha, NAGs), reconstrução de histórico, sinais/limites/`mate 0` e curva logística da barra de avaliação, cálculo de material/capturas, extração/formatação de metadados de catálogo e parser streaming PGN (bytes UTF-8, whitespace final no limite de 256 KiB, quebras CR-only, stubs sem lances e recuperação após aspas abertas).
- **Playwright (8 fluxos no Microsoft Edge sobre `vite preview` — `tests/*.spec.ts`):** testa o bundle de produção e os Web Workers compilados reais (simulando apenas a ponte `__TAURI_INTERNALS__`). Cobre tabuleiro, promoção, bloqueio de atalhos (`ArrowLeft`, `Shift+F`) por trás do modal de promoção, salvamento de estudo (`save_workspace`), exportação, navegação, tema, cancelamento automático da engine ao sair da aba ou mudar de posição, linha de exploração temporária (inclusive ao clicar em PV em estudo aberto), anel de captura *en passant*, catálogo com ECO/ratings/exclusão, visão geral e sincronização online.
- **Rust unitários (21 testes + 1 smoke test Stockfish em `src-tauri/src/`):** cobre migrações v1→v5, revalidação de banco substituído, persistência da sessão, deduplicação local/remota, busca multi-termo sem acentos, filtros, contagem total, exclusão, `overview`, `MultiPvTracker`, `PositionHistory`, posições terminais, controle de análise concorrente, validação de URLs mensais, `Retry-After`, cooldowns e rejeição de lotes obsoletos.
- **Rust integração nativa real (5 testes + 1 teste integrado com Stockfish em `src-tauri/tests/native_integration.rs`):** exercita a crate real `chessforge` sem mocks de IPC, validando:
  1. Contratos JSON camelCase TS ↔ Rust (`GameInput`, `GameQuery`, `Workspace`, `Settings`, `Options`), persistência real em caminho Windows com acentos e rejeições defensivas IPC (`initialFen`, `whiteElo > 4000`, bytes de controle, busca longa).
  2. Deduplicação em revanches no mesmo dia com lances idênticos (com e sem `StartTime`/`Link`) e invariante relacional 1-para-1 em `game_sources`.
  3. Ciclo completo de tombstones (`deleted_game_sources`): exclusão de partida sincronizada impede ressurreição em novas sincronizações, mas permite reimportação manual explícita via PGN local.
  4. Migração real em arquivo de banco legado v3 com múltiplas tags na mesma linha e diacríticos (`Sträßer`, `Ștefan`) para v5.
  5. Concorrência multi-thread real em SQLite WAL (leituras e escritas simultâneas sem erro de bloqueio).

### Validação com Stockfish oficial real

Com o executável oficial do Stockfish instalado localmente, execute ambos os testes nativos (`stockfish_smoke` e `native_stockfish_workspace_and_analysis_integration`):

```powershell
$env:CHESSFORGE_TEST_STOCKFISH = 'C:\caminho\stockfish.exe'
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored
```

## O que os testes automatizados ainda NÃO substituem

Os testes Playwright simulam `__TAURI_INTERNALS__` em `vite preview` (sem CSP do WebView2, sem `tauri-plugin-dialog` nativo e sem chamadas HTTP reais). A nova suíte `src-tauri/tests/native_integration.rs` fecha a lacuna de SQLite real, migrações, contratos Serde, concorrência WAL e Stockfish real, mas permanecem como verificação manual antes de distribuição pública:

- Inicialização da janela WebView2 nativa do `chessforge.exe` compilado, CSP real, diálogo nativo de seleção do Stockfish, área de transferência e exportação em disco.
- Instalação e desinstalação do instalador `ChessForge_0.4.1_x64-setup.exe` em máquina Windows limpa.
- Sincronização ao vivo contra APIs públicas reais do Chess.com e do Lichess (dependente de rede externa e sujeita a rate limit).

## Auditoria de dependências e empacotamento

```powershell
npm audit --audit-level=low
cargo install cargo-audit --locked --version 0.23.0
cargo audit --file src-tauri/Cargo.lock
pwsh -NoProfile -File scripts/prepare-nsis-tools.ps1
npm run tauri -- build --bundles nsis
```

- `npm audit --audit-level=low`: **0 vulnerabilidades**.
- `cargo audit --file src-tauri/Cargo.lock`: **0 vulnerabilidades** e **0 crates yanked** (após atualização `sha2 0.11.2 → 0.11.3`), mantendo apenas 3 avisos informativos fora do alvo Windows x64 (`chrono`, `proc-macro-error` e `glib`). [chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543) · [proc-macro-error](https://rustsec.org/advisories/RUSTSEC-2024-0370) · [glib](https://rustsec.org/advisories/RUSTSEC-2024-0429)
