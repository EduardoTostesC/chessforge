# Relatório de Cobertura de Livros — ChessForge (`BOOKS_COVERAGE_REPORT.md`)

**Data de referência:** `2026-12-08` · **Fonte privada auditada:** `C:\ChessForge-Private\Books\_pipeline\manifests\coverage_manifest.json` (mantido fora do Git).

## 1. Resumo Consolidado da Cobertura Curatorial

| Indicador | Valor real verificado |
| --- | --- |
| **Livros interativos prontos no aplicativo (`v18`)** | **13** (`11` pré-instalados + `2` instaláveis em 1 clique offline) |
| **Pacotes `cf-book-pack-v1` gerados a partir do Book Pipeline** | **2** (`Caderno Tático I` e `Caderno Tático II`, `12` posições + `12` exercícios 100% originais) |
| **Livros privados depositados em `C:\ChessForge-Private\Books`** | **1** de `15` referenciados (*Xadrez Vitorioso: Táticas*) |
| **Páginas físicas processadas (*Xadrez Vitorioso: Táticas*)** | **40 / 212** (`18,87%`) |
| **Marcos de leitura acompanhada Modo 1 (`private_local_only`)** | **79** (`30` marcos estruturais + `49` referências de posições/diagramas) |
| **Posições reconstruídas na pasta privada** | **49** (`43` validadas `partial_metadata` + Stockfish 19; `6` em `review_queue`) |

## 2. Cobertura Detalhada — *Xadrez Vitorioso: Táticas*

| Intervalo Físico | Páginas Impressas | Escopo Temático | Diagramas / Testes | Posições Validadas (Privado) | Itens `review_queue` | Pacote Original Derivado (Público) |
| --- | --- | --- | --- | --- | --- | --- |
| `1–20` | `0–19` | Pré-textuais, Sumário, Introdução (4 elementos), Parte 1, Cap. 1 (*Definições*, Lasker/Botvinnik, Averbakh, 4 sinais de Silman) e abertura do Cap. 2 | `0` diagramas | `0` | `0` | [cf-book-pack-fundamentos-reconhecimento-tatico-v1.json](docs/books/packs/cf-book-pack-fundamentos-reconhecimento-tatico-v1.json) (`6` pos. + `6` ex.) |
| `21–40` | `20–39` | Cap. 2 completo (*Ataques descobertos*, *Xeques descobertos*, *Xeques duplos*, *Garfos* de todas as peças, *Garfos como combinações*, *Ataques duplos de peão*) + abertura Cap. 3 (*Cravada*) | `47` (`Diagramas 1–28`, `Testes 1–19`) + `2` seqs. abertura | `43` (`partial_metadata` + Stockfish 19) | `6` (`teste-6`, `teste-10`, `teste-12`, `teste-13`, `p36-seq1`, `p40-seq1`) | [cf-book-pack-descobertos-duplos-garfos-v1.json](docs/books/packs/cf-book-pack-descobertos-duplos-garfos-v1.json) (`6` pos. + `6` ex.) |
| `41–212` | `40–211` | Cap. 3 (*A cravada*, a partir do *Diagrama 29* na pág. física `41`) até Parte 3 (*Testes/Soluções*), Glossário e Índice | Pendente | Pendente | Pendente | Próximo intervalo recomendado: **`41–50`** |

## 3. Como Expandir a Cobertura nas Próximas Sessões

1. Deposite novos exemplares pessoais em `C:\ChessForge-Private\Books` e execute `inventory` via `tools/book_pipeline`.
2. Para continuar *Xadrez Vitorioso: Táticas*, processe o próximo lote `41–50` (`select-pages "1-50"` + `process-batch`), mantendo a regra de **1 livro por tarefa semântica** e **lotes de até 10 páginas** com redução adaptativa automática.
3. A ausência de processamento integral dos 15 livros privados **não bloqueia** o uso imediato do ChessForge, pois todos os 14 módulos e os 13 livros interativos iniciais já funcionam integralmente offline.
