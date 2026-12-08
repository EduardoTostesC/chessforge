# Pipeline de Processamento de Livros — ChessForge (`BOOK_PIPELINE.md`)

Documentação técnica e operacional do **ChessForge Book Content Processor** (Complemento `16-B.1`), infraestrutura local-first, incremental e controlada por contexto para inventariar, extrair seletivamente, validar e transformar posições de documentos enxadrísticos sem estourar a janela de contexto e sem violar direitos autorais ou licenças de software.

---

## 1. Avaliação Arquitetural de Bibliotecas e Licenças (`0 GPL / 0 AGPL`)

Em conformidade com a política de governança do ChessForge ([THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)), todas as bibliotecas candidatas foram auditadas quanto à compatibilidade jurídica antes da instalação:

| Capacidade | Biblioteca Avaliada | Licença SPDX | Decisão Técnica |
| --- | --- | --- | --- |
| **Renderização de páginas PDF + texto posicionado** | `PyMuPDF` (`fitz` / MuPDF) | `AGPL-3.0-only` | **Descartada** — copyleft viral incompatível com a política `0 GPL/AGPL` do projeto. |
| **Renderização C++ de alta velocidade e extração textual** | `pypdfium2` (`5.15.2`, Google PDFium) | `Apache-2.0 OR BSD-3-Clause` | **Adotada** — renderiza páginas seletivamente em matrizes `PIL`/`numpy` e extrai texto sem restrições copyleft. |
| **Inspeção estrutural PDF, metadados, `/PageLabels`, decodificação tipográfica e anti-DRM** | `pypdf` (`7.2.0`) | `BSD-3-Clause` | **Adotada** — leitura leve de cabeçalhos, contagem de páginas, rótulos impressos, decodificação determinística de diagramas em fontes enxadrísticas Merida/Chessole (`font_glyph_decode`) e detecção estrita de `/Encrypt`. |
| **Visão computacional, correção de rotação (deskew) e grades 8×8** | `opencv-python-headless` (`5.1.0.95`) + `numpy` + `Pillow` | `Apache-2.0` / `BSD-3-Clause` / `MIT-CMU` | **Adotada** — transformada de Hough (`HoughLinesP` + `warpAffine`) e detecção de regularidade 8×8 de tabuleiros. |
| **OCR localizado offline (legendas e páginas escaneadas)** | `rapidocr-onnxruntime` (`1.4.4`) + `onnxruntime` | `Apache-2.0` + `MIT` | **Adotada** — executa OCR 100% local apenas em recortes de legendas ou páginas sem camada de texto. |
| **Regras FIDE, SAN/UCI, Descritiva EN/PT, PGN e FEN** | `python-chess` | `GPL-3.0-or-later` | **Descartada** — copyleft GPLv3 incompatível. |
| **Motor enxadrístico e normalizador do pipeline** | [`tools/book_pipeline/chess_rules.py`](tools/book_pipeline/chess_rules.py) + `cozy-chess` (Rust) + `chess.js` (TS) | Autoral + `MIT` + `BSD-2-Clause` | **Adotada** — validação legal FIDE completa (roque, *en passant*, promoção, xeques, ambiguidade e FEN parcial) integrada ao ecossistema existente. |
| **Análise computacional de posições** | `Stockfish 19` oficial ([`stockfish_uci.py`](tools/book_pipeline/stockfish_uci.py)) | `GPLv3` *(processo externo isolado)* | **Adotada via fronteira UCI (`stdin`/`stdout`)** — executável externo isolado sem vinculação estática ou dinâmica. |

---

## 2. Organização de Diretórios (Git vs. Pasta Privada)

### No repositório Git (somente código, esquemas, testes sintéticos e documentação)
- [`tools/book_pipeline/`](tools/book_pipeline/) — Pacote modular Python (`paths.py`, `inventory.py`, `chess_rules.py`, `pdf_pages.py`, `stockfish_uci.py`, `batch_processor.py`, `study_exporter.py`, `cli.py`).
- [`tools/book_pipeline/tests/`](tools/book_pipeline/tests/) — Fábrica de PDFs sintéticos/autorais e suíte `pytest` completa.
- [`schemas/books/`](schemas/books/) — Contratos JSON Schema Draft 2020-12:
  - [`book-inventory.schema.json`](schemas/books/book-inventory.schema.json)
  - [`extracted-position.schema.json`](schemas/books/extracted-position.schema.json)
  - [`batch-checkpoint.schema.json`](schemas/books/batch-checkpoint.schema.json)
  - [`cf-book-pack-v1.schema.json`](schemas/books/cf-book-pack-v1.schema.json)
- [`docs/books/`](docs/books/) — Guias operacionais de revisão humana e curadoria incremental.

### Na pasta privada local (`C:\ChessForge-Private\Books` — 100% fora do Git)
Todos os PDFs pessoais, extrações intermediárias, checkpoints e relatórios permanecem exclusivamente fora do controle de versão:
```text
C:\ChessForge-Private\Books\
├── <arquivos_privados>.pdf
└── _pipeline\
    ├── manifests\
    │   ├── inventory_manifest.json
    │   ├── active_selection.json
    │   └── coverage_manifest.json
    ├── checkpoints\
    │   └── <docId>.checkpoint.json
    ├── intermediate\
    │   └── <docId>\
    │       ├── page_0001.json ... page_NNNN.json
    │       ├── positions.json
    │       ├── games.json
    │       ├── semantic_landmarks.json
    │       └── study_references.json
    ├── review_queue\
    │   └── <docId>_review_queue.json
    ├── reports\
    │   ├── inventory_summary.md
    │   ├── <docId>_coverage.json
    │   └── <docId>_coverage.md
    └── exports\
        └── cf-book-pack-<slug>-v1.json
```

