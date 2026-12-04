# ChessForge Opening Academy

Sistema educacional aprofundado para estudo, diagnóstico, construção e prática adaptativa de aberturas enxadrísticas do nível **Básico** ao **Competitivo**, disponível integralmente na aba própria **`Aberturas`** no **Windows x64** e no **Android (`arm64-v8a`)**.

---

## 1. Fontes oficiais, licenças e política de autoria

| Recurso | Origem | Licença / Direitos | Uso no ChessForge |
| --- | --- | --- | --- |
| **Base ECO oficial** | [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings) (commit `48a8c0e733facfdc9a3723fe882e51ec28014074`, 3.865 linhas em `src-tauri/data/lichess-openings/{a..e}.tsv`) | **CC0-1.0** (domínio público) | Classificação ECO, nomes canônicos, sequências verificadas e detecção de transposições por chave posicional `repertoire_pos_key` |
| **Conteúdo pedagógico** | Autoria original ChessForge em português brasileiro (`pt-BR`) | Original do projeto | Explicações estratégicas, planos, estruturas de peões, motivos táticos, armadilhas, exercícios e comentários |
| **Referências bibliográficas** | *FCO: Fundamental Chess Openings* (Paul van der Sterren) e *Chess Structures: A Grandmaster Guide* (Mauricio Flores Ríos) | Obras comerciais protegidas — **apenas referência metodológica** | Nunca reproduzidas integral ou parcialmente; citadas explicitamente como referências pedagógicas |

### Transparência e incerteza teórica
- Todo curso exibe explicitamente a **data da revisão teórica** (`theory_reviewed_on`), a **metodologia de validação** (`theory_methodology`) e uma **nota de incerteza teórica** (`evaluation_uncertainty_note`), orientando o estudante a conferir novidades concretas no Stockfish local.
- Avaliações teóricas históricas nunca são apresentadas como definitivas ou necessariamente atuais.

---

## 2. Catálogo obrigatório: 37 famílias em 5 grupos

Todas as 37 famílias obrigatórias e todas as subvariantes nomeadas estão implementadas em `src-tauri/src/openings/catalog_37.rs` e validadas por dupla verificação independente (`cozy-chess` em Rust e `chess.js` em TypeScript):

### Aberturas Abertas (8)
1. **Abertura Italiana** (`C50–C55`): *Giuoco Piano*, *Giuoco Pianissimo*, *Defesa dos Dois Cavalos*, *Gambito Evans*.
2. **Abertura Ruy López / Espanhola** (`C60–C99`): *Variante Fechada*, *Variante Aberta*, *Defesa Berlim*, *Ataque Marshall*, *Variante das Trocas*.
3. **Abertura Escocesa** (`C44–C45`).
4. **Abertura Vienense** (`C25–C29`).
5. **Abertura dos Quatro Cavalos** (`C47–C49`).
6. **Gambito do Rei** (`C30–C39`).
7. **Defesa Petrov / Russa** (`C42–C43`).
8. **Defesa Philidor** (`C41`).

### Aberturas Semiabertas (7)
9. **Defesa Siciliana** (`B20–B99`): *Najdorf*, *Dragão*, *Dragão Acelerado*, *Clássica*, *Scheveningen*, *Sveshnikov*, *Taimanov*, *Kan*, *Alapin*, *Rossolimo*.
10. **Defesa Francesa** (`C00–C19`): *Avançada*, *Trocas*, *Tarrasch*, *Winawer*, *Clássica*.
11. **Defesa Caro-Kann** (`B10–B19`): *Avançada*, *Clássica*, *Trocas*, *Ataque Panov*.
12. **Defesa Escandinava** (`B01`).
13. **Defesa Pirc** (`B07–B09`).
14. **Defesa Moderna** (`B06`).
15. **Defesa Alekhine** (`B02–B05`).

### Aberturas Fechadas e Relacionadas (9)
16. **Gambito da Dama Aceito (QGA)** (`D20–D29`).
17. **Gambito da Dama Recusado (QGD)** (`D30–D69`).
18. **Defesa Eslava** (`D10–D19`).
19. **Defesa Semieslava** (`D43–D49`).
20. **Abertura Catalã** (`E01–E09`).
21. **Sistema London** (`D02`).
22. **Sistema Colle** (`D04–D05`).
23. **Sistema Torre** (`A46 / D03`).
24. **Ataque Trompowsky** (`A45`).

