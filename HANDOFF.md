# Guia Compacto de Continuidade (`HANDOFF.md`)

Documento enxuto para recuperar 100% do contexto operacional do **ChessForge** em novas conversas sem desperdício de tokens. Detalhes completos em [PROJECT_STATE.md](PROJECT_STATE.md).

---

## 1. Identificação Técnica Atual (`2026-12-04`)

- **Workspace:** `c:\Users\Eduardo Tostes\Desktop\chessforge\chessforge`
- **Repositório:** `https://github.com/EduardoTostesC/chessforge`
- **Branches sincronizadas:** `main` (consolidada e publicada no GitHub) e `feat/chessforge-academy-platform` *(nota: `feat/persistent-uci-streaming` `a42554b` é protótipo antigo superado por `fefa8af` — manter preservada sem merge)*
- **Versão / Banco:** `1.0.0-rc.1` · **SQLite `v18`** (`001_initial.sql` … `018_interactive_books.sql`, WAL + FTS5)
- **Navegação (14 módulos em `pt-BR`):** `Visão geral`, `Táticas`, `Aberturas`, `Meio-jogo`, `Finais`, **`Livros`** (`books`), **`Biblioteca`** (`library`), `Campeonatos`, `Análise`, `Banco de partidas`, `Treinador pessoal`, `Revisões`, `Integrações`, `Configurações`

---

## 2. Onde Paramos e Próxima Etapa

- **Concluído e publicado:** Prompts `00` a `16` + **Complemento `16-A` (`ChessForge Interactive Books`, `SQLite v18`)** + consolidação documental/Git.
- **Não executado (interrompido no envio):** **Complemento `16-B`** (a tentativa anterior com 3 PDFs anexados excedeu o limite de tokens antes do processamento; não há resíduos parciais).
- **Próxima ação (`Complemento 16-B`):**
  1. Processar livros/documentos **um por vez** (jamais carregar múltiplos PDFs ou todo o repositório simultaneamente).
  2. Nunca comitar PDFs comerciais, bancos `.sqlite*`, `.cfbackup`, chaves ou textos protegidos sem autorização ([`.gitignore`](.gitignore) e [CONTENT_POLICY.md](CONTENT_POLICY.md) já protegem esses artefatos).
  3. Validar toda FEN/variante em duas camadas (`cozy-chess` + `chess.js`), manter as **5 camadas de atribuição** separadas e registrar metadados FEN omitidos em `missing_fen_fields_json` sem inventar dados.

---

## 3. Ambiente e Verificação Rápida (Windows PowerShell 5.1)

*(Atenção: PowerShell 5.1 — use `;` e `$LASTEXITCODE`, nunca `&&`.)*

```powershell
$env:PATH = "$env:LOCALAPPDATA\ChessForgeDev\node-v24.22.3-win-x64;$env:LOCALAPPDATA\ChessForgeDev\audit\bin;$env:PATH"
$env:CHESSFORGE_TEST_STOCKFISH = "$env:LOCALAPPDATA\ChessForgeDev\stockfish\stockfish-windows-x86-64-universal.exe"

npm.cmd run build
npm.cmd test
npm.cmd run test:e2e
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

**Baseline verificada (`2026-12-04`):** Build TS/Vite OK · Vitest `38/38` · Rust `131/131` + Stockfish 19 real `2/2` · Clippy `0` avisos · Playwright `29/29` · `0` vulnerabilidades · Instalador `ChessForge_1.0.0-rc.1_x64-setup.exe` compilado em `v18`.

---

## 4. Mapa Seletivo para Retomar `Interactive Books` & `Library`

- **Livros Interativos (`v18`):** [BOOKS_ARCHITECTURE.md](BOOKS_ARCHITECTURE.md) · [BOOK_CONTENT_FORMAT.md](BOOK_CONTENT_FORMAT.md) · [BOOK_IMPORT.md](BOOK_IMPORT.md) · `src-tauri/migrations/018_interactive_books.sql` · `src-tauri/src/books/{mod,schema,seed,evaluator,integration}.rs` · `src/components/InteractiveBooksView.tsx` · `src/domain/interactiveBooksPreview.ts`
- **Biblioteca & Conversor (`v17`):** [LIBRARY.md](LIBRARY.md) · [CONTENT_POLICY.md](CONTENT_POLICY.md) · `src-tauri/src/library/{mod,notation,private_pdf,editorial}.rs` · `src/domain/libraryNotation.ts`
