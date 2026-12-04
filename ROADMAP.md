# Roadmap — ChessForge

Planejamento evolutivo do ChessForge: tudo o que já foi entregue e verificado até a plataforma consolidada **`1.0.0-rc.1` (`SQLite v18`, 14 módulos Windows x64 + Android `arm64-v8a`)**, o estado das academias especializadas, biblioteca histórica e livros interativos, e o que permanece pendente para o lançamento `1.0.0` definitivo.

Consulte [PROJECT_STATE.md](PROJECT_STATE.md) e [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) para o estado verificado da entrega atual, [HANDOFF.md](HANDOFF.md) para retomada rápida de contexto, [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md) para a auditoria técnica e [PLATFORM_PARITY.md](PLATFORM_PARITY.md) para a matriz Windows ↔ Android.

---

## Visão geral das fases

| Fase | Entrega principal | Situação atual | Versão / Marco |
| --- | --- | --- | --- |
| **1. Fundação** | Aplicativo local Windows, SQLite WAL, navegação, tabuleiro, PGN/FEN, análise UCI de posição e build NSIS | **Concluída** (~98%; pendente apenas validação NSIS em máquina limpa) | `v0.1.0` → `v0.4.0` |
| **2. Importação e análise** | Perfis locais, múltiplas contas, histórico pessoal completo Chess.com/Lichess, normalização de ritmos, banco com filtros/ordenação, **engine Stockfish persistente com streaming, fila persistente, cache ciente de repetição/50 lances, análise lance a lance, revisão interativa, precisão e PGN anotado** | **Concluída** (100% do escopo técnico entregue; validação manual WebView2/APIs ao vivo pendente) | `v0.2.0` → `v0.5.0` |
| **3. Academia, Biblioteca e Livros Interativos** | **Plataforma Educacional (`v12`)**, **Tactical Academy (`v13`, 31 trilhas, 12 modos, ciclos 50–500+)**, **Opening Academy (`v14`, 37 famílias)**, **Endgame Academy (`v15`, 40 módulos, 10 modos, Syzygy)**, **Strategy Academy (`v16`, 28 conceitos, Lab. de Cálculo 9 categorias, Adivinhe o Lance 5 categorias)**, **ChessForge Library (`v17`, 12 GMs, 14 obras, PDFs privados anti-DRM, conversor EN/PT)** e **Interactive Books (`v18`, aba `Livros`, 11 categorias, 4 modos, 20 unidades, `cf-book-pack-v1`)** | **Concluída até Complemento 16-A** (núcleo 100% verificado em 14 módulos; expansão incremental de pacotes `16-B+` e ~825 partidas em andamento) | `v0.6.0` → `1.0.0-rc.1` (`v18`) |
| **4. Aberturas e revisão** | **Opening Intelligence**: base oficial CC0 `lichess-org/chess-openings` (3.865 linhas), identificação por lances e transposições, explorador local, árvore de repertório persistente e editável com PGN aninhado `(...)`, partidas de referência e treino ativo **FSRS-5** integrado a erros reais de abertura | **Concluída** (100% do escopo técnico entregue; validação manual WebView2/Android pendente) | `v0.7.0` |
| **5. Treinador adaptativo** | **Player Intelligence** (`cf-intel-v1`) + **ChessForge Adaptive Coach** (`cf-coach-v1`): configuração completa, alocação matemática baseada em evidências/SRS/torneio, rotinas diárias/semanais/mensais, metas configuráveis, aderência e adaptação automática | **Concluída** (100% do escopo técnico entregue; exportação PDF/CSV opcional futura) | `v0.8.0` |
| **6. Ferramentas profissionais** | Banco profissional (posição exata, estrutura de peões, sequência de lances, SQLite FTS5, indexação incremental e paginação keyset), preparação para torneios, preparação isolada contra adversários, múltiplas engines UCI + sparring com força ajustável, tablebases Syzygy locais (WDL/DTZ/mate/50 lances), relatórios exportáveis e backup portátil criptografado (`cf-backup-v1`) | **Concluída** (~95%: núcleo competitivo completo; IA opt-in opcional permanece futura) | `v0.9.0` |
| **7. Versão Mobile (Android e iOS)** | Aplicativo Android local-first em Tauri 2 Mobile (mesmo repositório), tabuleiro Pointer Events, navegação inferior, retratos/paisagem, `AndroidNativeLibraryBackend`, `rustls` Android, build APK `arm64-v8a` e CI `android.yml` | **Em andamento (~80% Android entregue; validação em aparelho/emulador real e iOS pendentes)** | `v0.10.0` |
| **8. Lançamento** | Auditoria final, qualidade, acessibilidade, benchmarks 100/1k/10k, SBOM CycloneDX, guias de instalação/usuário/desenvolvedor, artefatos Windows (EXE/NSIS) + Android (APK/AAB) com SHA-256, assinatura de código e validação em hardware real | **Release Candidata `1.0.0-rc.1` pronta** (~85%; pendentes licença própria `LICENSE`, assinatura Authenticode/Android e validação presencial em Windows limpo e Android físico — ver [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md)) | `1.0.0-rc.1` → `1.0.0` |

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