---

## 3. Regras de Controle de Contexto, Validação e Direitos Autorais

1. **Um único livro por tarefa semântica:** `select-book` fixa um único `docId` ativo por vez.
2. **Lotes estritamente limitados (`<= 10` páginas) com redução adaptativa automática:**
   - Tentativas de configurar lotes acima de 10 páginas são recusadas (`ValueError`).
   - Quando um lote apresenta alta densidade de diagramas (`>= 1,0`–`2,0` diagramas/página) ou variantes (`>= 8`–`16` ramos), `recommendedNextBatchSize` reduz automaticamente o próximo lote para `5` ou `3` páginas.
3. **Zero releitura desnecessária e retomada atômica:** cada página concluída é gravada individualmente em `intermediate/<docId>/page_NNNN.json` e registrada no checkpoint; o comando `resume` retoma exatamente da próxima página pendente.
4. **Proibição de inventar dados enxadrísticos:**
   - Posições com FEN de 1 campo sem turno explícito na fonte recebem `fen = null`, `sideToMove = "unknown"` e `validationStatus = "needs_human_review"`.
   - Diagramas visuais 8×8 detectados por OpenCV sem FEN/PGN determinístico associado não têm peças inventadas: são registrados com `bboxNorm`, rotação corrigida e legenda OCR diretamente na fila `review_queue`.
   - Notações descritivas ambíguas (ex.: `R-Q1` quando duas torres podem alcançar `d1`) levantam `AmbiguousMoveError` e são encaminhadas para revisão humana.
5. **Proteção rigorosa de direitos autorais e anti-DRM:**
   - PDFs criptografados (`/Encrypt`) são marcados como `encrypted_drm_blocked` no inventário e jamais têm restrições contornadas.
   - Documentos com `defaultPermission = "private_local_only"` bloqueiam (`PermissionError`) exportações no modo `authorized_source`. Para obras pessoais, o pipeline permite apenas **referências locais de Leitura Acompanhada (`--target companion-refs`)** ou **atividades 100% originais (`--mode original_activities`)** construídas sobre posições validadas sem copiar texto comercial.

---

## 4. Comandos Reais da CLI (`python -m tools.book_pipeline`)

No Windows PowerShell 5.1, utilize o ambiente Python dedicado em `%LOCALAPPDATA%\ChessForgeDev\book-pipeline-venv`:

```powershell
$Py = "$env:LOCALAPPDATA\ChessForgeDev\book-pipeline-venv\Scripts\python.exe"
$env:CHESSFORGE_TEST_STOCKFISH = "$env:LOCALAPPDATA\ChessForgeDev\stockfish\stockfish-windows-x86-64-universal.exe"
```

### 4.1 Inventariar documentos privados
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" inventory
```

### 4.2 Selecionar um único livro para a tarefa atual
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" select-book <docId> --max-batch 10
```

### 4.3 Selecionar escopo de páginas
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" select-pages "1-20"
```

### 4.4 Processar um lote incremental (`<= 10` páginas)
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" process-batch --batch-size 8 --with-stockfish --depth 10
```

### 4.5 Consultar progresso e próximo lote adaptativo
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" status
```

### 4.6 Retomar processamento interrompido (sem reler páginas prontas)
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" resume --with-stockfish
```

### 4.7 Revalidar posições extraídas e fila de revisão
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" validate-positions --with-stockfish --depth 12
```

### 4.8 Exportar referências locais (Modo 1) ou pacote autorizado/original (`cf-book-pack-v1`)
```powershell
# Referências locais para Leitura Acompanhada (PDF privado permanece local)
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" export-authorized --target companion-refs

# Pacote cf-book-pack-v1 com atividades 100% originais sobre posições verificadas
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" export-authorized --target pack --mode original_activities --title "Caderno Estrategico Autoral" --category "Estratégia"
```

### 4.9 Importar pacote validado diretamente no SQLite `v18` do aplicativo
```powershell
& $Py -m tools.book_pipeline import-app "C:\ChessForge-Private\Books\_pipeline\exports\<pacote>.json" --sqlite-db "$env:LOCALAPPDATA\app.chessforge.desktop\chessforge.sqlite3"
```

### 4.10 Gerar relatórios executivos de cobertura (JSON + Markdown)
```powershell
& $Py -m tools.book_pipeline --books-dir "C:\ChessForge-Private\Books" report
```

---

## 5. Verificação Automatizada da Infraestrutura

```powershell
$Py = "$env:LOCALAPPDATA\ChessForgeDev\book-pipeline-venv\Scripts\python.exe"
$env:CHESSFORGE_TEST_STOCKFISH = "$env:LOCALAPPDATA\ChessForgeDev\stockfish\stockfish-windows-x86-64-universal.exe"
& $Py -m ruff check tools/book_pipeline
& $Py -m pytest tools/book_pipeline/tests -v
```
