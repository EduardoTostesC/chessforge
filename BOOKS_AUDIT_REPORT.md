# Relatório de Auditoria de Livros — ChessForge (`BOOKS_AUDIT_REPORT.md`)

**Data da auditoria:** `2026-12-08` · **Versão:** `1.0.0-rc.2`  
**Escopo:** Auditoria jurídica, técnica e enxadrística do acervo interativo distribuído (`SQLite v18`) e dos exemplares privados referenciados para curadoria local (`C:\ChessForge-Private\Books`).

---

## 1. Acervo Interativo Distribuído no Aplicativo (`13` Livros Prontos Offline)

Todos os 13 livros embarcados na estante `Livros` do ChessForge (`src-tauri/src/books/seed.rs`) são **100% originais da Equipe Editorial ChessForge (`CC-BY-4.0`) ou de domínio público verificado**, validados em tempo de compilação e execução por `cozy-chess` e checksum `SHA-256` canônico:

| # | Book ID | Categoria | Origem / Licença | Validação | Pré-instalado |
| --- | --- | --- | --- | --- | --- |
| 1 | `book-fundamentos-vivos` | Fundamentos | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` + 20 unidades pedagógicas | Sim |
| 2 | `book-aberturas-estrategicas` | Aberturas | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 3 | `book-taticas-essenciais` | Táticas | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 4 | `book-combinacoes-classicas` | Combinações | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 5 | `book-meio-jogo-planos` | Meio-jogo | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 6 | `book-estrategia-estruturas` | Estratégia | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 7 | `book-ataque-ao-rei` | Ataque | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 8 | `book-defesa-resiliente` | Defesa | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 9 | `book-finais-torre-essenciais` | Finais | Original ChessForge (`CC-BY-4.0`) | `cozy-chess` | Sim |
| 10 | `book-partidas-mestres-comentadas` | Partidas de mestres | Original ChessForge + Library GM verificada | `cozy-chess` (zero duplicação PGN) | Opcional (1 clique) |
| 11 | `book-preparacao-competitiva-pack` | Preparação competitiva | Pacote demonstrativo original `cf-book-pack-v1` | `cozy-chess` + SHA-256 | Opcional (1 clique) |
| 12 | `book-fundamentos-reconhecimento-tatico` | Táticas | **Caderno Tático I** — Original ChessForge (`CC-BY-4.0`) | `cozy-chess` + Stockfish 19 prof. 16 + sonda 5 peças `KRBvKR` | **Sim (novo em `rc.2`)** |
| 13 | `book-descobertos-duplos-garfos` | Táticas | **Caderno Tático II** — Original ChessForge (`CC-BY-4.0`) | `cozy-chess` + Stockfish 19 MultiPV prof. 18 | **Sim (novo em `rc.2`)** |

---

## 2. Auditoria de Direitos Autorais e Privacidade dos 15 Livros de Referência

Os 15 títulos comerciais/de referência listados pelo proprietário **não são redistribuídos** no GitHub, instalador Windows ou APK Android. A política rigorosa aplicada em `tools/book_pipeline/` e `src-tauri/src/books/` garante:
- **Zero PDFs comerciais no Git** (bloqueado por `.gitignore` + auditoria `git ls-files`).
- **Leitura acompanhada local (`private_local_only`)**: o usuário vincula seu exemplar privado no dispositivo apenas para navegação lado a lado com o tabuleiro interativo e notas pessoais.
- **Atividades públicas apenas 100% autorais (`CC-BY-4.0`)**: nenhuma tradução, comentário autoral protegido ou coleção proprietária de exercícios é copiada para distribuição pública.
- **Nenhuma posição inventada**: diagramas com lado a jogar ambíguo ou notação incompleta permanecem em `review_queue` (`needs_human_review`).

| Obra de Referência | Presença em `C:\ChessForge-Private\Books` | Status Jurídico | Status de Auditoria |
| --- | --- | --- | --- |
| *Xadrez Vitorioso — Táticas* (Seirawan & Silman, Artmed) | **Presente** (`212` págs., SHA-256 verificado) | Comercial protegido (`private_local_only`) | **Em progresso (`40/212` págs. físicas auditadas; `43` pos. validadas + `6` em `review_queue`)** |
| *Xadrez Vitorioso — Finais* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Xadrez Vitorioso — Combinações* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Xadrez Vitorioso — Aberturas* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Xadrez na Escola* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Minhas Melhores Partidas de Xadrez* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Meu Primeiro Livro de Xadrez* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Aprenda Xadrez com Garry Kasparov* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Xadrez Básico* (Orfeu D'Agostini) | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *The Woodpecker Method* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Chess Tactics from Scratch* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Logical Chess: Move by Move* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *Chess Structures* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *The 100 Endgames You Must Know Workbook* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |
| *The Art of Attack in Chess* | Não depositado no diretório privado | Comercial protegido (`private_local_only`) | Catalogado / aguardando depósito local pelo proprietário |

---

## 3. Verificações Técnicas Executadas

- **Decodificador tipográfico (`font_glyph_decode`):** reconstruiu `47/47` diagramas e testes das páginas físicas `21–40` de *Xadrez Vitorioso: Táticas* diretamente do fluxo PDF (`Merida` + `Chessole`), com `0` erros de sintaxe e `0` posições ilegais aceitas.
- **Fila de revisão humana (`review_queue`):** `6` registros retidos honestamente (`teste-6`, `teste-10`, `teste-12`, `teste-13`, `p36-seq1`, `p40-seq1`) por turno em 1ª pessoa/quebra de página ou sequência de abertura a confirmar.
- **Pacotes originais exportados e integrados:** `cf-book-pack-fundamentos-reconhecimento-tatico-v1` e `cf-book-pack-descobertos-duplos-garfos-v1` aprovados em `pytest` (`9/9`) e `cargo test --test interactive_books` (`7/7`).
