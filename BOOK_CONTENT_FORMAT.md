# Especificação do Formato `cf-book-pack-v1` (`BOOK_CONTENT_FORMAT.md`)

Formato JSON portável, auditável e versionado (`cf-book-pack-v1`) utilizado pelo **ChessForge Interactive Books** para distribuir e instalar livros interativos autorais ou autorizados tanto no **Windows x64** quanto no **Android (`arm64-v8a`)**, sem exigir reprocessamento de documentos pesados no dispositivo móvel.

---

## 1. Estrutura Raiz (`PortableBookPack`)

```json
{
  "formatVersion": "cf-book-pack-v1",
  "packageId": "cf-book-pack-competitive-prep-v1",
  "packageVersion": "1.0.0",
  "bookId": "book-preparacao-competitiva-pack",
  "slug": "caderno-competitivo-decisoes-relogio",
  "title": "Caderno Competitivo: Cálculo, Relógio e Transições",
  "subtitle": "Pacote Demonstrativo Original ChessForge",
  "authorName": "Equipe Editorial ChessForge",
  "editionLabel": "1ª Edição Digital Interativa (2026)",
  "publicationYear": "2026",
  "language": "pt-BR",
  "description": "Descrição pedagógica do livro...",
  "category": "Preparação competitiva",
  "recommendedLevel": "competitive",
  "bibliographicId": "CF-BOOK-2026-COMP-01",
  "originLabel": "Produção Editorial Original ChessForge",
  "permissionLevel": "public_with_attribution",
  "licenseLabel": "CC-BY-4.0 — Equipe Editorial ChessForge",
  "allowPublicExport": true,
  "allowAuthorQuote": true,
  "copyrightHolder": "Equipe Editorial ChessForge",
  "jurisdictionNote": "Conteúdo 100% original produzido para o ChessForge.",
  "containsPrivatePdf": false,
  "containsUnauthorizedProtectedText": false,
  "sections": [],
  "units": [],
  "contentSha256": "<hex-sha256-canonico>"
}
```

---

## 2. Regras de Validação (`audit_and_validate_book_pack`)

Antes de gravar qualquer registro no SQLite, [`src-tauri/src/books/seed.rs`](src-tauri/src/books/seed.rs) impõe:

1. **Integridade criptográfica (`contentSha256`):** calculada sobre a serialização canônica do pacote (com `contentSha256` vazio). Qualquer divergência bloqueia a importação (`status = 'blocked'` em `book_import_jobs`).
2. **Categorias permitidas:** exatamente uma das 11 categorias oficiais (`Fundamentos`, `Aberturas`, `Táticas`, `Combinações`, `Meio-jogo`, `Estratégia`, `Ataque`, `Defesa`, `Finais`, `Partidas de mestres`, `Preparação competitiva`).
3. **Tipos de unidades (`unitType`):** um dos 20 tipos oficiais definidos em `ALL_BOOK_UNIT_TYPES`.
4. **Validação legal de xadrez (`cozy-chess` + `chess.js`):**
   - `originalFen` deve possuir 6 campos canônicos e posição legal.
   - Todo lance em `mainlineSan`, em cada ramo de `variations` (a partir de `anchorPly`), em `solutionUci` e em `alternativesUci` deve ser estritamente legal.
   - Se `knownMoveHistoryUci` for informado, toda a sequência desde a posição inicial é reproduzida e verificada.
5. **Transparência sobre metadados FEN ausentes:**
   - Campos booleanos `fenHasExplicitCastling`, `fenHasExplicitEp` e `fenHasExplicitClocks` indicam se tais informações constavam na fonte original. Quando `false`, o sistema registra `partial_metadata` / `inferred_partial` e lista os campos ausentes em `content_validation.missing_fen_fields_json`, sem inventar histórico de repetição ou direitos fictícios.
6. **Bloqueios de direitos autorais e atribuição:**
   - Pacotes com `containsPrivatePdf = true`, `permissionLevel = "private_local_only"`, `containsUnauthorizedProtectedText = true` ou `permissionLevel = "restricted_no_redistribution"` são recusados.
   - Se `allowAuthorQuote = false`, qualquer texto preenchido em `authorCommentaryAuthorized` ou `moveComments[].authorAuthorized` bloqueia o pacote.
   - Quando `authorCommentaryAuthorized` é utilizado com autorização, `authorQuoteSourcePage` é obrigatório.
