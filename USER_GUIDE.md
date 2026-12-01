# Guia do Usuário — ChessForge (`1.0.0-rc.1`)

O **ChessForge** é um estúdio de xadrez **100% local-first** em português brasileiro para Windows x64 e Android, projetado exclusivamente para **estudo, revisão pós-partida, treinamento e preparação prévia** (sem assistência durante partidas competitivas em andamento).

---

## 1. Primeiros passos

1. **Configurações → Stockfish (Windows):** clique em **Selecionar executável** e aponte para o executável oficial `.exe` do Stockfish. Ajuste os tetos de threads e memória Hash conforme seu computador.
2. **Integrações (opcional):** crie seu **Perfil local**, vincule uma ou mais contas públicas do **Chess.com** e/ou **Lichess** e clique em sincronizar. A cor do usuário e a modalidade (`Clássica`, `Rápida`, `Blitz`, etc.) são detectadas automaticamente.
3. **Banco de partidas:** importe arquivos `.pgn` locais (processados em lotes via Web Worker sem travar a interface) ou explore as partidas sincronizadas com filtros combináveis.

---

## 2. Módulos principais

### Visão geral e Análise de partidas
- **Tabuleiro interativo:** suporta clique (*tap-to-move*), arraste com mouse ou dedo (*Pointer Events*), atalhos de teclado, inversão (`F`), marcações com botão direito (setas/casas), saldo material, barra de avaliação e barra WDL.
- **Linha de exploração:** clique em qualquer variação principal (PV) do Stockfish ou teste lances no meio da partida sem alterar o PGN original.
- **Análise em tempo real:** usa sessão Stockfish persistente com streaming progressivo e cancelamento automático ao trocar de posição.

### Revisão e fila de análise
- Enfileire partidas individuais ou todas as partidas não analisadas (priorizando as mais recentes). A fila sobrevive a reinícios e cede prioridade automaticamente quando você analisa manualmente no tabuleiro.
- Visualize gráfico de avaliação, momentos críticos, precisão individual (`cf-eval-v1`), ACPL, contagem de erros/blunders, relógios `[%clk]` e exporte **PGN anotado** sem modificar o PGN original.

### Player Intelligence
- Diagnóstico verificável baseado nas suas partidas pessoais analisadas: identifica 19 padrões enxadrísticos (peças penduradas, garfos, cravadas, espetos, ataques descobertos, mates perdidos, finais, gestão de tempo, conversão e defesa), mantendo ratings Chess.com e Lichess estritamente separados e exibindo cobertura de análise e IC 95% de Wilson.
- Clique em qualquer evidência para abrir a posição exata diretamente na tela de **Revisão**.

### Aberturas e Repertório (`Opening Intelligence`)
- Explorador local com identificação por sequência e **transposições** sobre a base oficial CC0 `lichess-org/chess-openings` (3.865 linhas).
- Crie repertórios separados de Brancas e Pretas em grafo persistente (unificando transposições), importe/exporte PGN com variantes aninhadas `(...)` e treine com repetição espaçada **FSRS-5**.

### ChessForge Academy e Treinador Adaptativo
- **Academia:** importe subconjuntos locais (`.csv`/`.csv.zst`) ou remotos da base **Lichess Puzzles CC0**, gere exercícios a partir dos seus próprios erros (auditados por 7 critérios de qualidade) e pratique nos laboratórios de **Tática**, **Cálculo sem mover peças**, **Finais**, **Defesa**, **Conversão** e **Prática vs. Stockfish**.
- **Treinador Adaptativo:** configure seu tempo diário, dias de treino, modalidade foco e próximo torneio para receber rotinas diárias, semanais e marcos mensais baseados nas suas evidências reais (sem promessas artificiais de ganho de rating).

### Preparação Competitiva Pro
- **Banco Profissional:** clique em **Indexar incrementalmente** e busque por posição exata (FEN), estrutura de peões, sequência de lances (SAN ou UCI), abertura/ECO e busca textual ultrarrápida via **SQLite FTS5**.
- **Torneios:** cadastre seu torneio, acompanhe o plano pré-torneio em 6 frentes e registre a revisão pós-rodada.
- **Adversários:** cadastre adversários e importe partidas públicas deles estritamente isoladas (`opponent`), gerando relatórios por cor/modalidade com tamanho da amostra e aviso de incerteza.
- **Engines UCI e Syzygy:** no Windows, configure múltiplas engines UCI para comparar posições ou fazer sparring com `UCI_Elo` / `Skill Level`; em **Syzygy**, aponte pastas locais com pacotes compactos (ex.: 3–5 peças) e consulte posições diferenciando WDL, DTZ, Mate e Regra dos 50 lances.
- **Relatórios:** gere e exporte relatórios em Markdown, HTML ou JSON com data, filtros, cobertura, metodologia e procedência dos dados.

---

## 3. Backup Portátil e Intercâmbio Windows ↔ Android
Em **Configurações → Backup Portátil e Intercâmbio (`cf-backup-v1`)**:
1. **Exportar:** ative a criptografia opcional com senha (**Argon2id + XChaCha20-Poly1305**) e gere um arquivo `.cfbackup`. O caminho local do Stockfish e credenciais nunca são exportados.
2. **Importar / Mesclar / Restaurar:** abra o `.cfbackup` no dispositivo de destino, revise a prévia verificada por **SHA-256**, escolha **Mesclar (recomendado)**, **Importar apenas novos** ou **Restaurar completo** (que grava snapshot `.pre-restore.bak` automático) e marque a confirmação explícita antes de aplicar.
