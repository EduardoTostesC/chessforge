# Currículo Oficial — Academia Profissional ChessForge

Este documento define a arquitetura curricular da **Academia Profissional ChessForge**, projetada para levar o jogador dos fundamentos até a preparação competitiva avançada, 100% offline-first, com procedência explícita e verificação real de domínio.

---

## 1. Estrutura de Navegação Obrigatória (13 Módulos)

A interface não concentra o aprendizado em uma aba genérica única. Cada domínio possui espaço próprio integrado aos dados reais do jogador:

| Módulo | Rota / Identificador | Prioridade | Integração Principal |
| --- | --- | --- | --- |
| **Visão geral** | `overview` | — | Atalhos dos 4 domínios prioritários, diagnóstico, estudo salvo, banco local e engine |
| **Táticas** | `tactics` | **Prioritário** | Currículo de Táticas (`cf-core-tactics`) + Laboratório de Tática, Cálculo sem mover peças, Erros das próprias partidas e Lichess CC0 |
| **Aberturas** | `openings` | **Prioritário** | Explorador ECO com transposições (`lichess-org/chess-openings` CC0), Repertório persistente FSRS-5 + Currículo de Aberturas (`cf-core-openings`) |
| **Meio-jogo** | `middlegame` | — | Currículo de Meio-jogo (`cf-core-middlegame`) + Laboratório de Defesa e Conversão de Vantagens |
| **Finais** | `endgames` | **Prioritário** | Currículo de Finais (`cf-core-endgames` + opcional `cf-opt-specialist-endgames`) + Laboratório de Finais + Tablebases Syzygy local |
| **Biblioteca** | `library` | — | Gerenciador de pacotes `cf-edu-pack-v1` (instalar/desinstalar/importar/exportar), Avaliação Diagnóstica Inicial e procedência editorial |
| **Campeonatos** | `tournaments` | **Prioritário** | Planos pré-torneio, Preparação contra adversários, Multi-Engine UCI, Relatórios exportáveis + Currículo de Campeonatos (`cf-core-tournaments`) |
| **Análise** | `analysis` | — | Estúdio de análise interativo com Stockfish UCI local, barra de avaliação e histórico com variantes temporárias |
| **Banco de partidas** | `catalog` | — | Catálogo SQLite offline + Busca Posicional (Zobrist/estrutura de peões/sequência de lances) e SQLite FTS5 |
| **Treinador pessoal** | `coach` | — | Plano adaptativo (diário/semanal/mensal) + Player Intelligence (diagnóstico estatístico de partidas reais) |
| **Revisões** | `reviews` | — | Revisão lance a lance com fila Stockfish + Fila de Retenção Espaçada FSRS-5 das lições curriculares |
| **Integrações** | `integrations` | — | Sincronização incremental pública de Chess.com e Lichess |
| **Configurações** | `settings` | — | Tema claro/escuro, motor Stockfish, políticas térmicas mobile e Backup Portátil `cf-backup-v1` |

---

## 2. Progressão por Níveis

Todos os 5 domínios curriculares organizam seus cursos em **4 níveis nucleares**, com suporte modular ao **5º nível (Especialista)** quando justificado pelo aprofundamento técnico:

1. **Básico (`basic`)**: reconhecimento de padrões fundamentais, segurança do rei, princípios da abertura, oposição em finais de peões e rotina de primeiros torneios.
2. **Intermediário (`intermediate`)**: cálculo de variantes forçadas (desvio, sobrecarga, mate no corredor), transposições de aberturas, estruturas de peões (IQP), Philidor/Lucena e gestão de tempo.
3. **Avançado (`advanced`)**: ataques descobertos decisivos, revisão de erros, repertório estrutural com desvios críticos, ataque ao rei, bispo vs. cavalo com prática contra engine e preparo honesto contra adversários.
4. **Competitivo (`competitive`)**: profilaxia tática sob pressão, gestão de novidades teóricas, defesa técnica e conversão, leitura de WDL/DTZ Syzygy com regra dos 50 lances e ciclo completo pré/pós-torneio.
5. **Especialista (`specialist`, pacote opcional `cf-opt-specialist-endgames`)**: triangulação em zugzwang mútuo e construção de fortalezas teóricas — entregue como pacote opcional para controle de armazenamento no Android e no Windows.

> **Acesso Livre Garantido:** pré-requisitos curriculares e o resultado da Avaliação Diagnóstica Inicial são **estritamente orientativos**. Nenhum nível ou curso é bloqueado contra acesso voluntário do jogador.

---

## 3. Catálogo Curricular Inicial Verificado (100% pt-BR Original)

Todos os pacotes abaixo residem em [src-tauri/src/education/builtin_packs.rs](src-tauri/src/education/builtin_packs.rs) e passam automaticamente por auditoria estrutural, SHA-256 e legalidade de xadrez via `cozy-chess`:

| Pacote (`packageId`) | Domínio | Níveis | Tipo | Cursos / Lições | Atividades |
| --- | --- | --- | --- | --- | --- |
| `cf-core-tactics` | Táticas | Básico → Competitivo | Núcleo (instalado) | 4 cursos · 4 lições | Garfo, cálculo forçado, ataque descoberto, profilaxia + provas inéditas |
| `cf-core-openings` | Aberturas | Básico → Competitivo | Núcleo (instalado) | 4 cursos · 4 lições | Princípios, transposições, treino de repertório, preparação competitiva |
| `cf-core-middlegame` | Meio-jogo | Básico → Competitivo | Núcleo (instalado) | 4 cursos · 4 lições | Atividade de peças, IQP/postos avançados, ataque ao rei, defesa técnica |
| `cf-core-endgames` | Finais | Básico → Competitivo | Núcleo (instalado) | 4 cursos · 4 lições | Oposição/casas-chave, Philidor/Lucena, bispo vs. cavalo (engine), Syzygy WDL/DTZ |
| `cf-core-tournaments` | Campeonatos | Básico → Competitivo | Núcleo (instalado) | 4 cursos · 4 lições | Rotina de torneio, gestão de tempo, estudo de adversários, ciclo competitivo |
| `cf-opt-specialist-endgames` | Finais | Especialista | **Opcional** (sob demanda) | 1 curso · 1 lição | Triangulação em zugzwang mútuo e fortalezas teóricas |

---

## 4. Os 12 Tipos Pedagógicos de Atividade

Todas as 12 modalidades pedagógicas definidas no domínio (`EduActivityKind` em [src-tauri/src/education/schema.rs](src-tauri/src/education/schema.rs)) estão cobertas e validadas no currículo:

1. `theory_lesson` — Lição teórica conceitual estruturada
2. `interactive_demo` — Demonstração interativa no tabuleiro
3. `move_choice` — Escolha de lance no tabuleiro com suporte a alternativas equivalentes
4. `threat_identification` — Identificação explícita de ameaças adversárias
5. `variant_calculation` — Cálculo de sequências multi-lances forçadas
6. `position_evaluation` — Avaliação posicional comparativa
7. `strategic_plan` — Seleção de plano estratégico de médio/longo prazo
8. `repertoire_drill` — Treino de lances de repertório de abertura
9. `annotated_game` — Estudo guiado de partida comentada (PGN validado)
10. `engine_practice` — Prática técnica direcionada contra engine com força calibrada
11. `mastery_exam` — Prova de domínio em posição inédita (`is_unseen = true`, dicas bloqueadas)
12. `error_review` — Revisão corretiva baseada em erros típicos e padrões reais
