# Roadmap — ChessForge

Planejamento evolutivo do ChessForge: o que já foi entregue até a baseline estabilizada **0.4.1**, o que ainda falta em cada fase e a estratégia de expansão para **Mobile (Android e iOS)**.

Consulte [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) para o estado verificado da entrega atual, [AUDIT_REPORT.md](AUDIT_REPORT.md) para a auditoria técnica da `0.4.1` e [MOBILE.md](MOBILE.md) para a arquitetura planejada da versão mobile.

---

## Visão geral das fases

| Fase | Entrega principal | Situação atual | Versão / Marco |
| --- | --- | --- | --- |
| **1. Fundação** | Aplicativo local Windows, SQLite WAL, navegação, tabuleiro, PGN/FEN, análise UCI de posição e build NSIS | **Concluída** (~98%; pendente apenas validação NSIS em máquina limpa) | `v0.1.0` → `v0.4.0` |
| **2. Importação e análise** | Perfis locais, múltiplas contas, histórico pessoal completo Chess.com/Lichess, normalização de ritmos, banco com filtros/ordenação + **análise lance a lance, gráficos, classificação de falhas e precisão** | **Em andamento** (~80% entregue) | `v0.2.0` → `v0.5.0` |
| **3. Academia** | Banco incremental de puzzles CC0, tática, cálculo, biblioteca curricular, cursos, meio-jogo, finais e exercícios das próprias partidas | **Não iniciada** (0%) | `v0.6.0` |
| **4. Aberturas e revisão** | Explorador ECO, repertório, árvore de variantes persistente, transposições, revisão espaçada FSRS e partidas de referência | **Inicial** (~10%: exploração temporária e badges/busca ECO) | `v0.7.0` |
| **5. Treinador adaptativo** | Diagnóstico baseado em amostras reais, recomendações explicáveis, plano de treinamento, calendário e relatórios | **Não iniciada** (0%) | `v0.8.0` |
| **6. Ferramentas profissionais** | Banco avançado (busca posicional/FTS5/ordenação), múltiplas engines, tablebases Syzygy, preparação de torneios, backup e IA opcional | **Inicial** (~5%: busca multi-termo sem acentos e filtros básicos) | `v0.9.0` |
| **7. Versão Mobile (Android e iOS)** | Aplicativo mobile local-first em Tauri 2 Mobile, tabuleiro e UX táteis, engine adaptada para mobile, sincronização offline e intercâmbio portátil de dados | **Planejada** (0%; núcleo domínio/Rust já desacoplado para reuso) | `v0.10.0` |
| **8. Lançamento** | Auditoria final, qualidade, desempenho, testes em Windows 10/11 e dispositivos reais, inventário completo de licenças, assinatura de código e empacotamento | **Parcial** (~30%: CI Windows, auditorias de segurança e testes automatizados em vigor) | `v1.0.0` |

---

## Detalhamento: o que já foi feito vs. o que ainda resta

### Fase 1 — Fundação *(Concluída)*
- [x] Aplicativo desktop Windows x64 em Tauri 2 + React + TypeScript + Rust, integralmente em português brasileiro.
- [x] Persistência local SQLite em modo WAL com migrações transacionais (`PRAGMA user_version`), sessão salva, orientação e temas claro/escuro.
- [x] Tabuleiro clássico com peças Staunton vetoriais SVG, clique, arraste na casa inteira, promoção acessível, roque, *en passant* (com anel de captura), xeque-mate, empate, inversão (`F`) e destaque de último lance.
- [x] Importação e exportação de PGN (exigindo `SetUp "1"` com `FEN`) e FEN, com cópia rápida e proteção por `ErrorBoundary`.
- [x] Integração local com Stockfish via UCI, validação independente em Rust (`cozy-chess`), histórico completo de lances (`position fen ... moves ...`), perfis de busca, `MultiPvTracker`, posições terminais (`mate 0`/`cp 0`) e cancelamento.
- [x] Workflow GitHub Actions Windows x64 (`.github/workflows/windows.yml`) separado em compilação e empacotamento NSIS com dupla validação criptográfica (`scripts/prepare-nsis-tools.ps1`).
- [ ] Validação manual da instalação/desinstalação NSIS e WebView2 da `v0.4.1` em máquina Windows limpa.

