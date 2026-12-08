# Relatório de Testes e Verificações — ChessForge `1.0.0-rc.2`

**Data da execução:** `2026-12-08`  
**Ambiente de teste:** Windows x64 (`Node.js 24.22.3`, `Rust/Cargo` estável, `Microsoft Edge` via Playwright, `Stockfish 19` oficial, `Python 3.12` venv isolado)  
**Schema SQLite:** `v18` (`001_initial.sql` → `018_interactive_books.sql`, WAL + FTS5)

---

## 1. Resumo Executivo

| Camada / Verificação | Comando Executado | Resultado Real | Observações |
| --- | --- | --- | --- |
| **Auditoria npm** | `npm audit --audit-level=low` | **0 vulnerabilidades** | Aprovado |
| **Auditoria Cargo** | `cargo audit --file src-tauri/Cargo.lock` | **0 vulnerabilidades** | `serde_json` atualizado `1.0.154 → 1.0.157` (`RUSTSEC-2026-0649` e `0650` corrigidos) e `pin-project-lite` `0.2.18 → 0.2.19`. 3 avisos informativos transitivos permitidos (`chrono`, `proc-macro-error`, `glib`), sem CVEs exploráveis. |
| **SBOM CycloneDX 1.5** | `node scripts/generate-sbom.mjs` | **659 componentes / 0 GPL/AGPL em runtime** | 524 crates Rust + 135 pacotes npm gravados em [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json). Stockfish 19 distribuído como sidecar isolado GPLv3 com avisos em `licenses/stockfish/`. |
| **Build TypeScript + Vite** | `npm run build` (`tsc --noEmit && vite build`) | **Aprovado (`0` erros)** | 2.211 módulos compilados + 2 Web Workers (`pgn-import`, `remote-validation`). |
| **Testes Unitários Frontend (Vitest)** | `npm test` | **38 / 38 aprovados (10 arquivos)** | Validação FEN/PGN (`chess.js`), métricas `cf-eval-v1`, stream PGN, 37 famílias de aberturas, 40 módulos de finais, 28 conceitos estratégicos, 12 GMs/14 livros da biblioteca, 11 categorias / 20 unidades de livros interativos e throttle térmico mobile. |
| **Testes E2E Multi-Viewport (Playwright)** | `npm run test:e2e` | **29 / 29 aprovados** | Cobre todos os 14 módulos em Desktop (`1440×900`), Android retrato (`390×844`) e paisagem (`844×390`), temas Escuro/Claro, Pointer Events, acessibilidade (0 botões sem nome), `0px` overflow horizontal, modo offline e zero erros de console/página. |
| **Formatação e Lint Rust** | `cargo fmt --check` + `cargo clippy --locked --all-targets -- -D warnings` | **Aprovado (`0` avisos)** | Verificado com `--locked`. |
| **Testes Rust Nativos (Unitários + Integração)** | `cargo test --locked` | **134 / 134 aprovados** (`58` unitários + `76` integração) | Inclui autodescoberta do Stockfish 19 embarcado (`bundled_stockfish_auto_discovery_populates_settings_without_manual_config`), pré-instalação dos 13 livros interativos, backup criptografado Argon2id + XChaCha20-Poly1305, migração legada `v1 → v18`, isolamento de adversários e Syzygy. |
| **Integração Real com Stockfish 19** | `cargo test --locked --test native_integration -- --ignored` e `--test analysis_subsystem -- --ignored` | **2 / 2 aprovados** | Sessão UCI persistente real contra `stockfish-windows-x86-64-universal.exe` (análise MultiPV, revisão completa e cache SHA-256). |
| **Lint e Testes Python (Book Pipeline)** | `ruff check tools/book_pipeline` + `pytest tools/book_pipeline/tests -q` | **`0` avisos / 9 / 9 aprovados** | Inclui OpenCV deskew + grade 8×8, decodificação tipográfica `font_glyph_decode` (Merida/Chessole), anti-DRM `/Encrypt`, deduplicação SHA-256, retomada `resume`, Stockfish 19 real e importação SQLite `v18`. |

