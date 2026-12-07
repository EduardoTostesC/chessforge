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

- **Concluído:** Prompts `00` a `16` + **Complemento `16-A` (`Interactive Books`, `v18`)** + **Complemento `16-B.1` (`Book Content Processor`, `tools/book_pipeline/`)**.
- **Estado do inventário real (`C:\ChessForge-Private\Books`):** varredura executada com `0` arquivos `.pdf` presentes no diretório no momento da criação (`inventory_manifest.json` pronto).
- **Próxima ação (`16-B.2+` — Curadoria Semântica Incremental):**
  1. Garantir que os PDFs estejam em `C:\ChessForge-Private\Books` e rodar `inventory`.
  2. Processar **somente 1 livro por tarefa semântica** (`select-book`), em lotes de **até 10 páginas** (`process-batch` / `resume`), lendo apenas resumos e nunca despejando textos integrais no contexto.
  3. Posições ambíguas permanecem em `_pipeline/review_queue/`; jamais inventar lances, turnos ou citações, e jamais comitar PDFs ou extrações privadas.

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

**Baseline verificada (`2026-12-07`):** `pytest` `7/7` · `ruff` `0` avisos · Build TS/Vite OK · Vitest `38/38` · Rust `131/131` + Stockfish 19 real `2/2` · Clippy `0` avisos · Playwright `29/29` · `0` vulnerabilidades.

---

## 4. Arquivos-Chave de `Book Pipeline` e `Interactive Books`

- **Pipeline (`16-B.1`):** [BOOK_PIPELINE.md](BOOK_PIPELINE.md) · `tools/book_pipeline/{inventory,chess_rules,pdf_pages,stockfish_uci,batch_processor,study_exporter,cli}.py` · `schemas/books/*.schema.json` · `docs/books/README.md`
- **Livros Interativos (`16-A`, `v18`):** [BOOKS_ARCHITECTURE.md](BOOKS_ARCHITECTURE.md) · [BOOK_CONTENT_FORMAT.md](BOOK_CONTENT_FORMAT.md) · `src-tauri/src/books/{mod,schema,seed,evaluator,integration}.rs` · `src/components/InteractiveBooksView.tsx`
