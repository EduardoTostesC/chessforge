# ChessForge Library

Biblioteca enxadrística profissional multiplataforma (**Windows x64** e **Android `arm64-v8a`**), operando 100% localmente sobre SQLite (migração v17) com pesquisa unificada, coleções históricas verificadas, livros de referência bibliográfica, estudos clássicos, **Biblioteca Privada de PDFs locais**, **Conversor de Notação com Revisão Humana** e **Pipeline Editorial** pronto para expansão de acervos autorizados.

## 1. Arquitetura Pesquisável e Metadados de Procedência

A aba **`Biblioteca`** reúne a **ChessForge Library** (subaba padrão) preservando integralmente os **Pacotes Curriculares `cf-edu-pack-v1` & Diagnóstico Inicial** na subaba adjacente.

Todas as entidades pesquisáveis do acervo possuem tabela própria em [`017_chessforge_library.sql`](src-tauri/migrations/017_chessforge_library.sql):
- **Coleções** (`library_collections`), **Autores** (`library_authors`), **Jogadores** (`library_players`), **Torneios** (`library_tournaments`), **Livros de referência** (`library_reference_books`), **Partidas** (`library_games`), **Estudos** (`library_studies`), **Diagramas** (`library_diagrams`), **Exercícios derivados** (`library_exercises`), **Comentários** (`library_comments`), **Referências cruzadas** (`library_cross_refs`), **Favoritos** (`library_favorites`) e **Progresso de leitura e estudo** (`library_study_progress`).
- **Proveniência obrigatória em cada item:** `origin`, `author`, `edition`, `license`, `imported_at_ms`, `distribution_permission` (`public_open`, `public_with_attribution`, `reference_metadata_only`, `private_local_only`, `restricted_no_redistribution`) e `jurisdiction_note`.

## 2. Coleções Históricas — 12 Grandes Mestres Prioritários & Meta Editorial (~825 Partidas)

A meta editorial de expansão é alcançar aproximadamente **825 partidas históricas verificadas**, condicionada à disponibilidade de fontes confiáveis e autorizadas:

| Prioridade | Grande Mestre | Meta Editorial | Coleção Inicial Verificada (v1) |
| --- | --- | ---: | --- |
| 1 | Bobby Fischer | 75 | Robert Byrne vs. Bobby Fischer (Campeonato dos EUA, 1963–64, `0-1`) |
| 2 | José Raúl Capablanca | 75 | José Raúl Capablanca vs. Marc Fonaroff (Nova York, 1918, `1-0`) |
| 3 | Mikhail Tal | 75 | Mikhail Botvinnik vs. Mikhail Tal (Campeonato Mundial, 1960, Partida 6, `0-1`) |
| 4 | Garry Kasparov | 80 | Garry Kasparov vs. Veselin Topalov (Wijk aan Zee, 1999, `1-0`) |
| 5 | Anatoly Karpov | 75 | Anatoly Karpov vs. Wolfgang Unzicker (Olimpíada de Nice, 1974, `1-0`) |
| 6 | Magnus Carlsen | 80 | Magnus Carlsen vs. Sergey Karjakin (Campeonato Mundial Rapid TB, 2016, `1-0`) |
| 7 | Paul Morphy | 55 | Paul Morphy vs. Duque de Brunswick & Conde Isouard (Ópera de Paris, 1858, `1-0`) |
| 8 | Tigran Petrosian | 60 | Tigran Petrosian vs. Boris Spassky (Campeonato Mundial, 1966, Partida 10, `1-0`) |
| 9 | Akiba Rubinstein | 60 | Gersz Rotlewi vs. Akiba Rubinstein (Łódź, 1907, `0-1`) |
| 10 | Mikhail Botvinnik | 65 | Mikhail Botvinnik vs. José Raúl Capablanca (AVRO, 1938, `1-0`) |
| 11 | Judit Polgár | 60 | Judit Polgár vs. Garry Kasparov (Rússia vs. Resto do Mundo, 2002, `1-0`) |
| 12 | Viswanathan Anand | 65 | Levon Aronian vs. Viswanathan Anand (Tata Steel, 2013, `0-1`) |
| **Total** | **12 Grandes Mestres** | **825** | **12 obras-primas completas + 4 estudos clássicos (Saavedra, Réti, Lucena, Philidor)** |

- **Integridade histórica:** nenhuma partida, adversário, data, torneio ou resultado é inventado. Todos os lances são revalidados lance a lance em `cozy-chess` (Rust) e `chess.js` (TypeScript).
- **Autoria explícita de comentários:** todos os comentários editoriais são produzidos originalmente para o ChessForge e assinados como `Equipe Editorial ChessForge (comentários originais)` — **nunca** atribuídos aos jogadores históricos.