### Fase 2 — Importação e análise *(Concluída — marco `v0.5.0`)*
- [x] Banco local de partidas (migrações v2–v7) com importação PGN em lotes via Web Worker, contagem exata em bytes UTF-8, recuperação de erros no stream, deduplicação SHA-256 segura para revanches no mesmo dia preservando o PGN original e tombstones restauráveis (`deleted_game_sources`).
- [x] Perfis locais de jogadores com vínculo persistente de múltiplas contas Chess.com e Lichess, detecção automática da cor do usuário, separação explícita entre partidas pessoais, de referência e de adversários e reconciliação automática ao alterar contas.
- [x] Sincronização pública completa, incremental, reconciliação de partidas antigas e atualização opcional ao abrir (`sync_on_startup`), com histórico persistido (`sync_runs`), retomada de execuções interrompidas, registro de partidas rejeitadas com nova tentativa (`sync_rejected_games`) e priorização de Clássicas, Rápidas e Blitz mantendo todos os ritmos.
- [x] Normalização transparente de modalidades (`Classical`, `Rapid`, `Blitz`, `Bullet`, `UltraBullet`, `Correspondence`, `Unknown`) e controles de tempo simples/compostos OTB (preservando valores brutos, origem e metodologia), extração de aberturas, motivos de término, URLs e relógios `[%clk ...]`.
- [x] Filtros combináveis no catálogo (perfil, conta, propriedade, plataforma, modalidade, período, resultado absoluto e relativo ao jogador, cor, rating, abertura/ECO, adversário e status de análise), seleção múltipla para análise em lote e ordenação estável por data real da partida, rating ou importação com paginação keyset consistente.
- [x] Painel real de **Visão geral** com resumo do estudo, distribuição do banco por origem, status do Stockfish e 5 partidas recentes em um clique.
- [x] Evoluções da mesa de análise: barra de avaliação vertical, faixas de jogadores com peças capturadas e saldo material, seta do melhor lance/preview, marcações e setas táticas com botão direito, barra visual WDL, PVs clicáveis em modo de exploração não destrutivo, análise automática opcional e **Linha de exploração** temporária não destrutiva.
- [x] **Engine Stockfish persistente (`EngineBackend` / `EngineSession`) + streaming via Tauri `Channel`:** processo Stockfish reutilizado entre buscas com diff de `setoption`, `ucinewgame`, detecção automática de rede NNUE, preempção interativa sobre fila de fundo, recuperação de crash/timeout e descarte de respostas obsoletas por `requestId`.
- [x] **Análise lance a lance de partida completa e em lote (migração v7):** fila persistente no SQLite (`analysis_queue_jobs`) priorizando partidas recentes, pausa/cancelamento/retomada após reinício, limites configuráveis de recursos e cache persistente (`position_eval_cache`) sensível a repetição, regra dos 50 lances, engine, NNUE, opções, orçamento e versão da metodologia.
- [x] **Tela de revisão completa (`GameReview.tsx`):** gráfico interativo de avaliação, navegação para momentos críticos, precisão individual e ACPL com tamanho da amostra, contagem por categoria, alternativas MultiPV exploráveis sem mutar a partida, motivos objetivos, relógios/tempo gasto (`[%clk ...]`) e exportação de PGN anotado sem substituir o original.
- [x] **Classificação de lances e métrica de precisão (`cf-eval-v1`):** especificação formal em [ACCURACY_METRIC.md](ACCURACY_METRIC.md) inspirada na fórmula pública do Lichess, com tratamento dedicado de mates, guarda de orçamentos incompatíveis e cobertura percentual.

