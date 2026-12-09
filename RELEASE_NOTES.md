# Notas de Lançamento — ChessForge `v1.0.0-rc.3`

**Data:** `2026-12-09` · **Tipo:** Pré-lançamento (`Release Candidate` para testes reais em Windows x64 e Android `arm64-v8a`) · **Schema SQLite:** `v18` (`WAL + FTS5`) · **Android `versionCode`:** `1000003`

---

## Principais Novidades e Correções da `v1.0.0-rc.3`

### 1. Correção Crítica da Engine em Variantes na Revisão (`Etapa 18.1`)
- **Corrigido o bug da barra de avaliação congelada/invertida em `0,1`:** ao movimentar peças para explorar variantes dentro da **Revisão de Partida**, o ChessForge agora entra em **Modo Exploração de Variante**, dispara nova análise ao vivo no **Stockfish 19** (com histórico completo desde a raiz), atualiza a `EvalBar` progressivamente com sinal correto e exibe as melhores continuações clicáveis da posição alternativa.
- **Separação rigorosa de contextos:** a avaliação, precisão e classificação históricas da partida original nunca mais vazam para lances hipotéticos da variante, e setas de recomendação são sempre validadas contra a posição exibida. Ao clicar em **Voltar à partida**, o contexto histórico original é restaurado integralmente.
- **Controlador compartilhado e proteção contra corridas (`useInteractiveAnalysis` + `WhiteEval`):** identidade única global de requisição, descarte de respostas obsoletas fora de ordem, detecção exata de xeque-mate/empate, proteção em trocas rápidas de partida e compatibilidade total com o Stockfish 19 embarcado no Windows e no Android ([ENGINE_REGRESSION_REPORT.md](ENGINE_REGRESSION_REPORT.md)).

### 2. Refinamento Visual, Navegação por Intenção e Experiência Mais Limpa (`Etapas 18.2–18.4`)
- **Navegação reorganizada por objetivo do jogador:** barra lateral desktop agrupada em **Início**, **Jogar e Analisar** (*Análise*, *Minhas partidas*), **Treinar**, **Estudar**, **Evoluir** e **Preferências**, sem itens futuros poluindo o menu; nova barra mobile Android (**Início**, **Treinar**, **Analisar**, **Estudar**, **Mais**) com gaveta categorizada e safe-area.
- **Visão Geral orientada à ação:** foco em *Continuar de onde parou*, *Treinamento recomendado*, *Treinar e estudar agora*, *Sua evolução* e *Partidas recentes* (com botão direto **Revisar**).
- **Métricas claras e divulgação progressiva:** substituição de siglas isoladas (`ΔW`, `CPL`, `ACPL`, `MultiPV`) por descrições claras em português (`Avaliação antes/depois`, `Mudança na avaliação`, `Precisão do lance`, `Perda estimada de chance de vitória` em `p.p.`, `Erro grave` como padrão + opção informal `Capivarada` em **Configurações → Treinamento e linguagem**), detalhes técnicos recolhidos em `<details>`, **Configurações em 5 categorias** e **Modo de concentração** na Análise e na Revisão.
- **Todas as 14 áreas e funcionalidades preservadas** ([UX_FEATURE_MIGRATION.md](UX_FEATURE_MIGRATION.md)).

### 3. Correções de Empacotamento e CI/CD Android/Release
- Corrigida falha do `android-actions/setup-android@v3` no GitHub Actions (pacote legado `tools`) e endurecido o pipeline de release (permissões mínimas, verificação de assinatura/ABI/ausência de `.exe` e checagem `sha256sum -c`).
- Definido `versionCode = 1000003` explícito no Android para atualização limpa sobre a `1.0.0-rc.2`.

---

## Como Instalar (Tudo-em-Um — Stockfish 19 + 13 Livros Inclusos)

### Windows x64
1. Baixe `ChessForge-v1.0.0-rc.3-windows-x64-setup.exe` (**Instalador NSIS**, `78,06 MiB`) ou `ChessForge-v1.0.0-rc.3-windows-x64-portable.zip` (**Portátil**, `86,84 MiB`).
2. *(Opcional)* Verifique o hash em `SHA256SUMS.txt`.
3. Se o SmartScreen aparecer (binário RC sem certificado Authenticode comercial), clique em **Mais informações → Executar assim mesmo**.
4. Abra o ChessForge: o **Stockfish 19 embarcado** já vem pronto no primeiro clique.

### Android (`arm64-v8a`)
1. Baixe `ChessForge-v1.0.0-rc.3-android-arm64-v8a-debug.apk` (**APK otimizado `--release` com assinatura de teste**, `89,67 MiB`, `versionCode 1000003`).
2. Permita **Instalar apps desconhecidos**, toque no APK e instale.
3. Abra o ChessForge: `libstockfish.so` (Stockfish 19) e os 13 livros iniciais já estão inclusos e funcionam offline.

---

## Limitações Conhecidas

- Assinatura Authenticode (Windows), keystore de produção (Android) e arquivo `LICENSE` raiz aguardam definição antes da promoção para `1.0.0` estável.
- A validação presencial em smartphone Android físico permanece sob responsabilidade do proprietário ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)).
