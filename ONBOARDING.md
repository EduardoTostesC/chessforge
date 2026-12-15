# Onboarding Personalizado — ChessForge (`ONBOARDING.md`)

> **Versão:** `1.0.0-rc.4` (SQLite `v19`)  
> **Componentes principais:** `src/components/OnboardingWizard.tsx`, `src-tauri/src/onboarding.rs`, `src-tauri/migrations/019_onboarding_goals_and_training.sql`

---

## 1. Objetivo e Comportamento no Primeiro Acesso

O onboarding do ChessForge personaliza o plano semanal e o **Treino de hoje** sem cadastro online obrigatório e 100% offline:

- **Perfil novo (sem partidas nem sessões anteriores):** abre automaticamente a sequência progressiva de boas-vindas ao iniciar.
- **Usuário já existente (com histórico ou progresso):** **nunca apaga nem sobrescreve dados**; exibe um convite discreto e não destrutivo na tela **Início** (*"Crie seu plano de treinamento personalizado"*) e um atalho permanente em `Configurações → Aparência e experiência → Editar plano inicial e metas`.
- **Exploração livre imediata:** o botão *"Explorar o aplicativo primeiro"* permite usar todo o aplicativo sem concluir o questionário na hora.

---

## 2. Sequência das 11 Etapas (Uma Decisão Principal por Tela)

| Etapa | Título | Dados coletados | Opcional / Pulável |
| --- | --- | --- | --- |
| 1 | Boas-vindas | Escolha entre *"Criar meu treinamento"* ou *"Explorar o aplicativo primeiro"* | Sim |
| 2 | Objetivos | 1 objetivo principal + objetivos secundários + campo livre *"Outro objetivo"* | Não |
| 3 | Experiência e nível | *Nunca joguei*, *Regras básicas*, *Iniciante*, *Intermediário*, *Avançado*, *Competitivo* ou *Não sei meu nível* | Não |
| 4 | Rating atual | Ratings separados por plataforma (`Chess.com`, `Lichess`, `FIDE`, `CBX`, `Clube`, `Outra`) e modalidade (`Bullet`, `Blitz`, `Rápidas`, `Pensadas`, `Diárias`, `Táticas`), com indicação provisório/estabelecido ou *"Não possuo / Não sei"* | Sim |
| 5 | Metas | Metas de curto (3 meses), médio (6 meses) e longo prazo (12 meses) com prazos editáveis + objetivos práticos sem rating | Sim |
| 6 | Modalidades prioritárias | *Todas*, *Blitz*, *Rápidas*, *Pensadas*, *Bullet (opcional)* ou *Ainda não tenho preferência* | Não |
| 7 | Disponibilidade | Presets (15 min a 4 h), duração individual por dia da semana, marcação explícita de **Dias de descanso**, horário preferido, sessão máxima e rotina variável | Não |
| 8 | Preferências de estudo | Exercícios, lições, livros, partidas comentadas, análise de partidas, repetição, simulações ou combinação | Sim |
| 9 | Preparação competitiva | Cadastro opcional de campeonato integrado diretamente à tabela existente `tournaments` (sem duplicação) | Sim |
| 10 | Diagnóstico inicial | 3–4 posições reais validadas em tabuleiro interativo (sem gerar rating oficial) | Sim |
| 11 | Seu plano está pronto | Resumo visual humano (objetivo, nível, modalidade, horas semanais, áreas e próximo marco) + CTA *"Começar meu treinamento"* | — |

---

## 3. Persistência, Rascunho e Isolamento por Perfil

- Cada avanço salva rascunho automaticamente em `onboarding_profiles` (chave `profile_key`, isolando perfis distintos).
- Fechar o aplicativo no meio do questionário retoma da última etapa salva.
- Editar respostas posteriormente em `Configurações` ou `Treinador pessoal → Ajustar plano` preserva todo o histórico de ratings, metas anteriores e sessões concluídas.