### Fase 3 — Academia, Biblioteca Histórica e Livros Interativos *(Concluída até Complemento 16-A — `SQLite v12`→`v18`)*
- [x] Importação streaming incremental e cancelável da base aberta de puzzles do Lichess sob **CC0-1.0** ([DATA_SOURCES.md](DATA_SOURCES.md)), suportando `.csv`/`.csv.zst` (`ruzstd` MIT) e aplicando obrigatoriamente `Moves[0]` ao FEN antes da exibição.
- [x] **Plataforma Educacional (`v12`):** arquitetura curricular reutilizável, pacotes `cf-edu-pack-v1` com SHA-256, 12 tipos de atividade, domínio em 4 pilares (teto 15% para leitura isolada) + FSRS-5 e avaliação diagnóstica sem bloqueios ([CURRICULUM.md](CURRICULUM.md), [CONTENT_FORMAT.md](CONTENT_FORMAT.md), [PEDAGOGY.md](PEDAGOGY.md)).
- [x] **Tactical Academy (`v13`):** 31 trilhas progressivas, 12 modos persistentes, ciclos de repetição intensiva (50–500+) separando posições conhecidas vs. inéditas e 3 pacotes offline leves ([TACTICAL_ACADEMY.md](TACTICAL_ACADEMY.md)).
- [x] **Opening Academy (`v14`):** 37 famílias obrigatórias e subvariantes nomeadas sobre `lichess-org/chess-openings` CC0, repertórios por modalidade, lacunas planejado vs. real, prática adaptativa em 3 políticas e pipeline editorial ([OPENING_ACADEMY.md](OPENING_ACADEMY.md)).
- [x] **Endgame Academy (`v15`):** 40 módulos (Básico → Especialista, incluindo Saavedra e Réti), 10 modos de estudo, Syzygy (WDL/DTZ/Mate/50 lances) + Stockfish e conversão automática dos finais das próprias partidas ([ENDGAME_ACADEMY.md](ENDGAME_ACADEMY.md)).
- [x] **Strategy Academy (`v16`):** 28 conceitos originais em `pt-BR`, 28 partidas modelo no modo Adivinhe o Lance (5 categorias de decisão) e Laboratório de Cálculo em 9 categorias incluindo cálculo sem mover peças ([STRATEGY_ACADEMY.md](STRATEGY_ACADEMY.md)).
- [x] **ChessForge Library (`v17`):** aba `Biblioteca` com 12 GMs prioritários (12 obras-primas iniciais verificadas + meta editorial ~825 partidas), 4 estudos clássicos, 14 livros de referência, Biblioteca Privada de PDFs locais anti-DRM (`/Encrypt`), Conversor de Notação algébrica/descritiva histórica EN/PT com revisão humana e Pipeline Editorial ([LIBRARY.md](LIBRARY.md)).
- [x] **ChessForge Interactive Books — Complemento 16-A (`v18`):** aba independente **`Livros`** (14º módulo), 11 categorias, 4 modos independentes, Leitor Enxadrístico Interativo completo, 20 tipos de unidades pedagógicas, 5 camadas explícitas de atribuição, pacotes `cf-book-pack-v1`, recomendações ligadas às próprias partidas e transporte em `cf-backup-v1` (`v18`; [INTERACTIVE_BOOKS.md](INTERACTIVE_BOOKS.md), [BOOKS_ARCHITECTURE.md](BOOKS_ARCHITECTURE.md)).
- [ ] **Complemento 16-B e expansão contínua de acervos:** processamento incremental (**1 livro/documento por vez**, sem carregar múltiplos PDFs simultaneamente no contexto e sem comitar PDFs comerciais) + expansão editorial rumo às ~825 partidas históricas dos 12 GMs prioritários.

