# Pesquisa de UX e Princípios de Design — ChessForge (`UX_RESEARCH.md`)

> **Última atualização:** 2026-12-15 (Prompt 19 — `1.0.0-rc.4`)  
> **Transparência metodológica:** Este documento distingue explicitamente (1) **pesquisa documental em referências públicas**, (2) **avaliação heurística interna do código e telas do ChessForge v1.0.0-rc.3**, (3) **feedback real do proprietário do projeto** e (4) **testes formais com grupo externo de usuários** (ainda não realizados nesta fase e explicitamente registrados como pendentes). Nenhum estudo, entrevista ou métrica de usuário fictícia foi fabricada.

---

## 1. Síntese do Feedback Real do Proprietário (Evidência Direta)

Durante o uso real do ChessForge `v1.0.0-rc.3` no Windows e tentativa de abertura no Android, o proprietário relatou cinco dores centrais:

1. **Bloqueador P0 no Android:** o aplicativo encerrava imediatamente ao abrir ("ChessForge parou"), impedindo qualquer uso mobile. *(Causa raiz forense confirmada via `adb logcat`: R8 removeu `SerializationFeature.values()` no build release sem `proguard-android-optimize.txt` — detalhado em [ANDROID_CRASH_REPORT.md](ANDROID_CRASH_REPORT.md)).*
2. **Excesso de termos técnicos na superfície:** siglas e parâmetros internos como `RD ±220`, `FSRS-5`, `CPL`, `ACPL`, `WDL`, `MultiPV`, `NNUE`, `NPS`, `DTZ`, `FTS5`, `UCI`, `SQLite` e `Pipeline Editorial` apareciam em telas cotidianas de estudo.
3. **Poluição visual e carga cognitiva elevada:** múltiplas seções, estatísticas, botões administrativos e explicações técnicas competiam simultaneamente com o tabuleiro e com a ação principal.
4. **Ausência de jornada personalizada desde o primeiro acesso:** o aplicativo precisava conhecer objetivos, nível, rating(s) por plataforma/modalidade, metas de prazo, disponibilidade semanal e preferências de aprendizado para montar automaticamente um plano realista.
5. **Experiência pouco acolhedora e pouco lúdica:** necessidade de uma navegação natural, limpa, clara e motivadora (como referências consolidadas de aprendizado de xadrez, preservando identidade própria ChessForge e sem copiar layouts ou ativos proprietários).

---

## 2. Pesquisa Documental e Referências Públicas de Engenharia de Produto