## 3. Estudo Interativo de Partidas

Cada partida comentada oferece:
1. Contexto histórico verificável, jogadores, torneio, data, resultado, abertura e ECO.
2. Tabuleiro interativo (`<Board>`) com navegação lance a lance (`|<`, `←`, `→`, `>|` e grade clicável).
3. Avaliação **Stockfish local** sob demanda na posição atual (off-thread via `EngineSlot`).
4. Comentários originais ChessForge + editor de **comentários próprios do usuário** por meio-lance.
5. Variantes alternativas, explicações de planos estratégicos e salto direto a **momentos críticos**.
6. **Exercícios derivados**, diagramas verificados e **Modo Adivinhe o Lance** no tabuleiro.
7. **Adicionar ao repertório** pessoal (integração direta com `import_repertoire_pgn`) e **Exportação PGN condicionada às permissões** com cabeçalhos `[Annotator]`, `[Source]` e `[License]`.

## 4. Livros de Referência (14 Obras Catalogadas)

Cataloga as 14 obras clássicas e modernas solicitadas respeitando integralmente direitos autorais (ver [CONTENT_SOURCES.md](CONTENT_SOURCES.md)): *My 60 Memorable Games*, *The Woodpecker Method*, *FCO: Fundamental Chess Openings*, *100 Endgames You Must Know*, *Chess Structures*, *Logical Chess: Move by Move*, *Chess Tactics from Scratch*, *Dvoretsky's Endgame Manual*, *The Soviet Chess Primer*, *My System*, *Chess Fundamentals* (Gutenberg `#33870`), *Chess Strategy* (Gutenberg `#5614`), *Zurich International Chess Tournament, 1953* e *The Art of Attack in Chess*.

## 5. Biblioteca Privada de PDFs Locais

- Armazenamento exclusivamente local em `<app_local_data>/private_library_pdfs/` com registro SHA-256 em `library_private_pdfs` (`is_private = 1`, `distribution_permission = 'private_local_only'`).
- **Nenhum PDF é enviado a servidores externos** nem incluído automaticamente em exportações ou pacotes públicos.
- **Proteção anti-DRM:** ao importar um PDF, o ChessForge verifica a assinatura `%PDF-` e a presença de `/Encrypt`. Se houver criptografia/DRM, a importação é recusada com mensagem clara — o aplicativo **não contorna DRM nem restrições de acesso**.
- Oferece visualizador interno, rastreamento de página, marcadores (*bookmarks*), notas pessoais e associação validada (`cozy-chess`) de **PGNs**, **FENs**, **exercícios** e notas por página.

## 6. Conversor de Notação Enxadrística com Revisão Humana

Implementado em [`src-tauri/src/library/notation.rs`](src-tauri/src/library/notation.rs) e [`src/domain/libraryNotation.ts`](src/domain/libraryNotation.ts):
- Converte **notação algébrica** (SAN, português `D T B C R`, figurinhas Unicode `♔♕♖♗♘`, comentários `{...}`, símbolos e variantes `(...)`), **notação descritiva histórica em inglês** (`P-K4`, `Kt-KB3`, `B-B4`, `PxP`, `Castles`) e **notação descritiva histórica em português** (`P-4R`, `C-3BR`, `B-4BD`), além de extrair e validar **diagramas FEN** embutidos.
- Exibe aviso permanente recomendando **preferir arquivos PGN fornecidos pelo usuário** sempre que disponíveis (mais confiáveis do que extração de PDF).
- Toda conversão sinaliza ambiguidades/tokens não reconhecidos e exige **revisão e aprovação humana** (`human_reviewed = 1`) revalidada em `cozy-chess`.

## 7. Pipeline Editorial — Preparado para Ingestão de Arquivos Futuros

O módulo [`src-tauri/src/library/editorial.rs`](src-tauri/src/library/editorial.rs) e a aba **Pipeline Editorial** já estão preparados para receber novos arquivos `.pgn` autorizados e manifestos JSON/lotes rumo às ~825 partidas históricas:
- Separa múltiplos PGNs em lote (`split_pgn_batch`), valida 100% dos lances via `cozy-chess`, deduplica por hash determinístico SHA-256, vincula automaticamente aos 12 GMs prioritários, gera manifesto de procedência/licença com `content_sha256` e exige transição `validated` → `published`.
- **Bloqueios automáticos irreversíveis:** rejeita qualquer tentativa de publicar PDFs privados (`contains_private_pdf`, `private_local_only`, `.pdf`), conteúdo protegido de livro comercial (`contains_protected_book_text`), manifesto sem origem/licença ou comentários atribuídos falsamente a jogadores históricos.