### Defesas Índias e Outras Respostas a 1.d4 (8)
25. **Defesa Índia do Rei** (`E60–E99`).
26. **Defesa Índia da Dama** (`E12–E19`).
27. **Defesa Nimzoíndia** (`E20–E59`).
28. **Defesa Grünfeld** (`D70–D99`).
29. **Defesa Bogoíndia** (`E11`).
30. **Defesa Benoni** (`A60–A79`).
31. **Gambito Benko / Volga** (`A57–A59`).
32. **Defesa Holandesa** (`A80–A99`).

### Aberturas de Flanco (5)
33. **Abertura Inglesa** (`A10–A39`).
34. **Abertura Réti** (`A04–A09`).
35. **Ataque Índio do Rei (KIA)** (`A07–A08`).
36. **Abertura Bird** (`A02–A03`).
37. **Abertura Larsen (`1.b3`)** (`A01`).

---

## 3. Estrutura pedagógica completa por abertura

Cada curso de abertura entrega:
- Introdução e finalidade; sequência inicial verificada no tabuleiro interativo (`<Board>`).
- Objetivos estratégicos, controle do centro, desenvolvimento, segurança do rei, estruturas de peões, posicionamento das peças.
- Planos para Brancas e planos para Pretas.
- Variantes principais e variantes secundárias clicáveis no tabuleiro, com dupla validação (`cozy-chess` + `chess.js`).
- Transposições reconhecidas por chave posicional canônica (`repertoire_pos_key`).
- Motivos táticos, armadilhas com refutações e erros frequentes.
- Partidas de referência comentadas (com procedência explícita) e finais típicos.
- Exercícios interativos e prova de domínio no tabuleiro com registro de retenção **FSRS-5**.
- Integração direta **"Praticar contra engine (Análise)"** carregando a posição na aba `Análise`.
- Organização progressiva em **4 níveis** (`Básico`, `Intermediário`, `Avançado`, `Competitivo`) + anotações pessoais persistidas em SQLite (`opening_course_progress`).

---

## 4. Repertórios por modalidade, lacunas reais e prática adaptativa

- **Repertórios por cor e modalidade (`repertoires.modality_scope`, migração v14):** permite manter repertórios separados para `all`, `blitz`, `rapid` e `classical` (pensadas), preservados inclusive em backups portáteis `.cfbackup` (`cf-backup-v1`).
- **Comparação Planejado vs. Real (`analyze_repertoire_vs_real_games`):**
  - Isola partidas de adversários (`ownership != 'opponent'`).
  - Lista exatamente o que o usuário joga nas partidas importadas, marcando cobertura do repertório e atalho direto para o curso da Academia.
  - Detecta **lacunas** (continuações adversárias sem resposta cadastrada), **desvios** (lances reais diferentes do repertório planejado) e **erros recorrentes de abertura** (`move_diagnostic_tags`).
  - Opcionalmente gera/atualiza cartões **FSRS-5** imediatos em `opening_line_retention`.
- **Modo de prática adaptativa (`next_opening_practice_prompt` / `submit_opening_practice_move`):** seleciona posições conforme 3 políticas explícitas:
  1. `observed_frequency` — frequência observada nas partidas reais do jogador;
  2. `repertoire_coverage` — ramos menos revisados ou vencidos no FSRS-5;
  3. `pedagogical_objective` — progressão estruturada dos níveis e prova de domínio.

---

## 5. Pipeline editorial, validação dupla e metas curatoriais

- **Máquina de estados obrigatória (`opening_editorial_items`):**
  `draft` → `auto_validated` → `under_review` → `published` (ou `rejected` → `draft`).
  Não é permitido publicar diretamente um rascunho sem passar pela validação automática (`cozy-chess`).
- **Dupla validação independente:**
  - Frontend (`src/domain/openingValidation.ts`): pré-validação ao vivo em `chess.js` para PGN, FEN e transposições.
  - Backend (`src-tauri/src/openings/academy.rs`): validação autoritativa em `cozy-chess` + checagem opcional no **Stockfish local** (`check_opening_editorial_item_with_stockfish`) para auditar linhas críticas.
- **Expansão contínua e metas numéricas:** cada abertura acompanha metas iniciais de expansão curatorial (**5 lições, 5 partidas modelo e 20 exercícios relevantes**), acompanhadas de aviso explícito de que metas numéricas orientam a curadoria mas **nunca substituem revisão técnica nem revisão pedagógica**.