### 2.1 Heurísticas de Usabilidade e Divulgação Progressiva (Nielsen Norman Group)
- **Correspondência entre o sistema e o mundo real (Heurística #2):** o produto deve falar a língua do jogador de xadrez (*"Rating de táticas"*, *"Revisão espaçada"*, *"Precisão"*, *"Linhas alternativas"*), e não a língua do banco de dados ou da estatística interna (*"RD ±220"*, *"FSRS-5"*, *"FTS5"*, *"ACPL"*).
- **Design estético e minimalista (Heurística #8):** cada unidade extra de informação compete com as unidades relevantes e reduz sua visibilidade relativa. Na prática: o tabuleiro, o objetivo do exercício/estudo e a próxima ação devem dominar o campo visual.
- **Divulgação progressiva (*Progressive Disclosure*):** separar rigorosamente a interface em camadas — **Essencial** (sempre visível para executar a tarefa), **Complementar** (contexto imediato após uma ação), **Avançada** (sob demanda via opção *"Mostrar informações técnicas avançadas"* ou painéis expansíveis) e **Administrativa/Diagnóstico** (em Configurações).

### 2.2 Diretrizes Android, Material Design 3 e Acessibilidade (WCAG 2.2)
- **Alvos de toque (Android Developers / Material 3 / WCAG 2.2 SC 2.5.8):** controles interativos em telas sensíveis ao toque devem oferecer área clicável mínima confortável de **48×48 dp** (`≥ 44–48 px` CSS), evitando botões densos demais ao redor do tabuleiro.
- **Navegação adaptativa (Material 3):** em smartphones, utilizar navegação inferior enxuta (até 5 destinos principais: *Início*, *Treinar*, *Analisar*, *Estudar*, *Mais*) com folha inferior (*bottom sheet*) bem organizada e *padding* seguro (`env(safe-area-inset-bottom)`) para que a barra jamais cubra o conteúdo.
- **Contraste e movimento reduzido (WCAG 2.2 AA — SC 1.4.3, 1.4.11, 2.3.3):** manter contraste ≥ 4.5:1 para texto normal, ≥ 3:1 para elementos gráficos/foco visível em ambos os temas (claro e escuro), e oferecer preferência explícita para reduzir animações.

### 2.3 Princípios Pedagógicos de Plataformas de Xadrez (Estudo Funcional, Sem Cópia)
- **Fluxo focado na ação (referência conceitual: suporte público do Chess.com para Puzzles e lições):**
  - Tela inicial orientada à ação imediata (*"Treino de hoje"*, *"Continuar de onde parou"*, atalhos diretos para táticas/análise/lições).
  - Feedback visual imediato, encorajador e claro ao resolver exercícios, mantendo soluções ocultas até a tentativa.
  - Linguagem natural para evolução do jogador (ex.: indicar que o nível tático ainda está sendo estimado nas primeiras tentativas, em vez de expor desvio padrão estatístico).
- **Ergonomia de estudo e revisão (referência conceitual: Lichess e Chessable):**
  - Tabuleiro grande, limpo e prioritário tanto no desktop quanto no mobile.
  - Revisão espaçada operando nos bastidores: o usuário vê *"Revisões de hoje"* e *"Próxima revisão"*, não fórmulas ou nomes internos de algoritmo.
  - **Gamificação estritamente pedagógica:** sequências que respeitam dias de descanso configurados pelo jogador, metas semanais realistas e marcos ligados a aprendizado real — sem punições manipulativas, sem moedas artificiais e com opção para ocultar elementos de gamificação.

---

## 3. Avaliação Heurística do ChessForge `v1.0.0-rc.3` (Achados Concretos)

| Tela / Módulo | Achado concreto no código (`v1.0.0-rc.3`) | Heurística violada | Direção de solução (`v1.0.0-rc.4`) |
| --- | --- | --- | --- |
| `TacticalAcademyView.tsx` | Exibia `RD ±220` diretamente sob o rating tático, `FSRS-5` na faixa de KPIs, e título ARIA/abas `Tactical Academy` / `12 Modos`. | Correspondência com o mundo real; Minimalismo | Modo Simples (padrão) exibe *"Rating de táticas"* + nota natural (*"Seu nível ainda está sendo estimado"* quando há poucas amostras) e *"Revisões pendentes"*. `RD` e `FSRS-5` vão para o Modo Avançado. |
| `AdaptiveCoachView.tsx` | Título em inglês (`ChessForge Adaptive Coach`), referências a `Tauri/SQLite` e `FSRS-5` na tela principal; sem fluxo de *Treino de hoje* conectado a metas/disponibilidade por dia. | Correspondência com o mundo real; Flexibilidade | Evoluir para **Treinador pessoal** com abas claras: **Treino de hoje**, **Rotina semanal**, **Minha evolução** e **Ajustar plano**, integradas ao onboarding e às metas reais. |
| `OverviewView.tsx` | Dois cards genéricos sem saudação contextual, sem bloco dedicado ao **Treino de hoje** nem convite de personalização inicial. | Visibilidade do status; Eficiência | Priorizar **Treino de hoje**, **Continuar de onde parou**, metas/evolução resumida e banner não destrutivo de personalização/onboarding. |
| `PlayerIntelligence.tsx` | Título em inglês (`ChessForge Player Intelligence`) e sigla `ACPL` sem tradução direta em tabelas e badges. | Correspondência com o mundo real | Renomear para **Diagnóstico do jogador**, substituir `ACPL` por *"Perda média por lance"* no Modo Simples e manter `ACPL` no Modo Avançado. |
| `App.tsx` / `ChessForgeLibraryView.tsx` / `StrategyAcademyView.tsx` | Rótulos `Busca Posicional & FTS5`, `Pipeline Editorial`, `SAN ou UCI`, `SQLite local` visíveis no fluxo principal. | Minimalismo; Clareza | Substituir por *"Busca avançada de posições"*, *"Gerenciar conteúdo"*, *"Mova no tabuleiro ou digite o lance"* e esconder jargão técnico no Modo Simples. |
| `SettingsView.tsx` | 5 abas sem a preferência global **"Mostrar informações técnicas avançadas"** nem acesso direto para revisar onboarding, metas ou disponibilidade. | Controle e liberdade do usuário | Adicionar controle persistente **"Mostrar informações técnicas avançadas"** (desativado por padrão), controles de acessibilidade/gamificação e atalho não destrutivo para editar plano/onboarding. |

---

## 4. Decisões de Arquitetura de UX Adotadas na Versão `1.0.0-rc.4`

1. **Modo Simples por padrão + Modo Avançado opcional:** preferência global persistida no SQLite (`show_advanced_technical = false` por padrão), centralizada em `PreferencesContext` e `src/domain/terminology.ts`.
2. **Onboarding progressivo em 10 etapas curtas:** uma decisão principal por tela, barra de progresso, botões *Voltar* e *Pular*, salvamento automático de rascunho no SQLite, funcionamento 100% offline, diagnóstico inicial opcional usando exercícios reais validados e convite não destrutivo para usuários já existentes.
3. **Treino de hoje + Minha evolução:** transformação do plano semanal em tarefas concretas com abertura direta no módulo real (Táticas, Aberturas, Meio-jogo, Finais, Livros, Revisão de partidas, Campeonatos), orçamento real de minutos por dia da semana (incluindo dias de descanso) e gráficos de rating estritamente separados por plataforma e modalidade.
4. **Preservação integral das funcionalidades:** nenhum módulo, filtro, ferramenta de engine, tablebase Syzygy, backup criptografado ou fluxo editorial foi removido — apenas organizado em camadas adequadas (mapeado em [UX_FEATURE_MIGRATION.md](UX_FEATURE_MIGRATION.md)).

---

## 5. Limites e Próximos Passos de Validação com Usuários Reais

- **Validado até aqui:** pesquisa documental em diretrizes públicas, avaliação heurística de todas as 14 telas, feedback direto do proprietário e testes automatizados de interface (desktop e viewports mobile) + teste nativo em emulador Android.
- **Ainda pendente (próxima rodada com pessoas reais):** testes moderados com jogadores de diferentes faixas (iniciante, intermediário e competitivo) em smartphones Android físicos e computadores Windows, utilizando o roteiro estruturado em [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md).