---

## 2. Defeitos Detectados e Corrigidos Durante a Auditoria `1.0.0-rc.2`

1. **Vulnerabilidades recém-divulgadas em `serde_json 1.0.154` (`RUSTSEC-2026-0649` / `RUSTSEC-2026-0650`) e crate *yanked* `pin-project-lite 0.2.18`:**
   - **Ação:** Atualizados `serde_json → 1.0.157` e `pin-project-lite → 0.2.19` em `src-tauri/Cargo.lock`, com SBOM regenerado e `cargo audit` zerado.
2. **Degradação graciosa em `OverviewView.tsx` (`tests/catalog.spec.ts`):**
   - **Problema:** Quando `load_dashboard_snapshot` não estava presente no mock IPC de testes antigos, o `Promise.all` falhava e impedia a exibição de `Partidas recentes no banco`.
   - **Correção:** `desktop.loadDashboardSnapshot().catch(() => null)` em `src/components/OverviewView.tsx`. Revalidado com **`29/29`** no Playwright.
3. **Contagem de livros embutidos em `books::tests::all_11_categories_and_all_20_unit_types_are_legally_valid_via_cozy_chess`:**
   - **Problema:** O teste unitário esperava exatamente `11` livros antes da pré-instalação dos dois cadernos táticos originais (`Caderno Tático I` e `Caderno Tático II`).
   - **Correção:** Atualizado para `13` livros embutidos mantendo a verificação obrigatória das 11 categorias e dos 20 tipos pedagógicos via `cozy-chess`.

---

## 3. Benchmarks de Desempenho de Referência (`--release`, SQLite WAL + FTS5)

Medições reais registradas na suíte `src-tauri/tests/release_audit_benchmarks.rs` (perfil `--release`, ver detalhes completos em [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md)):

| Volume de Banco | Posições Indexadas | Importação PGN | Busca FTS5 | Busca Posição Exata (`pos_hash`) | Estrutura de Peões (`pawn_hash`) |
| --- | --- | --- | --- | --- | --- |
| `100` partidas | `1.700` | `~4.600+ g/s` | `< 1 ms` | `< 2 ms` | `< 2 ms` |
| `1.000` partidas | `17.000` | `~4.600+ g/s` | `~1 ms` | `~4 ms` | `~4 ms` |
| `10.000` partidas | `170.000` | `4.621,1 g/s` | `2,41 ms` | `24,92 ms` | `< 25 ms` |

---

## 4. O Que Foi Testado vs. O Que Requer Teste Real em Hardware do Proprietário

### Validado automaticamente neste ambiente
- Compilação, segurança (`npm audit`, `cargo audit`, SBOM), domínio enxadrístico (`chess.js` + `cozy-chess` + `chess_rules.py`), persistência SQLite `v1 → v18`, backup `.cfbackup` criptografado, Stockfish 19 UCI real no Windows x64, 14 telas no desktop (`1440×900`) e em viewport mobile (`390×844` / `844×390`) e pipeline Python de livros.
- Empacotamento Windows x64 (instalador NSIS + pacote portátil ZIP com Stockfish 19 embarcado) e Android `arm64-v8a` (APK com `libchessforge.so` + `libstockfish.so` verificados no arquivo ZIP do APK).

### Pendente de validação presencial pelo proprietário (ver [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md))
- **Smartphone Android `arm64-v8a` físico:** nenhum emulador ou aparelho estava conectado via `adb devices` neste ambiente. É obrigatória a validação manual de instalação do APK, abertura em tela real, persistência SQLite entre reinícios, execução real do `libstockfish.so` embarcado sob SELinux/W^X, rotação física, SAF/Share de backup `.cfbackup`, sincronização Chess.com/Lichess ao vivo e temperatura/bateria.
- **Instalação NSIS em máquina Windows limpa:** instalação do `.exe` em máquina sem ferramentas de desenvolvimento instaladas, verificando SmartScreen (binário ainda sem assinatura Authenticode), inicialização do WebView2 e autodescoberta imediata do Stockfish 19 embarcado.