### Fase 4 — Aberturas e revisão *(Concluída — marco `v0.7.0`)*
- [x] Integração verificada da base aberta oficial [`lichess-org/chess-openings`](https://github.com/lichess-org/chess-openings) (CC0-1.0, commit `48a8c0e733facfdc9a3723fe882e51ec28014074`, manifesto SHA-256 com 3.865 entradas `a.tsv`–`e.tsv`), com identificação por sequência de lances e por posição com reconhecimento de transposições e normalização legal de *en passant*.
- [x] Explorador de aberturas interativo sobre o banco local (`src-tauri/src/openings/explorer.rs`, `OpeningIntelligence.tsx`): frequência, vitória/empate/derrota, pontuação %, IC 95% de Wilson, aviso de amostra pequena (`< 10`), precisão de abertura, perda de avaliação ($\Delta W$/CPL), ratings dos adversários separados por plataforma, separação Clássicas/Rápidas/Blitz, desvios do repertório, erros recorrentes, partidas de referência e alertas de estudo.
- [x] **Árvore de variantes persistente e editável** (migração SQLite v9, `repertoire.rs`): grafo dirigido acíclico que converge transposições sem duplicar subárvores, adicionar/remover variantes com poda segura preservando nós compartilhados, promover variante à linha principal, comentários e marcações no tabuleiro, lances preferidos, vínculo de partidas de referência e importação/exportação PGN com variantes aninhadas `(...)`.
- [x] Repertório pessoal separado para brancas e pretas com regra explícita de equivalência posicional distinta do cache completo da engine (`DATABASE_SCHEMA.md`, `DATA_SOURCES.md`).
- [x] Revisão espaçada ativa no tabuleiro com algoritmo **FSRS-5** (`src-tauri/src/openings/fsrs.rs`, `fsrs-5-v1`), validação de alternativas equivalentes, histórico completo (`srs_review_logs`) e integração automática com erros reais de abertura das partidas analisadas.

### Fase 5 — Treinador adaptativo *(Concluída — marco `v0.8.0`)*
- [x] **ChessForge Player Intelligence (`cf-intel-v1`, migração v8):** extração de características (`features.rs`), detecção verificável de motivos táticos (`tactics.rs`), classificação multi-rótulo em 19 padrões com confiança e evidência (`classifier.rs`), agregação com cobertura/incerteza/IC 95% de Wilson/evolução longitudinal e separação estrita de ratings entre plataformas (`aggregator.rs`), prioridades explicáveis com encolhimento de amostra pequena (`recommender.rs`) e dashboard interativo com drill-down direto para as posições associadas (`PlayerIntelligence.tsx`).
- [x] **ChessForge Adaptive Coach (`cf-coach-v1`, migração v10):** configuração de tempo diário, dias de treino, modalidade competitiva, objetivo (sem prometer ganhos específicos de rating), próximo torneio, preferências por pilar e metas semanais; alocação adaptativa por recorrência, gravidade, confiança e backlog FSRS-5; rotinas diárias, semanais e marcos mensais; adaptação automática após novas partidas/erros/revisões; registro de sessões e relatório de aderência (`AdaptiveCoachView.tsx`).

### Fase 6 — Ferramentas profissionais *(Concluída — marco `v0.9.0`)*
- [x] **Banco profissional (`pro_db.rs`, migração v11):** busca por posição exata (hash 64 bits + verificação completa de `pos_key` contra colisões), busca por estrutura de peões (`pawn_hash` + `pawn_key` exato), busca por sequência de lances (SAN/UCI, prefixo e subsequência), busca por abertura/ECO, busca textual indexada via **SQLite FTS5** (`unicode61 remove_diacritics 2`), filtros jogador/cor/modalidade/data/rating, indexação incremental, paginação por cursor e benchmark real com 1.500 partidas / 16.500 posições.
- [x] **Preparação para torneios (`tournaments.rs`):** cadastro de torneio (data, modalidade, objetivos, rodadas, tempo diário), geração automática de plano pré-torneio em 6 frentes (repertório, erros recorrentes, cálculo, finais, gestão de tempo e revisão pós-rodada), checklist de acompanhamento e registro pós-rodada.
- [x] **Preparação contra adversários (`opponents.rs`):** importação de partidas públicas forçadas como `ownership = 'opponent'` (100% isoladas das estatísticas pessoais), relatório por cor/modalidade, frequência de variantes (base CC0 + transposições), desvios recorrentes, padrões observáveis, evidências, IC 95% de Wilson, aviso de amostra pequena e política explícita de incerteza.
- [x] **Múltiplas engines UCI e sparring (`engines_hub.rs`):** cadastro de múltiplos motores UCI no Windows com perfis de recursos (`leve`/`equilibrado`/`profundo`), comparação lado a lado de análises (consenso vs. dispersão em cp) e prática posicional com força ajustável (`UCI_LimitStrength`, `UCI_Elo`, `Skill Level`).
- [x] **Tablebases Syzygy locais (`syzygy.rs`):** inspeção e validação por magic bytes (`.rtbw`/`.rtbz`), seleção de conjuntos compactos (3–4 ~70 MB, 3–5 ~1 GiB, 6 peças ou 7 peças seletivo — nunca exigindo download completo de 7 peças), consulta via UCI `SyzygyPath` + oráculo exato de finais elementares diferenciando WDL, DTZ, mate e regra FIDE dos 50 lances (`CursedWin`/`BlessedLoss`), preservando 0 dependências GPLv3 no binário.
- [x] **Relatórios competitivos exportáveis (`reports.rs`):** 7 tipos (desempenho, aberturas, evolução, fraquezas, plano de estudo, torneio e adversário) em Markdown, HTML e JSON com data, filtros, cobertura de análise, metodologia, fonte dos dados e aviso explícito de uso exclusivo para estudo/preparação prévia.
- [x] Backup e restauração verificados do banco local (`cf-backup-v1` com snapshot SQLite Online Backup API, SHA-256, criptografia opcional Argon2id + XChaCha20-Poly1305, modos `import`/`merge`/`restore`, confirmação explícita e recuperação `.pre-restore.bak`; [BACKUP_FORMAT.md](BACKUP_FORMAT.md)).
- [ ] Assistência por IA opcional (opt-in explícito futuro, preservando 100% do uso offline das rotinas principais).

### Fase 7 — Versão Mobile (Android e iOS) *(Android implementado — validação em dispositivo físico e iOS pendentes; detalhes em [MOBILE.md](MOBILE.md) e [BUILD_ANDROID.md](BUILD_ANDROID.md))*
- [x] **Base compartilhada Tauri 2 Mobile:** projeto Android inicializado (`src-tauri/gen/android`), `[lib] crate-type = ["staticlib", "cdylib", "rlib"]`, `#[cfg_attr(mobile, tauri::mobile_entry_point)]`, configurações separadas (`tauri.windows.conf.json` / `tauri.android.conf.json` preservando `app.chessforge.desktop`), adaptador `platform.ts` e `reqwest` com `rustls` no alvo Android.
- [x] **Interface e tabuleiro mobile-first:** navegação inferior (`MobileBottomNav`), modo retrato e paisagem, `Board.tsx` migrado para *Pointer Events* (arraste com dedo, toque-para-mover e `pointercancel`), promoção tátil, barra de avaliação horizontal no retrato, safe areas, suporte ao botão Voltar (`popstate`) e indicador offline.
- [x] **Motor de análise mobile e gestão de ciclo de vida:** `AndroidNativeLibraryBackend` (`libstockfish.so` compatível com W^X/SELinux), perfis `Econômico`/`Equilibrado`/`Profundo`, pausa automática em segundo plano (`visibilitychange`) e redução térmica/bateria (`MobileThermalController`).
- [x] **Build APK `arm64-v8a` e CI Android:** `BUILD_ANDROID.md`, assinatura de release por variáveis de ambiente (sem versionar segredos), geração real de APK `arm64-v8a` e workflow `.github/workflows/android.yml`.
- [x] **Backup portátil criptografado Windows ↔ Android (`cf-backup-v1`):** transporte local-first de todos os 12 domínios sem servidor obrigatório ([BACKUP_FORMAT.md](BACKUP_FORMAT.md)).
- [ ] **Validação em emulador/dispositivo físico Android real**, empacotamento opcional de `libstockfish.so` com pacote GPLv3 correspondente, suporte iOS (`tauri ios`) e sincronização LAN P2P / nuvem E2EE *opt-in* futura.

### Fase 8 — Lançamento *(Release Candidata `1.0.0-rc.1` pronta — critérios de Go/No-Go em [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md))*
- [x] Auditoria completa de segurança, privacidade, acessibilidade básica (`tests/release-audit.spec.ts`), desempenho e benchmarks reais de 100 / 1.000 / 10.000 partidas (`--release`), Stockfish 19 oficial e startup/memória nativos Windows.
- [x] Inventário completo e SBOM CycloneDX 1.5 automatizado (`scripts/generate-sbom.mjs` → `sbom/chessforge-sbom.cdx.json`, 659 componentes, 0 GPL/AGPL) + guias ([INSTALL.md](INSTALL.md), [USER_GUIDE.md](USER_GUIDE.md), [DEVELOPER_GUIDE.md](DEVELOPER_GUIDE.md), [CHANGELOG.md](CHANGELOG.md)).
- [x] Compilação e SHA-256 de todos os artefatos `1.0.0-rc.1`: `chessforge.exe`, instalador NSIS, APK Android `arm64-v8a` e AAB Android `arm64-v8a`.
- [ ] Licença própria (`LICENSE`) na raiz do repositório, validação presencial em Windows 10/11 limpo e aparelho Android físico real, assinatura de código Authenticode/Google Play e autorização explícita para publicação da tag `v1.0.0`.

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

## Resumo objetivo: próximos passos imediatos rumo à `v1.0.0` definitiva

1. **Complemento 16-B e expansão incremental de acervos (`cf-book-pack-v1` e lotes editoriais PGN):** retomar o Complemento 16-B processando **1 livro/documento por vez** (nunca múltiplos PDFs simultaneamente), respeitando integralmente direitos autorais (`CONTENT_POLICY.md`) e avançando rumo às ~825 partidas históricas dos 12 GMs prioritários.
2. **Fase 7 — Hardware Android real:** execução presencial do APK/AAB em dispositivos Android `arm64-v8a` físicos, medição real de bateria/memória e pacote opcional `libstockfish.so` com fonte GPLv3 correspondente.
3. **Fase 8 — Lançamento `v1.0.0`:** definição do arquivo `LICENSE` próprio, code-splitting opcional do bundle JS principal (`~1,09 MB`), validação em máquina Windows limpa e assinatura de código Authenticode / Google Play.
