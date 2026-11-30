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

## Camadas de teste automatizado

- **Vitest (19 testes em 4 arquivos — `src/domain/*.test.ts`):** cobre regras de xadrez, roque, en passant, promoção, mate, empate, `SetUp "1"`, scanner PGN para variantes e NAGs, reconstrução de histórico, sinais/limites/`mate 0`, curva logística da barra de avaliação, cálculo de material/capturas, fixtures representativas Chess.com/Lichess/PGN presencial composto (`40/5400+30:1800+30`), preservação de controles desconhecidos e parser streaming PGN (bytes UTF-8, whitespace final, CR-only, stubs e aspas abertas).
- **Playwright (9 fluxos no Microsoft Edge sobre `vite preview` — `tests/*.spec.ts`):** testa o bundle de produção e os Web Workers compilados reais (simulando a ponte `__TAURI_INTERNALS__`). Cobre tabuleiro, promoção, bloqueio de atalhos no modal de promoção, salvamento de estudo, exportação, navegação, tema, cancelamento automático de engine, exploração temporária (inclusive clique em PV), *en passant*, catálogo com metadados/exclusão, visão geral, sincronização online + cancelamento e fluxo completo de criação de perfil local, vínculo de múltiplas contas (Chess.com e Lichess), histórico de sincronizações e retomada após HTTP 429.
- **Rust unitários (23 testes + 1 `stockfish_smoke` em `src-tauri/src/`):** cobre normalização explícita Chess.com/Lichess/OTB simples e composta, extração de `[%clk]`/datas/aberturas/términos, migrações v1→v6, revalidação de banco substituído, persistência de sessão e `sync_on_startup`, deduplicação local/remota, buscas, `MultiPvTracker`, `PositionHistory`, `Retry-After`, isolamento de NDJSON inválido, janelas incremental/reconciliação/retomada e persistência de `sync_runs`/`sync_rejected_games`.
- **Rust integração nativa real (9 testes + 1 teste integrado com Stockfish em `src-tauri/tests/`):**
  - [`native_integration.rs`](src-tauri/tests/native_integration.rs) (5 testes + 1 Stockfish): contratos JSON camelCase TS ↔ Rust, caminho com acentos, validações defensivas IPC, revanches no mesmo dia com lances idênticos, tombstones + reimportação manual PGN, migração v3 multi-tag → v6 e concorrência multi-thread SQLite WAL.
  - [`personal_history_sync.rs`](src-tauri/tests/personal_history_sync.rs) (4 testes): perfis locais + múltiplas contas Chess.com/Lichess + detecção automática de cor + fixtures Clássica/Rápida/Blitz/OTB composto/desconhecido + filtros combináveis + reconciliação ao desvincular/revincular contas; arquivo mensal grande (95 partidas) + paginação keyset estável em todas as 4 ordenações sem pulos/duplicatas; ciclo completo de partida rejeitada com nova tentativa e restauração imediata de tombstone; migração não destrutiva v5→v6 com backfill de relógios/modalidade, `sync_on_startup` e preservação de `resume_cursor` após erro HTTP 429.

### Validação com Stockfish oficial real

```powershell
$env:CHESSFORGE_TEST_STOCKFISH = 'C:\caminho\stockfish.exe'
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored
```

## Limites de verificação em ambiente real

Os testes Playwright simulam `__TAURI_INTERNALS__` em `vite preview` (sem CSP do WebView2, sem diálogo nativo e sem rede pública). As suítes `src-tauri/tests/` exercitam SQLite real, migrações, contratos Serde, perfis/contas, normalização, paginação, tombstones, rejeitadas, WAL concorrente e Stockfish real, permanecendo como validação manual de distribuição:

- Execução da janela nativa WebView2 do `chessforge.exe` e instalação/desinstalação de `ChessForge_0.4.1_x64-setup.exe` em máquina Windows limpa.
- Sincronização ao vivo contra APIs públicas reais do Chess.com e do Lichess (dependente de rede externa e sujeita a rate limit real).

## Auditoria de dependências e empacotamento

```powershell
npm audit --audit-level=low
cargo install cargo-audit --locked --version 0.23.0
cargo audit --file src-tauri/Cargo.lock
pwsh -NoProfile -File scripts/prepare-nsis-tools.ps1
npm run tauri -- build --bundles nsis
```

- `npm audit --audit-level=low`: **0 vulnerabilidades**.
- `cargo audit --file src-tauri/Cargo.lock`: **0 vulnerabilidades** e **0 crates yanked** (mantendo os 3 avisos informativos fora do alvo Windows x64: `chrono`, `proc-macro-error` e `glib`).