### Fase 2 — Importação e análise *(Em andamento — foco do próximo marco `v0.5.0`)*
- [x] Banco local de partidas (migrações v2–v6) com importação PGN em lotes via Web Worker, contagem exata em bytes UTF-8, recuperação de erros no stream, deduplicação SHA-256 segura para revanches no mesmo dia preservando o PGN original e tombstones restauráveis (`deleted_game_sources`).
- [x] Perfis locais de jogadores com vínculo persistente de múltiplas contas Chess.com e Lichess, detecção automática da cor do usuário, separação explícita entre partidas pessoais, de referência e de adversários e reconciliação automática ao alterar contas.
- [x] Sincronização pública completa, incremental, reconciliação de partidas antigas e atualização opcional ao abrir (`sync_on_startup`), com histórico persistido (`sync_runs`), retomada de execuções interrompidas, registro de partidas rejeitadas com nova tentativa (`sync_rejected_games`) e priorização de Clássicas, Rápidas e Blitz mantendo todos os ritmos.
- [x] Normalização transparente de modalidades (`Classical`, `Rapid`, `Blitz`, `Bullet`, `UltraBullet`, `Correspondence`, `Unknown`) e controles de tempo simples/compostos OTB (preservando valores brutos, origem e metodologia), extração de aberturas, motivos de término, URLs e relógios `[%clk ...]`.
- [x] Filtros combináveis no catálogo (perfil, conta, propriedade, plataforma, modalidade, período, resultado absoluto e relativo ao jogador, cor, rating, abertura/ECO, adversário e status de análise) e ordenação estável por data real da partida, rating ou importação com paginação keyset consistente.
- [x] Painel real de **Visão geral** com resumo do estudo, distribuição do banco por origem, status do Stockfish e 5 partidas recentes em um clique.
- [x] Evoluções da mesa de análise: barra de avaliação vertical, faixas de jogadores com peças capturadas e saldo material, seta do melhor lance/preview, marcações e setas táticas com botão direito, barra visual WDL, PVs clicáveis em modo de exploração não destrutivo, análise automática opcional e **Linha de exploração** temporária não destrutiva.
- [ ] **Engine Stockfish persistente + streaming via Tauri `Channel`:** eliminar o custo de abrir/fechar processo e recarregar NNUE a cada posição; reaproveitar tabela hash com `ucinewgame` e enviar atualizações graduais de profundidade/score/PV em tempo real.
- [ ] **Análise lance a lance de partida completa:** fila em background cancelável e cache persistente de avaliações no SQLite (migração v7) registrando versão e parâmetros da engine.
- [ ] **Gráfico de avaliação interativo:** curva clicável ao longo dos meios-lances destacando viradas críticas.
- [ ] **Classificação de lances e métrica de precisão:** formalizar a fórmula em [ACCURACY_METRIC.md](ACCURACY_METRIC.md) (*Ótimo / Bom / Imprecisão / Erro / Capivarada*, tratando mates separadamente e documentando agregação e resultados incompletos).
- [ ] **Visualização de comentários PGN e relógios (`[%clk ...]`) na mesa:** exibir na mesa de análise as anotações e o consumo de tempo por lance (já extraídos e armazenados em `clocks_json` na migração v6).

### Fase 3 — Academia *(Planejada)*
- [ ] Importação incremental da base aberta de puzzles do Lichess sob CC0 ([DATA_SOURCES.md](DATA_SOURCES.md)), aplicando o primeiro lance ao FEN antes da exibição.
- [ ] Laboratório de tática com temas, filtros por dificuldade e validação de alternativas equivalentes ([TRAINING_ALGORITHM.md](TRAINING_ALGORITHM.md)).
- [ ] Exercícios gerados automaticamente a partir de erros/capivaradas das próprias partidas analisadas na Fase 2.
- [ ] Laboratório de cálculo (visualização sem mover peças / linhas profundas).
- [ ] Biblioteca curricular e de referências bibliográficas (respeitando [CONTENT_POLICY.md](CONTENT_POLICY.md)), cursos estruturados, módulos de meio-jogo e finais essenciais.

### Fase 4 — Aberturas e revisão *(Planejada)*
- [ ] Integração da base aberta `lichess-org/chess-openings` (nomes completos de aberturas, subvariantes e ECO em português/padrão internacional).
- [ ] Explorador de aberturas sobre o banco local do usuário (estatísticas por lance, taxa de vitória/empate/derrota e partidas filtradas pela posição).
- [ ] **Árvore de variantes persistente e editável** (evolução da atual Linha de exploração temporária, com promoção de variante, anotações e exportação PGN completa).
- [ ] Repertório pessoal separado para brancas e pretas, detecção de transposições e partidas de referência.
- [ ] Revisão espaçada com algoritmo **FSRS** (`open-spaced-repetition`).

### Fase 5 — Treinador adaptativo *(Planejada)*
- [ ] Perfil enxadrístico e diagnóstico apoiados em amostras reais das partidas e exercícios do usuário, sempre informando tamanho de amostra, origem e incerteza.
- [ ] Recomendações explicáveis (cada sugestão justifica seu critério com base nos dados reais).
- [ ] Plano de treinamento adaptável ao tempo disponível, calendário de estudo e relatórios periódicos de evolução.

