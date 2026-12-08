# Documentação Operacional de Livros e Curadoria (`docs/books/`)

Este diretório reúne as diretrizes operacionais de processamento incremental, revisão humana de ambiguidades e integração com a aba **`Livros`** (`ChessForge Interactive Books`, SQLite `v18`).

## Índice de Referência

1. **Infraestrutura de Extração e CLI (`16-B.1`):** [../../BOOK_PIPELINE.md](../../BOOK_PIPELINE.md)
2. **Arquitetura da Aba `Livros` (`16-A`):** [../../BOOKS_ARCHITECTURE.md](../../BOOKS_ARCHITECTURE.md)
3. **Especificação do Pacote Portável `cf-book-pack-v1`:** [../../BOOK_CONTENT_FORMAT.md](../../BOOK_CONTENT_FORMAT.md)
4. **Fluxos de Importação no Aplicativo:** [../../BOOK_IMPORT.md](../../BOOK_IMPORT.md)
5. **Política de Direitos Autorais e 5 Camadas de Voz:** [../../CONTENT_POLICY.md](../../CONTENT_POLICY.md)
6. **Esquemas JSON Formais:** [../../schemas/books/](../../schemas/books/)
7. **Pacotes Interativos Autorais (`cf-book-pack-v1`, CC-BY-4.0):**
   - [packs/cf-book-pack-fundamentos-reconhecimento-tatico-v1.json](packs/cf-book-pack-fundamentos-reconhecimento-tatico-v1.json) — *Caderno Tático I: Definições, Sinais de Combinação e Ataque Duplo* (6 posições 100% originais `CF-TAC01-P01..P06` e 6 exercícios interativos `CF-TAC01-EX01..EX06` validados por `cozy-chess`, Stockfish 19 e sonda de final de 5 peças `KRBvKR`).
   - [packs/cf-book-pack-descobertos-duplos-garfos-v1.json](packs/cf-book-pack-descobertos-duplos-garfos-v1.json) — *Caderno Tático II: Descobertos, Xeques Duplos e Garfos* (6 posições 100% originais `CF-TAC02-P1..P6` e 6 exercícios interativos `CF-TAC02-EX01..EX06` validados por `cozy-chess` e Stockfish 19 MultiPV).

---

## Fluxo de Revisão Humana (`review_queue`)

Sempre que o `tools/book_pipeline` encontra:
- Diagrama gráfico 8×8 detectado por OpenCV sem FEN ou sequência PGN determinística na página;
- Diagrama impresso sem indicação explícita do lado a jogar (`sideToMove = "unknown"`);
- Lance em notação descritiva histórica (`1. P-K4`, `1. P-4R`, `R-Q1`) ou com mais de um candidato legal;

o registro **não inventa dados**: ele é gravado em `C:\ChessForge-Private\Books\_pipeline\review_queue\<docId>_review_queue.json` com:
- `documentRef` (`docId`, `fileName`, `documentSha256`, `sectionTitle`);
- `physicalPage` e `printedPage` (quando identificada);
- `sourceDiagram` (`diagramId`, `bboxNorm`, `rotationAppliedDeg`, `captionRaw`);
- `reviewReasons` detalhando exatamente o que precisa de confirmação humana antes de ingressar como posição verificada.
