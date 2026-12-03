# Fontes de Conteúdo, Licenças e Verificação Jurisdicional (`CONTENT_SOURCES.md`)

Este documento registra a procedência, o licenciamento, o status de domínio público por jurisdição e as restrições de distribuição de todas as fontes utilizadas ou referenciadas pela **ChessForge Library** e pelas academias do ChessForge.

## 1. Fontes Abertas Prioritárias

| Fonte | URL Oficial | Licença / Status | Análise Jurisdicional & Cuidados Obrigatórios | Permissão no ChessForge |
| --- | --- | --- | --- | --- |
| **Lichess Open Database** (Partidas & Puzzles) | https://database.lichess.org/ | **CC0-1.0** (Domínio Público Universal) | Dedicação explícita CC0-1.0 válida internacionalmente para bancos de partidas e puzzles oficiais do Lichess. Preservar IDs, URLs e metadados de origem. | `public_open` |
| **Lichess Chess Openings** | https://github.com/lichess-org/chess-openings | **CC0-1.0** (Domínio Público Universal) | Base aberta de 3.865 linhas ECO embutida com commit fixado (`48a8c0e`) e preservação de nomes, ECO, sequências e licença. | `public_open` |
| **Project Gutenberg eBook #33870 — *Chess Fundamentals*** (José Raúl Capablanca, 1921) | https://www.gutenberg.org/ebooks/33870 | **Domínio Público nos EUA** (Project Gutenberg License) | **EUA:** publicado em 1921 (domínio público). **Brasil (Lei 9.610/98) e UE (vida + 70 anos):** Capablanca faleceu em 1942; o texto original de 1921 entrou em domínio público em 2013. **ATENÇÃO:** traduções modernas (ex.: português) e edições revistas/algébricas/comentadas (ex.: revisão de Nick de Firmian) possuem direitos autorais independentes e **NÃO** podem ser reproduzidas. Ao remover marcas do Project Gutenberg, observar a licença de marca registrada do Gutenberg. | `public_with_attribution` *(somente edição original de 1921; nunca edições modernas ou traduções protegidas)* |
| **Project Gutenberg eBook #5614 — *Chess Strategy*** (Edward Lasker, 1915/1917; trad. J. du Mont) | https://www.gutenberg.org/ebooks/5614 | **Domínio Público nos EUA** (Project Gutenberg License) | **ALERTA CRÍTICO DE JURISDIÇÃO:** embora esteja em domínio público nos EUA (publicado antes de 1930), **Edward Lasker faleceu em 1981** e o tradutor **Julius du Mont faleceu em 1956**. Em jurisdições de prazo **vida + 70 anos** (incluindo **Brasil** e **União Europeia**), o texto de Edward Lasker permanece protegido até **2052** (e a tradução de J. du Mont até **2027**). Portanto, o ChessForge **NÃO** embute o texto integral na distribuição global: mantém ficha bibliográfica, link oficial e trava `reference_metadata_only` exigindo verificação jurisdicional antes de qualquer redistribuição textual. | `reference_metadata_only` *(verificação jurisdicional obrigatória fora dos EUA)* |

## 2. Partidas Históricas (Fatos vs. Comentários)

- **Sequência de lances e metadados factuais (jogadores, torneio, local, data, resultado):** fatos históricos e sequências de lances disputadas em partidas oficiais não são protegidos por direitos autorais na grande maioria das jurisdições (incluindo EUA, Brasil e UE).
- **Comentários, notas, diagramas editoriais e seleções de livros comerciais:** **SÃO** protegidos por direitos autorais. Por isso:
  - O ChessForge **nunca** copia comentários de livros, revistas ou bases comerciais.
  - Todo comentário, plano estratégico, variante ilustrativa e exercício distribuído na ChessForge Library é **produzido originalmente** para o ChessForge e assinado explicitamente como `Equipe Editorial ChessForge (comentários originais)`.
  - O Pipeline Editorial contém bloqueio automático contra atribuição de comentários gerados pelo sistema aos jogadores históricos.

## 3. Estudos e Posições Clássicas Embutidas

| Obra / Posição | Compositor / Atribuição | Ano | Status de Direitos |
| --- | --- | --- | --- |
| Estudo de Saavedra | Georges Barbier & Fernando Saavedra | 1895 | Domínio público global (publicado em 1895; autores falecidos há >100 anos); comentários originais ChessForge. |
| Estudo de Réti | Richard Réti | 1921 | Domínio público global (autor falecido em 1929 > 70 anos); comentários originais ChessForge. |
| Posição de Lucena | Alessandro Salvio (atribuição clássica a Lucena) | 1634 | Domínio público global; comentários originais ChessForge. |
| Posição de Philidor | François-André Danican Philidor | 1777 | Domínio público global; comentários originais ChessForge. |

## 4. Livros de Referência Bibliográfica (14 Obras)

Os seguintes livros são catalogados **estritamente como referências bibliográficas e pedagógicas** (`reference_metadata_only`, exceto a edição original de 1921 de *Chess Fundamentals* em domínio público), **sem reprodução** de capítulos, comentários, diagramas, exercícios, seleções editoriais ou traduções protegidas:

1. *My 60 Memorable Games* — Bobby Fischer (1969) — Protegido (`reference_metadata_only`).
2. *The Woodpecker Method* — Axel Smith & Hans Tikkanen (2018) — Protegido (`reference_metadata_only`).
3. *FCO: Fundamental Chess Openings* — Paul van der Sterren (2009) — Protegido (`reference_metadata_only`).
4. *100 Endgames You Must Know* — Jesús de la Villa (2008) — Protegido (`reference_metadata_only`).
5. *Chess Structures: A Grandmaster Guide* — Mauricio Flores Ríos (2015) — Protegido (`reference_metadata_only`).
6. *Logical Chess: Move by Move* — Irving Chernev (1957; fal. 1981) — Protegido (`reference_metadata_only`).
7. *Chess Tactics from Scratch* — Martin Weteschnik (2006) — Protegido (`reference_metadata_only`).
8. *Dvoretsky's Endgame Manual* — Mark Dvoretsky / rev. Karsten Müller (2003) — Protegido (`reference_metadata_only`).
9. *The Soviet Chess Primer* — Ilya Maizelis / trad. John Sugden (2014) — Tradução e edição protegidas (`reference_metadata_only`).
10. *My System (Mein System)* — Aron Nimzowitsch (1925; fal. 1935) — Original alemão em domínio público; **traduções modernas e edições comentadas protegidas** (`reference_metadata_only`).
11. *Chess Fundamentals* — José Raúl Capablanca (1921; fal. 1942) — Edição original 1921 em domínio público (Gutenberg `#33870`); traduções e edições revisadas protegidas.
12. *Chess Strategy* — Edward Lasker (1915/1917; fal. 1981; trad. J. du Mont, fal. 1956) — Domínio público nos EUA (Gutenberg `#5614`); **protegido fora dos EUA em jurisdições vida+70** (`reference_metadata_only`).
13. *Zurich International Chess Tournament, 1953* — David Bronstein (1956; fal. 2006) — Protegido (`reference_metadata_only`).
14. *The Art of Attack in Chess* — Vladimir Vuković (1965; fal. 1975) / rev. John Nunn — Protegido (`reference_metadata_only`).

## 5. Arquivos Fornecidos pelo Usuário (Biblioteca Privada)

PDFs, PGNs privados e notas pessoais importados pelo usuário pertencem exclusivamente ao ambiente privado local (`private_local_only`). O ChessForge não contorna DRM, não transmite arquivos privados a servidores externos e bloqueia automaticamente a inclusão de itens privados em pacotes editoriais públicos.
