# Testes e Benchmarks

No Windows, com Node.js 24 LTS, Rust estável, Visual Studio Build Tools e Microsoft Edge disponíveis:

```powershell
npm ci
npm run build
npm test
npm run test:e2e
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

## Camadas de teste automatizado

- **Vitest (22 testes em 5 arquivos — `src/domain/*.test.ts`, `src/infrastructure/*.test.ts`):** regras de xadrez, roque, *en passant*, promoção, mate, empate, `SetUp "1"`, scanner PGN, inversão de perspectiva/limites/WDL, probabilidade esperada logística, formatação de relógios/durações/classificações (`evaluation.test.ts`), cálculo material, fixtures Chess.com/Lichess/OTB composto (`40/5400+30:1800+30`), parser streaming PGN e detecção de capacidades multiplataforma + throttle térmico/bateria mobile (`mobile-engine.test.ts`).
- **Playwright (19 fluxos no Microsoft Edge sobre `vite preview` — `tests/*.spec.ts`):**
  - `tests/tactical-academy.spec.ts`: **ChessForge Tactical Academy** — aba `Táticas`, separação explícita `Resolução inédita` vs. `Reconhecimento (conhecidas)`, 12 modos (incluindo Prova de domínio inédita sem dicas), 31 trilhas (filtro `Zugzwang` + lição + checklist + demonstração), criação de conjunto original de Ciclos de Repetição (50 exercícios), instalação de pacote offline e responsividade mobile `390×844` com 0 overflow.
  - `tests/academy-platform.spec.ts`: **Plataforma Educacional ChessForge** — confirma os 13 módulos obrigatórios, filtro de níveis sem bloqueios, abertura de lição com regra estrita `leitura concluída (sem domínio) (15%)` + critérios bloqueadores, instalação de pacote opcional Especialista na Biblioteca, Avaliação Diagnóstica Inicial com acesso voluntário preservado, Finais (Currículo/Laboratório/Syzygy) e fila de Revisões FSRS-5.
  - `tests/release-audit.spec.ts`: **Auditoria `1.0.0-rc.1`** — percorre todos os **13 módulos obrigatórios** verificando 0 botões sem nome acessível, 0 overflow horizontal em desktop (`1440×900`) e mobile (`390×844`), alternância Escuro/Claro, continuidade em modo `offline` e 0 erros de console/página.
  - `tests/proprep.spec.ts`: **Preparação Competitiva Pro** — busca profissional FTS5/posicional, preparação para torneios com checklist e rodadas, preparação isolada contra adversários com aviso de incerteza, comparação multi-engine UCI, consulta Syzygy diferenciando Vitória amaldiçoada e regra dos 50 lances, e prévia de relatório competitivo com metadados obrigatórios.
  - `tests/backup.spec.ts`: **Backup Portátil (`cf-backup-v1`)** — validação de senhas na exportação criptografada, carregamento de `.cfbackup`, retentativa após senha incorreta, prévia com selo SHA-256 verificado, trava obrigatória de confirmação explícita (reiniciada ao trocar para `Restaurar completo`), aplicação e preservação do caminho local da engine.
  - `tests/mobile.spec.ts`: viewport smartphone retrato (390×844) e paisagem (844×390), navegação inferior, barra de avaliação horizontal no retrato e vertical na paisagem, *tap-to-move*, arraste por **Pointer Events**, cancelamento de gesto (`pointercancel`), promoção tátil, inversão do tabuleiro e simulação do botão **Voltar** do Android (`popstate`).
  - `tests/studio.spec.ts`: tabuleiro, promoção, bloqueio de atalhos em modal, salvamento de estudo, exportação, navegação, tema, cancelamento automático, streaming via `Channel` com descarte explícito de evento obsoleto (`requestId` divergente), exploração temporária e *en passant*.
  - `tests/catalog.spec.ts`: importação em lote via Web Worker, metadados, exclusão e visão geral.
  - `tests/sync.spec.ts`: sincronização online, cancelamento, perfis locais, vínculo de múltiplas contas Chess.com/Lichess, histórico e retomada após HTTP 429.
  - `tests/review.spec.ts`: tela completa de revisão (fila persistente, precisão individual, ACPL, cobertura 100%, navegação para momento crítico, motivo objetivo, relógio restante e tempo gasto, exploração de alternativa sem mutar a partida e exportação de PGN anotado).
  - `tests/intelligence.spec.ts`: dashboard **Player Intelligence** (cobertura, aviso de não equivalência de ratings entre plataformas, ratings médios separados Chess.com vs Lichess, prioridades explicáveis, expansão de evidências e drill-down direto para o lance exato na tela de Revisão).
  - `tests/openings.spec.ts`: **Opening Intelligence** (selo da base CC0 `lichess-org/chess-openings`, explorador local com aviso de amostra pequena e separação de modalidades, repertório editável com badge de transposição e linha principal, e treino ativo **FSRS-5** com jogada no tabuleiro, feedback e reagendamento).
  - `tests/academy-coach.spec.ts`: **ChessForge Academy & Adaptive Coach** (Laboratório de Cálculo sem mover peças aceitando alternativa equivalente e reagendando via `fsrs-5-v1`, aba Base Lichess CC0 + Gerador de 7 critérios + Guias Originais, Treinador Adaptativo com aviso sem promessa de rating, conclusão de blocos e acompanhamento de aderência).
- **Rust unitários (50 testes em `src-tauri/src/`):**
  - `tactics/` (`mod.rs`): valida via `cozy-chess` todas as 31 trilhas táticas, demonstrações, exercícios curados e alternativas equivalentes, além da adaptação progressiva realista de prazos/velocidade entre ciclos de repetição.
  - `education/` (`mastery.rs`, `mod.rs`): prova que leitura isolada nunca confere domínio (`reading`, `15.0%`), exige os 4 pilares simultâneos (exercícios >= 80%, independência de dicas >= 75%, posição inédita >= 75% e retenção FSRS-5), valida via `cozy-chess` + SHA-256 todos os 6 pacotes educacionais embutidos e todas as 5 posições da avaliação diagnóstica.
  - `pro_db.rs`, `syzygy.rs`: canonicalização de chave de estrutura de peões/hash, parsing SAN/UCI de sequências e sanitização segura de consultas FTS5; assinatura material Syzygy, contagem de peças e diferenciação exata entre `Win`, `CursedWin`, `Draw`, `BlessedLoss` e `Loss` sob a regra dos 50 lances.
  - `backup/crypto.rs`: round-trip Argon2id + XChaCha20-Poly1305 e detecção de adulteração de texto cifrado, senha incorreta e adulteração de AAD do manifesto.
  - `engine.rs`: validação FEN/histórico, parser UCI/WDL/seldepth/NNUE/terminais, `MultiPvTracker`, reutilização de sessão persistente, recuperação após crash, preempção interativa e validação estrita do `AndroidNativeLibraryBackend` (aceita apenas `libstockfish*.so`, rejeita `.exe` e caminhos relativos).
  - `academy/` (`curriculum.rs`, `lichess_import.rs`): validação legal via `cozy-chess` de todo o currículo original ChessForge + idempotência, e importador streaming Lichess CC0 aplicando `Moves[0]` antes da apresentação, filtrando por rating/tema e isolando linhas inválidas.
  - `openings/` (`book.rs`, `fsrs.rs`): carregamento completo das 3.865 aberturas oficiais CC0, identificação exata e por transposição, normalização de pseudo-*en passant* vs *en passant* legal, divisão de abertura/variante/subvariante e validação matemática da curva de retenção e estabilidade **FSRS-5** (ancoragem em 90% e queda em lapso).
  - `engine.rs`: validação FEN/histórico, parser UCI/WDL/seldepth/NNUE/terminais, `MultiPvTracker`, reutilização de sessão persistente com diff mínimo de `setoption` + `ucinewgame`, recuperação automática após crash e preempção de busca em segundo plano por busca interativa sem vazamento de respostas obsoletas.
  - `analysis/`: parser PGN nativo com relógios/variantes/roque e diferenciação de impressão digital de repetição/50 lances (`pgn_parser.rs`), inversão de perspectiva das pretas, guarda de profundidades incompatíveis (`incomplete`), tratamento dedicado de mates (`metrics.rs`), e sensibilidade da chave de cache a histórico, 50 lances, engine, NNUE e versão do algoritmo (`cache.rs`).
  - `normalization.rs`, `persistence.rs`, `catalog.rs`, `online/*`: normalização de ritmos, migrações v1→v10, deduplicação, filtros, `Retry-After` e checkpoints.
- **Rust integração nativa real (50 testes + 2 testes reais com Stockfish 19 + benchmark de escala 100/1.000/10.000 partidas em `src-tauri/tests/`):**
  - [`tactical_academy.rs`](src-tauri/tests/tactical_academy.rs) (5 testes): importação streaming Lichess CC0 aplicando `Moves[0]` ao FEN, preservando metadados/licença, indexando temas incrementalmente e honrando cancelamento (`status = 'partial'`); instalação/remoção de pacotes offline opcionais e validação multicamada (múltiplos mates-em-1 legais + oráculo Syzygy/K+P vs K aceitando alternativas vencedoras e rejeitando lances ilegais); modos de treinamento (cálculo sem mover peças, interrupção/pausa e retomada, prova de domínio exclusivamente inédita sem dicas e agendamento FSRS-5); ciclos de repetição adaptativos separando estritamente métricas de posições conhecidas vs. inéditas; e prioridades táticas segmentadas por modalidade (`Blitz` vs. `Rapid`) com vínculo direto ao `game_id` original.
  - [`educational_academy.rs`](src-tauri/tests/educational_academy.rs) (5 testes): cobertura completa dos 5 domínios, 5 níveis (incluindo Especialista opcional) e todos os 12 tipos pedagógicos de atividade; comprovação de domínio em 4 pilares (leitura isolada nunca dá domínio, dicas impactam independência, prova inédita e retenção FSRS-5); ciclo de vida de pacotes (`install` → anotações/tentativas → `uninstall` → atualização `1.1.0`) preservando 100% do progresso e histórico; rejeição de SHA-256 adulterado e lance ilegal (`cozy-chess`); e diagnóstico inicial orientativo sem bloqueio de cursos de níveis superiores.
  - [`release_audit_benchmarks.rs`](src-tauri/tests/release_audit_benchmarks.rs) (2 testes + benchmark `--release` de 100, 1.000 e 10.000 partidas): upgrade legado `v1 → v12` preservando configurações/workspace e ativando FTS5; fluxo integral 100% offline com regressão de limpeza de `games_fts` pós-`Restore`; e benchmarks reais em `--release` (até 10.000 partidas / 170.000 posições: `4.621,1 g/s` na importação, `2,23 ms` catálogo, `24,92 ms` posição exata, `25,29 ms` estrutura de peões, `5,98 ms` sequência e `2,41 ms` FTS5; tabela completa em [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md)).
  - [`competitive_prep_pro.rs`](src-tauri/tests/competitive_prep_pro.rs) (7 testes + benchmark real de 1.500 partidas / 16.500 posições): busca por posição exata (incluindo transposição e injeção de colisão sintética de hash 64-bit sem falsos positivos), busca por estrutura de peões, sequência SAN/UCI (prefixo e subsequência), **SQLite FTS5** tolerante a acentos, filtros combinados + paginação por cursor; benchmark real de 1.500 partidas / 16.500 posições (perfil `debug`: indexação incremental em 2 lotes `1.053 ms + 641 ms`, busca posicional exata `6 ms` com 375 hits, página 2 por cursor `6 ms`, busca FTS5 `2 ms`); plano pré-torneio + checklist + revisão pós-rodada; preparação contra adversários provando isolamento total das estatísticas pessoais (`ownership='opponent'`) + IC 95% e aviso de amostra pequena; inventário Syzygy (`.rtbw`/`.rtbz` magic bytes, arquivos inválidos, DTZ ausente) + consulta diferenciando WDL, DTZ, mate-em-1 e regra dos 50 lances (`CursedWin`/`Draw`); comparação multi-engine UCI + sparring com força ajustável (`UCI_LimitStrength`/`UCI_Elo`/`Skill Level`); e exportação dos 7 tipos de relatórios (MD/HTML/JSON) com metadados obrigatórios.
  - [`portable_backup.rs`](src-tauri/tests/portable_backup.rs) (7 testes): round-trip completo dos 12 domínios Windows ↔ Android (plano e criptografado com Argon2id + XChaCha20-Poly1305) sob conexão WAL aberta sem vazar nem sobrescrever `engine_path`; deduplicação e resolução determinística de conflitos `import` vs. `merge` (preservando profundidade Stockfish desktop e progresso FSRS-5 mais avançado + idempotência); compatibilidade com schema antigo (`v6`) e rejeição de schema futuro (`v99`) ou anterior ao mínimo; rejeição de arquivo truncado, SHA-256 adulterado, senha incorreta, AAD adulterado e FEN inválida; falha atômica por espaço insuficiente sem deixar arquivo parcial; recuperação de restauração interrompida antes do `COMMIT` com rollback atômico e preservação do snapshot `.pre-restore.bak`; obrigatoriedade de confirmação explícita (`confirmed: true`).
  - [`academy_and_coach.rs`](src-tauri/tests/academy_and_coach.rs) (4 testes): importação streaming local Lichess CC0 aplicando `Moves[0]`, filtrando por dificuldade/tipo de final e deduplicando; gerador de exercícios das próprias partidas auditando todos os 7 critérios (rejeitando baixa qualidade Stockfish, posição perdida e objetivo ambíguo, e aceitando alternativas MultiPV e múltiplos mates-em-1 legais); avaliação de alternativas equivalentes, cálculo sem mover peças e reagendamento FSRS-5; Treinador Adaptativo persistindo perfil, alocando soma exata de minutos sem prometer rating, adaptando automaticamente após nova atividade e medindo aderência.
  - [`opening_intelligence.rs`](src-tauri/tests/opening_intelligence.rs) (4 testes): persistência de árvore de repertório com convergência de transposições, promoção à linha principal, comentários/marcações/partida de referência e poda segura preservando nós compartilhados; importação e exportação PGN com variantes aninhadas `(...)` e comentários; explorador local unificando transposições sem depender de cabeçalho `[ECO]`, separando modalidades e sinalizando desvios; treino ativo **FSRS-5** aceitando alternativas equivalentes, reagendando acertos/lapsos e integrando erros reais na Defesa Siciliana (`source_kind = 'opening_error'`).
  - [`player_intelligence.rs`](src-tauri/tests/player_intelligence.rs) (3 testes): posições curadas com exemplos positivos e negativos de garfo, cravada, espeto, ataque descoberto, fase final e peão passado; classificação multi-rótulo verificável (`HangingPiece`, `UnansweredThreat`, `AdvantageConversion`, `ClockPressureError`, `MaterialLoss`) com zero rótulos em lance ótimo; validação matemática independente de erros/100 lances, conversão de vantagem e recuperação com IC 95% de Wilson, evolução longitudinal, separação estrita de ratings Chess.com vs Lichess e encolhimento de amostras pequenas `n / (n + 5)`.
  - [`analysis_subsystem.rs`](src-tauri/tests/analysis_subsystem.rs) (4 testes + 1 benchmark Stockfish real): troca rápida de posições + cancelamento sem vazamento de `request_id` obsoleto; recuperação após crash + timeout sem deadlock; isolamento de cache para repetição e regra dos 50 lances com o mesmo FEN de 4 campos; ciclo completo da fila persistente (priorização de recentes, pausa, sobrevivência a reinício, salto de já concluídas, reprocessamento forçado, cálculo de precisão/blunder/relógios e exportação de PGN anotado preservando o PGN original intacto).
  - [`native_integration.rs`](src-tauri/tests/native_integration.rs) (5 testes + 1 Stockfish real): contratos IPC, caminhos com acentos, revanches idênticas no mesmo dia, tombstones, migração legada v3→v7 e WAL multi-thread.
  - [`personal_history_sync.rs`](src-tauri/tests/personal_history_sync.rs) (4 testes): perfis/múltiplas contas/cor/reconciliação, arquivo mensal grande (95 partidas) + paginação keyset estável, rejeitadas + restauração imediata de tombstone, migração v5→v7 + `sync_on_startup` + HTTP 429 resume.

## Validação e benchmarks reais com Stockfish 19 oficial

Comando executável para reproduzir os benchmarks reais:

```powershell
$env:CHESSFORGE_TEST_STOCKFISH = 'C:\caminho\stockfish-windows-x86-64-universal.exe'
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored --nocapture
```

### Resultados medidos neste ambiente (sem números estimados)

- **Hardware e sistema:** AMD Ryzen 7 5700X (8 núcleos físicos / 16 threads lógicos), 31,89 GiB RAM, Windows 11 Pro (`10.0.26300`).
- **Engine e rede NNUE:** `Stockfish 19` (`stockfish-windows-x86-64-universal.exe`), rede detectada automaticamente `nn-1a298aa575a0.nnue`.
- **Configuração medida:** `depth = 12`, `time_ms = 2000`, `multi_pv = 2`, `threads = 2`, `hash_mb = 64` (perfil `Rápido` em 2 threads / 64 MiB Hash).

| Cenário medido | Escopo | Tempo total | Nós totais | Cache hits | Observações reais |
| --- | --- | --- | --- | --- | --- |
| **Análise individual (cache frio)** | 1 partida (16 meios-lances / 17 posições) | `1.096 ms` (~64 ms/posição) | `1.522.989` | `0` | Cobertura 100%; precisão Brancas `100,0%` (ACPL `0,0`), Pretas `98,5%` (ACPL `3,6`) |
| **Análise em lote (2 partidas seguintes)** | 2 partidas (32 meios-lances / 34 posições) | `980 ms` (~29 ms/posição) | `2.750.815` (`1.689.556` + `1.061.259`) | `11` (`10` na Ruy Lopez compartilhada + `1` posição inicial) | Aceleração real por reaproveitamento de abertura no cache + processo persistente |
| **Sessão persistente** | 40 buscas UCI consecutivas no total | — | — | `40` entradas gravadas, `11` acertos | Mesmo PID (`2480`) do início ao fim, **`0` reinícios** |

## Limites de verificação em ambiente real

Os testes Playwright simulam `__TAURI_INTERNALS__` em `vite preview` (sem CSP do WebView2, sem diálogo nativo e sem rede pública). As suítes `src-tauri/tests/` exercitam SQLite real, migrações v1→v7, fila persistente, cache, métricas e Stockfish 19 oficial real, permanecendo como validação manual de distribuição:

- Execução interativa da janela nativa WebView2 do `chessforge.exe` e instalação/desinstalação de `ChessForge_0.4.1_x64-setup.exe` em máquina Windows limpa.
- Sincronização ao vivo contra APIs públicas reais do Chess.com e do Lichess.
- Empacotamento e execução em dispositivos Android reais (fase Mobile).

## Auditoria de dependências e empacotamento

```powershell
npm audit --audit-level=low
cargo audit --file src-tauri/Cargo.lock
pwsh -NoProfile -File scripts/prepare-nsis-tools.ps1
npm run tauri -- build --bundles nsis
```
