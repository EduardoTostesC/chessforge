# Guia de Utilização — ChessForge Interactive Books (`INTERACTIVE_BOOKS.md`)

A aba independente **`Livros`** oferece um estúdio completo para estudar literatura enxadrística de forma ativa no **Windows** e no **Android**, mantendo a aba **`Biblioteca`** dedicada a partidas históricas de Grandes Mestres, coleções e estudos.

---

## 1. Estante e Categorias

Na aba **`Livros`**, pesquise, filtre, organize, favorite e instale obras offline nas **11 categorias oficiais**:
1. `Fundamentos`
2. `Aberturas`
3. `Táticas`
4. `Combinações`
5. `Meio-jogo`
6. `Estratégia`
7. `Ataque`
8. `Defesa`
9. `Finais`
10. `Partidas de mestres`
11. `Preparação competitiva`

Cada cartão exibe: **Título**, **Autor**, **Edição**, **Idioma**, **Descrição**, **Categoria**, **Nível recomendado**, **Identificação bibliográfica**, **Procedência**, **Permissões de utilização**, **Progresso separado** (Leitura %, Atividades %, Domínio real %), **Tempo de estudo**, **Exercícios concluídos**, **Revisões pendentes** e **Última atividade**, além do botão **Retomar onde parei**.

---

## 2. As Quatro Modalidades Independentes de Estudo

### Modo 1 — Leitura acompanhada
- Abra um PDF pessoal legitimamente obtido (100% local, sem envio externo e com recusa automática de arquivos protegidos por DRM `/Encrypt`).
- **No Windows:** visualização lado a lado (`Página PDF & Referências` à esquerda + `Leitor Enxadrístico Interativo` à direita).
- **No Android:** painéis alternáveis táteis (`Página Original & Referências` ↔ `Tabuleiro Interativo & Notas`) sem overflow horizontal.
- Associe página física do PDF, página impressa, identificador do diagrama, notas de referência e posições FEN ao tabuleiro.

### Modo 2 — Curso interativo
- Avance e retorne entre unidades de aprendizagem (`← Unidade anterior` / `Próxima unidade →`).
- **Controles do Leitor Enxadrístico Interativo:**
  - `|< Primeiro`, `← Anterior`, `Próximo →`, `Último >|`
  - `Reproduzir` / `Pausar` com controle de velocidade (`0.5x`, `1x`, `2x`)
  - `Trocar linha / variante` (linha principal, variantes editoriais e suas variantes pessoais)
  - `Inverter tabuleiro` e `Reiniciar posição`
  - **Exploração livre não destrutiva:** mova peças no tabuleiro em qualquer ponto sem alterar a linha principal; clique em **Salvar como variante pessoal separada** para gravar sua análise.
  - **Avaliação Stockfish MultiPV:** acione sob demanda na Camada 4 (separada das explicações humanas/editoriais).

### Modo 3 — Treinamento
- Escolha uma metodologia (`Leitura Acompanhada Ativa`, `Protocolo de Cálculo Deliberado sem Mover Peças`, `Xadrez Solitário`, `Ciclos Concêntricos`, `Conversão e Defesa contra Engine` ou `Síntese Espaçada + Transferência`).
- Durante tentativas avaliativas ativas, **soluções e avaliações da engine permanecem ocultas**.
- Utilize **dicas progressivas** quando permitido (registradas nas estatísticas de independência de dicas). Avaliações de domínio e exercícios inéditos de transferência bloqueiam dicas.

### Modo 4 — Revisão
- Reúne automaticamente no agendador **FSRS-5** (`fsrs-5-v1`):
  1. Exercícios esquecidos ou vencidos;
  2. Conceitos deficientes;
  3. Erros cometidos em tentativas anteriores;
  4. Unidades recomendadas a partir de erros recorrentes nas suas próprias partidas analisadas.

---

## 3. Os 20 Tipos de Unidades Pedagógicas

O catálogo inicial (em especial *Fundamentos Vivos do Xadrez Clássico*) exemplifica e valida todos os **20 tipos de unidades**:
1. Introdução conceitual (`conceptual_intro`)
2. Explicação teórica (`theoretical_explanation`)
3. Demonstração de posição (`position_showcase`)
4. Demonstração lance a lance (`step_by_step_demo`)
5. Análise de partida completa (`full_game_analysis`)
6. Exploração de variantes (`variation_exploration`)
7. Reconhecimento de padrões (`pattern_recognition`)
8. Escolha de lance (`move_choice`)
9. Escolha de plano (`plan_choice`)
10. Identificação de ameaças (`threat_identification`)
11. Cálculo sem movimentar peças (`blind_calculation`)
12. Avaliação posicional (`positional_evaluation`)
13. Prática contra engine (`engine_practice`)
14. Conversão de finais ganhos (`winning_endgame_conversion`)
15. Defesa de finais empatados (`drawn_endgame_defense`)
16. Identificação de sacrifícios incorretos (`unsound_sacrifice_detection`)
17. Adivinhe o lance do mestre (`guess_master_move`)
18. Revisão de conteúdo (`content_review`)
19. Avaliação de domínio (`mastery_assessment`)
20. Exercícios inéditos de transferência de conhecimento (`unseen_transfer_exercise`)

---

## 4. Integração com Seu Jogo e Demais Módulos

- Erros em finais de torre nas suas partidas (`ownership != 'opponent'`) geram recomendação direta para unidades de Finais de Torre + link para a **Academia de Finais**.
- Derrotas e imprecisões estratégicas em estruturas de peões recomendam unidades correspondentes em **Estratégia / Meio-jogo** + link para a **Strategy Academy**.
- Cada unidade possui botões diretos para abrir posições em **Análise**, consultar partidas modelo na **Biblioteca** e navegar para **Táticas**, **Aberturas**, **Meio-jogo**, **Finais**, **Treinador pessoal** e **Campeonatos**.
