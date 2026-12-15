# Guia de Terminologia e Modo Simples vs. Avançado (`TERMINOLOGY_GUIDE.md`)

> **Última atualização:** 2026-12-15 (Prompt 19 — `1.0.0-rc.4`)  
> **Objetivo:** Garantir que o ChessForge se comunique em **português brasileiro natural, claro e enxadrístico** por padrão (**Modo Simples**), mantendo todas as métricas especializadas, siglas estatísticas e parâmetros internos acessíveis sob demanda quando o usuário ativar **"Mostrar informações técnicas avançadas"** em `Configurações → Aparência e experiência`.

---

## 1. Regra de Ouro: Linguagem do Jogador vs. Jargão Técnico Interno

O ChessForge adota uma preferência global persistida no banco local SQLite (`application_settings.show_advanced_technical`, **desativada por padrão**):

- **Modo Simples (`showAdvancedTechnical = false` — Padrão):**
  - Fala diretamente com o jogador de xadrez em português natural.
  - Preserva **100% dos termos legítimos do xadrez** (ex.: *cravada*, *garfo*, *ataque descoberto*, *oposição*, *zugzwang*, *triangulação*, *profilaxia*, *estrutura de peões*, *transposição*, *variante*, *xeque-mate*, *afogamento*).
  - Preserva **informações essenciais de aprendizado e análise** (avaliação da posição, diferença de avaliação antes e depois do lance, precisão da partida e do lance, classificação dos lances, erros críticos, relógios, progresso de metas).
  - Oculta siglas estatísticas, nomes de algoritmos internos, formatos de banco/protocolo e rótulos em inglês que poluem o estudo diário.
- **Modo Avançado (`showAdvancedTechnical = true` — Opcional):**
  - Libera siglas, parâmetros internos e painéis expansíveis técnicos nos locais pertinentes (`RD`, `FSRS-5`, `CPL`, `ACPL`, `WDL`, `MultiPV`, `NNUE`, `NPS`, `DTZ`, `FTS5`, `UCI`, detalhes do esquema de banco).
  - Mesmo no Modo Avançado, detalhes secundários continuam organizados em seções expansíveis para evitar poluição visual.

---

## 2. Tabela Oficial de Mapeamento (Modo Simples → Modo Avançado)

| Termo técnico / inglês (evitar no Modo Simples) | Apresentação no Modo Simples (padrão) | Onde permanece disponível (Modo Avançado / Diagnóstico) |
| --- | --- | --- |
| `Rating tático adaptativo` + `RD ±220` | **Rating de táticas** + *"Seu nível ainda está sendo estimado"* (quando `RD ≥ 140`) ou *"Estimativa consolidada"* (quando `RD < 140`) | Exibe `RD ±valor` e número de amostras no Modo Avançado |
| `FSRS-5` / `Revisões FSRS-5` | **Revisão espaçada** / **Revisões pendentes** | Detalhes de estabilidade, dificuldade e intervalo no Modo Avançado |
| `ACPL` | **Perda média por lance** | Coluna/badge `ACPL` no Modo Avançado |
| `CPL` | **Perda em centipeões** | `CPL` nos detalhes técnicos do lance no Modo Avançado |
| `ΔW` | **Perda estimada de chance de vitória** *(em pontos percentuais)* | Fórmula e `ΔW` nos detalhes do lance |
| `WDL` | **Chance estimada (Vitória / Empate / Derrota)** | Distribuição bruta `WDL` e probes de tablebases no Modo Avançado |
| `MultiPV` | **Linhas alternativas** | Parâmetro `MultiPV` nas opções avançadas da análise |
| `NNUE` / `NPS` / `seldepth` | Oculto no Modo Simples | Painel expansível *"Detalhes técnicos da busca"* no Modo Avançado |
| `DTZ` | **Distância até conversão/mate** (somente na ferramenta de tablebases) | `WDL / DTZ` na aba de ferramentas avançadas de finais |
| `FTS5` / `Busca Posicional & FTS5` | **Busca avançada de posições** | Rótulo técnico de índice no Diagnóstico |
| `UCI` (em botões comuns) | **Motor local (Stockfish)** / **Formato de lance** | Configurações da engine e aba de motores no Modo Avançado |
| `SQLite` / `Tauri/SQLite` (em mensagens comuns) | **armazenamento local** / **no dispositivo** | `Configurações → Sobre e diagnóstico` |
| `ChessForge Tactical Academy` | **Táticas** / **Academia de Táticas** | — |
| `ChessForge Adaptive Coach` | **Treinador pessoal** | — |
| `ChessForge Player Intelligence` | **Diagnóstico do jogador** | — |
| `Opening Intelligence` | **Meu repertório** / **Análise de aberturas** | — |
| `Pipeline Editorial` / `Manifesto` / `Schema` | **Gerenciar conteúdo** / **Importar pacotes** | Área avançada de gerenciamento de conteúdo |
| `Capivarada` | **Erro grave** *(padrão profissional)* | Opcional via *"Usar 'Capivarada' no lugar de 'Erro grave'"* em Configurações |

---

## 3. Regras de Honestidade Estatística e Pedagógica

1. **Nunca confundir perda de chance de vitória (`winPctLoss`) com diferença de precisão percentual:** diferenças entre percentuais são apresentadas explicitamente em **pontos percentuais (p.p.)**, preservando precisão do lance e precisão da partida como métricas distintas.
2. **Nunca igualar escalas de rating diferentes:** ratings do Chess.com, Lichess, FIDE, CBX, clube/federação e o rating tático interno do ChessForge são exibidos **separadamente**, com plataforma, modalidade, fonte e data de referência.
3. **Nunca prometer atingimento de metas:** metas de curto, médio e longo prazo orientam a rotina semanal e marcos intermediários, sem inventar previsões garantidas de Elo.
4. **Sinalizar baixa amostragem com clareza:** quando houver poucas partidas ou poucos exercícios resolvidos, o sistema informa explicitamente que a estimativa ainda está em formação.

---

## 4. Centralização no Código e Verificação Automatizada

- **Preferência persistida:** `application_settings.show_advanced_technical` (SQLite v19, padrão `0`) + `PreferencesContext` (`src/context/PreferencesContext.tsx`).
- **Formatadores e dicionário centralizado:** `src/domain/terminology.ts`.
- **Testes automatizados obrigatórios:**
  - Testes unitários Vitest (`src/domain/terminology.test.ts`) validam formatação no Modo Simples vs. Modo Avançado e a ausência de siglas técnicas vazadas no Modo Simples.
  - Testes Playwright E2E verificam que telas principais (Início, Treino de hoje, Táticas, Treinador pessoal, Diagnóstico, Configurações) **não exibem** `RD ±`, `FSRS-5`, `ACPL`, `FTS5`, `NNUE` ou `Pipeline Editorial` quando *"Mostrar informações técnicas avançadas"* está desativado, e passam a exibir detalhes avançados quando ativado.
