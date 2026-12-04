# Arquitetura do ChessForge Interactive Books (`BOOKS_ARCHITECTURE.md`)

Este documento descreve a arquitetura de software, camadas, fluxo de dados e decisões técnicas do **ChessForge Interactive Books** (Complemento 16-A, migração SQLite `v18`), concebido como um ambiente profissional de literatura enxadrística interativa com paridade funcional entre **Windows x64** e **Android (`arm64-v8a`)**.

---

## 1. Separação entre `Livros` e `Biblioteca`

- **Aba independente `Livros` (`books`):** dedicada exclusivamente à literatura enxadrística viva — leitura acompanhada de exemplares PDF pessoais, cursos interativos capítulo a capítulo, 20 modalidades de unidades pedagógicas, treinamento deliberado, repetição espaçada **FSRS-5** e pacotes portáveis `cf-book-pack-v1`.
- **Aba `Biblioteca` (`library`):** preservada integralmente como acervo histórico dos 12 Grandes Mestres prioritários, coleções de partidas comentadas, estudos clássicos, conversor de notação descritiva/algébrica, pipeline editorial PGN e pacotes curriculares `cf-edu-pack-v1`.
- **Zero duplicação de partidas e binários:** unidades de livros referenciam partidas existentes na `Biblioteca` (`library_games.id`) ou no `Banco de partidas` (`games.id`) via `book_game_references`, e associam exemplares PDF pessoais via `library_private_pdfs.id` sem copiar o arquivo binário novamente.

---

## 2. Divisão em Camadas

| Camada | Arquivos Principais | Responsabilidade |
| --- | --- | --- |
| **Apresentação React** | [`src/components/InteractiveBooksView.tsx`](src/components/InteractiveBooksView.tsx), [`src/components/Board.tsx`](src/components/Board.tsx), [`src/components/Sidebar.tsx`](src/components/Sidebar.tsx), [`src/components/MobileBottomNav.tsx`](src/components/MobileBottomNav.tsx) | Estante filtrável nas 11 categorias, gerenciador de pacotes `cf-book-pack-v1`, 4 modos independentes, leitor enxadrístico interativo (setas, casas destacadas, identificação de peças, velocidade de autoplay, exploração livre não destrutiva) e layout adaptativo Windows/Android. |
| **Domínio TypeScript** | [`src/domain/interactiveBooksPreview.ts`](src/domain/interactiveBooksPreview.ts), [`src/domain/interactiveBooks.test.ts`](src/domain/interactiveBooks.test.ts) | Validação independente em `chess.js` de posições, linhas principais, variantes e variantes livres; rótulos e regras pedagógicas; espelho determinístico para prévia web e suíte E2E. |
| **Transporte Tauri IPC** | [`src/infrastructure/desktop.ts`](src/infrastructure/desktop.ts), [`src-tauri/src/lib.rs`](src-tauri/src/lib.rs) | 11 comandos assíncronos tipados (`list_books_shelf_overview`, `get_book_detail`, `toggle_book_favorite`, `set_book_installed`, `export_demo_book_pack_json`, `import_book_pack_json`, `save_book_checkpoint`, `add_book_annotation`, `link_book_pdf_and_page`, `submit_book_attempt`, `list_book_review_queue`) executados fora da thread de UI (`spawn_blocking`). |
| **Domínio & Persistência Rust** | [`src-tauri/src/books/{mod,schema,seed,evaluator,integration}.rs`](src-tauri/src/books/mod.rs), [`src-tauri/migrations/018_interactive_books.sql`](src-tauri/migrations/018_interactive_books.sql) | Validação legal via `cozy-chess`, auditoria multinível de permissões/atribuição, rastreamento explícito de metadados FEN ausentes, avaliador com critérios específicos por tipo de atividade, cálculo separado de progresso/domínio, agendamento **FSRS-5** e motor de recomendações cruzadas. |
| **Intercâmbio Multiplataforma** | [`src-tauri/src/backup/{schema,export,mod}.rs`](src-tauri/src/backup/mod.rs) | Transporte criptografado (`cf-backup-v1`, Argon2id + XChaCha20-Poly1305, schema `v18`) de `book_progress`, `book_annotations` (notas e variantes pessoais), `book_attempts` e `book_review_schedule` entre Windows e Android. |

---

## 3. Fluxo de Dados e Regras Inegociáveis

```mermaid
flowchart TD
    A["Pacote cf-book-pack-v1 / PDF Pessoal"] --> B["Validador & Auditor (seed.rs)"]
    B -->|"cozy-chess + permissões + SHA-256"| C[("SQLite v18 (17 tabelas)")]
    P["Partidas Pessoais (ownership != 'opponent')"] --> I["Motor de Integração (integration.rs)"]
    I -->|"Recomendações + fila fraquezas"| C
    C --> R["InteractiveBooksView (4 Modos)"]
    R -->|"Tentativas & Checkpoints"| E["Avaliador + FSRS-5 (evaluator.rs)"]
    E -->|"Leitura separada de Domínio"| C
```

1. **Não invenção de metadados FEN ausentes:** quando um diagrama provém de obra impressa sem informação verificável de direitos de roque, *en passant*, contador de 50 lances ou histórico de repetição, `content_validation` registra `validation_status = 'partial_metadata'`, `confidence_level = 'inferred_partial'` e lista explicitamente os campos omitidos em `missing_fen_fields_json`.
2. **Separação estrita das 5 camadas de voz:** `author_authorized` (somente com `allow_author_quote = 1` + página original), `page_reference`, `chessforge_editorial`, `engine_analysis` (Stockfish/MultiPV) e `personal_note` / `personal_variation`.
3. **Exploração não destrutiva:** qualquer lance livre sobre o tabuleiro ocorre sobre cópia em memória ancorada ao meio-lance atual; variantes pessoais são persistidas separadamente em `book_annotations` (`annotation_layer = 'personal_variation'`), preservando `book_positions.mainline_san_json` intacta.
4. **Progresso desacoplado de mera leitura:** concluir 100% da leitura trava `mastery_status = 'reading'` e `demonstrated_mastery_pct <= 15%`. O status `mastered` exige aproveitamento prático `>= 80%`, independência de dicas `>= 75%`, aprovação em exercício inédito de transferência (`is_unseen_transfer = 1` sem dicas) e retenção FSRS-5 ativa.
