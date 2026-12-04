# Política de Conteúdo, Direitos Autorais e Procedência (`CONTENT_POLICY.md`)

Esta política governa todo o acervo distribuído pelo ChessForge (academias de Táticas, Aberturas, Meio-jogo, Finais e **ChessForge Library**) bem como o espaço privado local do usuário.

## 1. Procedência e Metadados Obrigatórios

Todo item catalogado ou distribuído deve registrar explicitamente:
- **Origem** (`origin`)
- **Autoria** (`author` / `commentary_author`)
- **Edição**, quando pertinente (`edition`)
- **Licença** (`license`)
- **Data de importação** (`imported_at_ms`)
- **Permissão de distribuição** (`distribution_permission`: `public_open`, `public_with_attribution`, `reference_metadata_only`, `private_local_only` ou `restricted_no_redistribution`)
- **Nota jurisdicional** (`jurisdiction_note`), quando aplicável a obras históricas ou traduções.

## 2. Veracidade Histórica e Proibição de Falsa Atribuição

- É **estritamente proibido** inventar partidas, adversários, datas, torneios, resultados ou lances.
- Todas as sequências de lances publicadas devem passar por validação integral de legalidade em duas camadas (`cozy-chess` em Rust e `chess.js` em TypeScript).
- Comentários, planos estratégicos, variantes ilustrativas e exercícios produzidos para o ChessForge devem ser assinados com autoria editorial própria (`Equipe Editorial ChessForge (comentários originais)`) e **jamais atribuídos aos jogadores históricos**.

## 3. Respeito Integral a Livros Comerciais e Jurisdições de Domínio Público

- Obras comerciais de referência são registradas apenas com **metadados bibliográficos**, resumo pedagógico original e espaço para anotações pessoais (`reference_metadata_only`). É proibida a cópia integral de capítulos, comentários, diagramas, exercícios, seleções editoriais ou traduções sem autorização expressa.
- Obras listadas em repositórios de domínio público dos EUA (como Project Gutenberg `#33870` e `#5614`) passam por verificação jurisdicional considerando a regra **vida + 70 anos** (Brasil, União Europeia e outros territórios) tanto para o autor original quanto para tradutores e editores. Na dúvida jurisdicional (como *Chess Strategy* de Edward Lasker, falecido em 1981), aplica-se por padrão a postura conservadora `reference_metadata_only` (detalhes em [CONTENT_SOURCES.md](CONTENT_SOURCES.md)).

## 4. Biblioteca Privada de PDFs Locais e Política Anti-DRM

- PDFs importados pelo usuário ficam restritos ao armazenamento local privado (`private_library_pdfs/`, `is_private = 1`, `distribution_permission = 'private_local_only'`).
- **Zero envio externo:** nenhum PDF privado é enviado a servidores externos sem consentimento explícito.
- **Sem contorno de DRM:** o ChessForge detecta marcadores de criptografia/DRM (`/Encrypt`) em PDFs e recusa a importação sem tentar remover ou contornar proteções de acesso.
- **Preferência por PGN e Revisão Humana:** o conversor de notação (algébrica e descritiva histórica) exibe aviso permanente priorizando arquivos PGN fornecidos pelo usuário e exige revisão/aprovação humana de resultados convertidos.

## 5. Bloqueios Obrigatórios do Pipeline Editorial

O pipeline editorial ([`src-tauri/src/library/editorial.rs`](src-tauri/src/library/editorial.rs)) impõe travas automatizadas antes de qualquer publicação:
1. Bloqueia qualquer pacote com `contains_private_pdf = true`, extensão `.pdf`, referência a `private_library_pdfs` ou permissão `private_local_only` / `restricted_no_redistribution`.
2. Bloqueia pacotes sinalizados com conteúdo protegido de livro comercial (`contains_protected_book_text = true`).
3. Bloqueia manifestos sem origem, autoria, licença ou versão.
4. Bloqueia atribuição de comentários do sistema a nomes de jogadores históricos.
5. Impede publicação direta de pacotes em rascunho ou bloqueados sem validação `cozy-chess` e manifesto SHA-256 verificado.

## 6. ChessForge Interactive Books — 5 Camadas de Voz e Permissões Multinível (`v18`)

Nos livros interativos ([`src-tauri/src/books/`](src-tauri/src/books/mod.rs), [`BOOKS_ARCHITECTURE.md`](BOOKS_ARCHITECTURE.md)):
- **Separação obrigatória das 5 camadas de comentários e atribuição:**
  1. `author_authorized` — Comentário original do autor (somente quando autorizado ou em domínio público global verificado, `allow_author_quote = 1`, acompanhado obrigatoriamente de `author_quote_source_page`);
  2. `page_reference` — Referência à página física do PDF, página impressa e identificador do diagrama;
  3. `chessforge_editorial` — Explicação conceitual 100% autoral produzida pela `Equipe Editorial ChessForge`;
  4. `engine_analysis` — Avaliação computacional objetiva (`Stockfish` / MultiPV);
  5. `personal_note` / `personal_variation` — Anotações e variantes próprias do usuário (gravadas separadamente sem alterar a linha principal).
- **Permissões multinível (`content_permissions`):** controladas nos escopos `book`, `package`, `unit`, `position` e `annotation`.
- **Proibição de inventar metadados FEN ausentes:** quando um diagrama impresso não explicita direitos de roque, *en passant*, contador de lances ou histórico de repetição, o validador registra `partial_metadata` e enumera os campos omitidos em `content_validation.missing_fen_fields_json` sem fabricar informações inexistentes.