### Fase 6 — Ferramentas profissionais *(Planejada)*
- [ ] Banco avançado com busca por posição exata (hash Zobrist), busca por estrutura de peões e índice FTS5 para bases com dezenas de milhares de partidas.
- [ ] Suporte a múltiplas engines UCI configuráveis (comparação de avaliações e modo *jogar contra engines* com força ajustável).
- [ ] Consulta local a tablebases Syzygy (finais com até 5–7 peças).
- [ ] Preparação para torneios e análise de oponentes (relatório de repertório e tendências a partir do banco local).
- [ ] Backup e restauração verificados do banco `chessforge.sqlite3` (tombstones para exclusões sincronizadas já entregues na `0.4.1`).
- [ ] Assistência por IA opcional (opt-in explícito, preservando 100% do uso offline das rotinas principais).

### Fase 7 — Versão Mobile (Android e iOS) *(Nova fase planejada — detalhes em [MOBILE.md](MOBILE.md))*
- [ ] **Base compartilhada Tauri 2 Mobile:** inicializar alvos `android` e `ios` reaproveitando `src/domain`, componentes React responsivos e o backend Rust/SQLite (`persistence.rs`, `catalog.rs`, `online/*`), desacoplando adaptadores específicos de plataforma (`desktop.ts` → `platform.ts`).
- [ ] **Interface e tabuleiro mobile-first:** navegação inferior (*bottom bar*), modo retrato e paisagem, interação tátil nativa via *Pointer Events* (arraste fluido e toque-para-mover), promoção em menu tátil, barra de avaliação horizontal compacta e histórico em faixa deslizante ou gaveta inferior.
- [ ] **Motor de análise para dispositivos móveis:** adaptar a análise local às restrições do Android (W^X/SELinux) e iOS (proibição de `fork`/`exec` de binários externos), avaliando integração de Stockfish como biblioteca nativa (Android NDK / XCFramework iOS) ou WebAssembly (`stockfish.wasm` em Web Worker) com perfis econômicos de CPU, RAM e bateria e total conformidade GPLv3.
- [ ] **Fluxo offline de treino e estudo em trânsito:** priorizar revisão de partidas, banco local, sincronização Chess.com/Lichess, importação via *Share Sheet* do sistema operacional, laboratório de tática e revisão espaçada FSRS offline.
- [ ] **Portabilidade Desktop ↔ Mobile sem nuvem obrigatória:** exportação e importação de pacotes locais (PGN/repertório/backup SQLite) e, opcionalmente no futuro, sincronização criptografada de ponta a ponta ou via rede local (LAN).
- [ ] **Pipelines e testes mobile:** build Android (`APK`/`AAB`) e iOS (`IPA`), testes de usabilidade tátil em emuladores e aparelhos reais e gestão térmica/memória.

### Fase 8 — Lançamento *(Planejada)*
- [ ] Auditoria completa de segurança, privacidade, acessibilidade (WCAG AA) e desempenho (startup, uso de RAM e bancos grandes).
- [ ] Testes ponta a ponta em ambiente real (Windows 10/11 limpo com WebView2 + dispositivos reais Android/iOS).
- [ ] Inventário completo e automatizado de licenças transitivas (Rust + Node) incluído na distribuição.
- [ ] Assinatura de código (Authenticode no Windows para reduzir alertas do SmartScreen; assinatura oficial Google Play / Apple Developer no Mobile) e empacotamento final de produção.

---

## Dependências críticas entre marcos

```mermaid
flowchart LR
    F1["Fase 1: Fundação (Concluída)"] --> F2A["Fase 2a: Catálogo, Sync & Mesa v0.4.0 (Concluída)"]
    F2A --> F2B["Fase 2b: Stockfish Persistente + Análise Lance a Lance (v0.5.0)"]
    F2B --> F3["Fase 3: Academia & Puzzles (v0.6.0)"]
    F2A --> F4["Fase 4: Aberturas, Árvore & FSRS (v0.7.0)"]
    F3 --> F5["Fase 5: Treinador Adaptativo (v0.8.0)"]
    F4 --> F5
    F2B --> F6["Fase 6: Ferramentas Profissionais (v0.9.0)"]
    F2A --> F7["Fase 7: Versão Mobile Android/iOS (v0.10.0)"]
    F3 -.->|"Tática offline"| F7
    F4 -.->|"Revisão FSRS mobile"| F7
    F5 --> F8["Fase 8: Lançamento v1.0.0"]
    F6 --> F8
    F7 --> F8
```

---

## Resumo objetivo: o que falta para o próximo salto imediato (`v0.5.0`)

1. **Refatorar `src-tauri/src/engine.rs` para Stockfish persistente** com streaming incremental via Tauri `Channel` (resolve o custo de spawn por posição da análise automática e desbloqueia análise de partidas inteiras).
2. **Implementar a análise lance a lance** com fila em background, cache SQLite v5, gráfico de avaliação, classificação de lances e especificação formal em [ACCURACY_METRIC.md](ACCURACY_METRIC.md).
3. **Preparar a camada `src/infrastructure/` e o `Board.tsx` (`Pointer Events`) para serem agnósticos de plataforma**, facilitando a entrada limpa da Fase 7 (Mobile) sem retrabalho no núcleo.
