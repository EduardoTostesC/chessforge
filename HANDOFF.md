# Guia Compacto de Continuidade (`HANDOFF.md`)

Documento enxuto para recuperar 100% do contexto operacional do **ChessForge** em novas conversas sem desperdício de tokens. Detalhes completos em [PROJECT_STATE.md](PROJECT_STATE.md) e [BOOK_PIPELINE.md](BOOK_PIPELINE.md).

---

## 1. Identificação Técnica Atual (`2026-12-07`)

- **Workspace:** `c:\Users\Eduardo Tostes\Desktop\chessforge\chessforge`
- **Repositório:** `https://github.com/EduardoTostesC/chessforge` (branch `main` sincronizada)
- **Versão / Banco:** `1.0.0-rc.1` · **SQLite `v18`** (`001_initial.sql` … `018_interactive_books.sql`, WAL + FTS5, 14 módulos em `pt-BR`)
- **Pasta privada de livros (fora do Git):** `C:\ChessForge-Private\Books` (com `_pipeline/{manifests,checkpoints,intermediate,review_queue,reports,exports}` já inicializada)

---

## 2. Onde Paramos e Próxima Etapa

- **Concluído:** Prompts `00` a `16` + **Complemento `16-A` (`Interactive Books`, `v18`)** + **Complemento `16-B.1` (`Book Content Processor`, `tools/book_pipeline/`)** + **1º intervalo de *Xadrez Vitorioso: Táticas* (`páginas físicas 1–20` / `impressas 0–19`)**.
- **Estado da curadoria privada (`C:\ChessForge-Private\Books`):**
  - *Xadrez Vitorioso: Táticas* (`212` páginas físicas): intervalo `1–20` concluído em 2 lotes (`1–10`, `11–20`, cobertura `20/212 = 9,43%`), `0` diagramas impressos nesse trecho, `10` marcos privados de leitura acompanhada (`study_references.json`), `coverage_manifest.json` atualizado e pacote interativo 100% original publicado em `docs/books/packs/cf-book-pack-fundamentos-reconhecimento-tatico-v1.json` (6 posições + 6 exercícios validados com `cozy-chess`, Stockfish 19 e sonda 5 peças `KRBvKR`).
- **Próxima ação recomendada:**
  1. Processar o próximo lote adaptativo de *Xadrez Vitorioso: Táticas*: **páginas físicas `21 a 28`** (impressas `20 a 27`, lote reduzido a 8 páginas por concentrar Diagramas 1–11 e Testes 1–8 do Cap. 2).
  2. Manter **1 livro por tarefa semântica**, lotes `<= 10` páginas, revisão humana para diagramas ambíguos (`review_queue`) e zero arquivos privados/PDFs no Git.

---

## 3. Ambientes e Comandos Essenciais (Windows PowerShell 5.1)

*(PowerShell 5.1 — use `;` e `$LASTEXITCODE`, nunca `&&`.)*

```powershell
# Frontend, Rust e Stockfish
$env:PATH = "$env:LOCALAPPDATA\ChessForgeDev\node-v24.22.3-win-x64;$env:LOCALAPPDATA\ChessForgeDev\audit\bin;$env:PATH"
$env:CHESSFORGE_TEST_STOCKFISH = "$env:LOCALAPPDATA\ChessForgeDev\stockfish\stockfish-windows-x86-64-universal.exe"

# Book Content Processor (Python 3.12 venv isolado — 0 GPL/AGPL)
$Py = "$env:LOCALAPPDATA\ChessForgeDev\book-pipeline-venv\Scripts\python.exe"
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" inventory
& $Py -m ruff check tools/book_pipeline
& $Py -m pytest tools/book_pipeline/tests -v
```

**Baseline verificada (`2026-12-07`):** `pytest` `8/8` · `ruff` `0` avisos · Build TS/Vite OK · Vitest `38/38` · Rust `132/132` + Stockfish 19 real `2/2` · Clippy `0` avisos · Playwright `29/29` · `0` vulnerabilidades.

---

## 4. Arquivos-Chave de `Book Pipeline` e `Interactive Books`

- **Pipeline (`16-B.1`):** [BOOK_PIPELINE.md](BOOK_PIPELINE.md) · `tools/book_pipeline/{inventory,chess_rules,pdf_pages,stockfish_uci,batch_processor,study_exporter,cli}.py` · `schemas/books/*.schema.json` · `docs/books/README.md`
- **Livros Interativos (`16-A`, `v18`):** [BOOKS_ARCHITECTURE.md](BOOKS_ARCHITECTURE.md) · [BOOK_CONTENT_FORMAT.md](BOOK_CONTENT_FORMAT.md) · `src-tauri/src/books/{mod,schema,seed,evaluator,integration}.rs` · `src/components/InteractiveBooksView.tsx`
