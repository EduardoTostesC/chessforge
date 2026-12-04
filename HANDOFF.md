# Guia Rápido de Continuidade (`HANDOFF.md`)

Resumo compacto para retomar o desenvolvimento do **ChessForge** em novas sessões sem estourar a janela de contexto.

---

## 1. Identificação Rápida

- **Workspace:** `c:\Users\Eduardo Tostes\Desktop\chessforge\chessforge`
- **Repositório:** `https://github.com/EduardoTostesC/chessforge`
- **Branch atual:** `feat/chessforge-academy-platform`
- **Versão / Schema SQLite:** `1.0.0-rc.1` · **SQLite `v18`** (`001_initial.sql` … `018_interactive_books.sql`)
- **Módulos de navegação (14 abas):** `Visão geral`, `Táticas`, `Aberturas`, `Meio-jogo`, `Finais`, **`Livros`** (`books`, independente), **`Biblioteca`** (`library`), `Campeonatos`, `Análise`, `Banco de partidas`, `Treinador pessoal`, `Revisões`, `Integrações`, `Configurações`.

---

## 2. Ambiente Local (Windows PowerShell 5.1)

Sempre configure o `PATH` das ferramentas portáteis locais antes de rodar `npm`, `npx`, `cargo-audit` ou testes com Stockfish real:

```powershell
$env:PATH = "$env:LOCALAPPDATA\ChessForgeDev\node-v24.22.3-win-x64;$env:LOCALAPPDATA\ChessForgeDev\audit\bin;$env:PATH"
$env:CHESSFORGE_TEST_STOCKFISH = "$env:LOCALAPPDATA\ChessForgeDev\stockfish\stockfish-windows-x86-64-universal.exe"
```

*(Lembrete: PowerShell 5.1 — use `;` + `$LASTEXITCODE`, nunca `&&`.)*

### Bateria padrão de verificação
```powershell
npm.cmd run build
npm.cmd test
npm.cmd run test:e2e
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

**Status atual verificado (`2026-12-03`):** Build TS/Vite OK · Vitest `38/38` · Rust `131/131` (58 unit + 73 int) · Clippy `0` avisos · Playwright `29/29` · `0` vulnerabilidades.

---

## 3. Progresso Recente e Próximos Passos

- **Concluído:** Prompts `00` a `16` + **Complemento `16-A: ChessForge Interactive Books`** (SQLite `v18`, 17 tabelas, 11 categorias, 4 modos independentes, 20 tipos de unidades pedagógicas, 5 camadas de atribuição, pacotes `cf-book-pack-v1`, transporte em `.cfbackup` e integração com partidas do jogador).
- **Regras permanentes para próximas etapas (ex.: Complemento 16-B+):**
  1. **Não carregue múltiplos PDFs nem todos os arquivos do projeto simultaneamente** no contexto — faça leitura seletiva e processamento incremental (1 livro/documento por vez).
  2. Nunca invente citações autorais nem metadados FEN ausentes (direitos de roque, *en passant*, número de lances ou histórico de repetição).
  3. Valide toda posição e variante em duas camadas (`cozy-chess` + `chess.js`) e mantenha `PROJECT_STATE.md` e `HANDOFF.md` atualizados ao final de cada entrega.

---

## 4. Arquivos-Chave de `Interactive Books` (`v18`)

- **Documentação:** [BOOKS_ARCHITECTURE.md](BOOKS_ARCHITECTURE.md) · [INTERACTIVE_BOOKS.md](INTERACTIVE_BOOKS.md) · [BOOK_CONTENT_FORMAT.md](BOOK_CONTENT_FORMAT.md) · [BOOK_IMPORT.md](BOOK_IMPORT.md) · [PLATFORM_PARITY.md](PLATFORM_PARITY.md)
- **Backend Rust:** `src-tauri/migrations/018_interactive_books.sql` · `src-tauri/src/books/{mod,schema,seed,evaluator,integration}.rs` · `src-tauri/tests/interactive_books.rs`
- **Frontend TS/React:** `src/components/InteractiveBooksView.tsx` · `src/domain/interactiveBooksPreview.ts` · `src/domain/interactiveBooks.test.ts` · `tests/interactive-books.spec.ts`
