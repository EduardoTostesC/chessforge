# Estado Consolidado do Projeto — ChessForge (`PROJECT_STATE.md`)

**Última auditoria e consolidação:** `2026-12-04`  
**Repositório oficial:** `https://github.com/EduardoTostesC/chessforge`  
**Versão nos manifests:** `1.0.0-rc.1` (`package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`)  
**Branches principais sincronizadas:** `main` (consolidada e publicada) · `feat/chessforge-academy-platform`  
**Schema SQLite atual:** `v18` (`001_initial.sql` → `018_interactive_books.sql`)  
**Navegação ativa:** **14 módulos independentes** (`Visão geral`, `Táticas`, `Aberturas`, `Meio-jogo`, `Finais`, `Livros`, `Biblioteca`, `Campeonatos`, `Análise`, `Banco de partidas`, `Treinador pessoal`, `Revisões`, `Integrações`, `Configurações`)

---

## 1. Resumo Executivo e Histórico de Etapas

O **ChessForge** opera como plataforma profissional `local-first` de análise, treinamento deliberado, literatura interativa e preparação competitiva de xadrez em português brasileiro (`pt-BR`) para **Windows x64** e **Android (`arm64-v8a`)**, sobre **Tauri 2**, **React 19**, **TypeScript**, **Rust**, **SQLite (WAL + FTS5)** e **Stockfish via UCI**.

| Etapa / Escopo | Estado Real | Migração / Marco | Evidência Principal |
| --- | --- | --- | --- |
| **Prompts 00 a 02** — Fundação Windows, Banco PGN, Sync, Mesa SVG, Exploração e Baseline `0.4.1` | **Concluído** | `v1` → `v5` | `8668def` … `73781da`, `src/components/Board.tsx`, `src-tauri/src/persistence.rs` |
| **Prompt 03** — Perfis Locais, Múltiplas Contas e Sincronização Completa | **Concluído** | `v6` | `4f1830e`, `profiles.rs`, `normalization.rs`, `personal_history_sync.rs` |
| **Prompt 04** — Engine Stockfish Persistente com Streaming, Fila SQLite, Cache SHA-256 e `cf-eval-v1` | **Concluído** | `v7` | `fefa8af`, `engine.rs`, `analysis/*`, `GameReview.tsx`, `analysis_subsystem.rs` |
| **Prompt 05** — `Player Intelligence` (19 padrões verificáveis, IC 95% de Wilson, drill-down) | **Concluído** | `v8` | `a3123ba`, `intelligence/*`, `PlayerIntelligence.tsx`, `player_intelligence.rs` |
| **Prompt 06** — `Opening Intelligence` (3.865 linhas ECO CC0, transposições, árvore DAG e FSRS-5) | **Concluído** | `v9` | `ab412ff`, `openings/{book,explorer,repertoire,fsrs}.rs`, `opening_intelligence.rs` |
| **Prompt 07** — `ChessForge Academy` (Lichess CC0 streaming, gerador 7 critérios, laboratórios) & `Adaptive Coach` | **Concluído** | `v10` | `c7185dc`, `academy/*`, `coach/mod.rs`, `academy_and_coach.rs` |
| **Prompt 08** — Versão Android Tauri 2 (`arm64-v8a`), Pointer Events, UI Mobile e `AndroidNativeLibraryBackend` W^X | **Concluído** | Mobile | `26baed0`, `src-tauri/gen/android`, `MobileBottomNav.tsx`, `tests/mobile.spec.ts` |
| **Prompt 09** — Backup Portátil Criptografado Windows ↔ Android (`cf-backup-v1`, Argon2id + XChaCha20-Poly1305) | **Concluído** | `cf-backup-v1` | `041e600`, `backup/*`, `BackupPanel.tsx`, `portable_backup.rs` |
| **Prompt 10** — Preparação Competitiva Pro (FTS5, busca posicional/peões, torneios, adversários, multi-engine, Syzygy, relatórios) + RC `1.0.0-rc.1` | **Concluído** | `v11` + `1.0.0-rc.1` | `02ab0c4`, `f71d74c`, `pro_db.rs`, `syzygy.rs`, `competitive_prep_pro.rs`, `release_audit_benchmarks.rs` |
| **Prompt 11** — Plataforma Educacional & Academia Profissional (`cf-edu-pack-v1`, 12 atividades, domínio 4 pilares) | **Concluído** | `v12` | `95dcb87`, `education/*`, `EducationCourseHub.tsx`, `educational_academy.rs` |
| **Prompt 12** — `ChessForge Tactical Academy` (31 trilhas, 12 modos, ciclos de repetição 50–500+) | **Concluído** | `v13` | `1132168`, `tactics/*`, `TacticalAcademyView.tsx`, `tactical_academy.rs` |
| **Prompt 13** — `ChessForge Opening Academy` (37 famílias + subvariantes nomeadas, lacunas e pipeline editorial) | **Concluído** | `v14` | `28901c3`, `openings/{catalog_37,academy}.rs`, `OpeningAcademyView.tsx`, `opening_academy.rs` |
| **Prompt 14** — `ChessForge Endgame Academy` (40 módulos, Saavedra/Réti, 10 modos, Syzygy e finais próprios) | **Concluído** | `v15` | `9b2a547`, `endgames/*`, `EndgameAcademyView.tsx`, `endgame_academy.rs` |
| **Prompt 15** — `ChessForge Strategy Academy` (28 conceitos, Lab. de Cálculo 9 categorias, Adivinhe o Lance 5 categorias) | **Concluído** | `v16` | `8dd472c`, `strategy/*`, `StrategyAcademyView.tsx`, `strategy_academy.rs` |
| **Prompt 16** — `ChessForge Library` (12 GMs prioritários, 14 livros, PDFs privados anti-DRM, conversor EN/PT, pipeline editorial) | **Concluído** | `v17` | `6031e43`, `library/*`, `ChessForgeLibraryView.tsx`, `chessforge_library.rs` |
| **Complemento 16-A** — `ChessForge Interactive Books` (aba `Livros`, 11 categorias, 4 modos, 20 unidades, 5 camadas de voz, `cf-book-pack-v1`) | **Concluído** | `v18` | `280f38f`, `books/*`, `InteractiveBooksView.tsx`, `interactive_books.rs`, `tests/interactive-books.spec.ts` |
| **Complemento 16-B** — Tentativa de envio com três PDFs anexados | **Interrompido antes do processamento (não executado)** | — | Falha de limite de tokens no envio da conversa anterior; **zero** código parcial ou arquivo residual no workspace |

---

## 2. Tarefa Interrompida e Diretrizes para Retomada (`Complemento 16-B`)

- **O que ocorreu:** o envio do Prompt `16-B` acompanhado simultaneamente de três arquivos PDF excedeu o limite de tokens da sessão anterior antes que qualquer instrução pudesse ser processada.
- **Estado do workspace:** limpo e íntegro; nenhum PDF comercial, banco pessoal, chave ou artefato incompleto foi gravado ou rastreado pelo Git, e o [`.gitignore`](.gitignore) agora bloqueia preventivamente `*.pdf`, `private_library_pdfs/`, `*.sqlite*`, `*.db`, `*.cfbackup`, chaves e temporários.
- **Protocolo obrigatório para execução do `16-B`:**
  1. Enviar o texto do Prompt `16-B` **sem anexar múltiplos PDFs inteiros de uma só vez** (ou processando estritamente **1 livro/documento por vez**, com inspeção seletiva por páginas/seções locais).
  2. Respeitar integralmente direitos autorais e atribuição ([CONTENT_POLICY.md](CONTENT_POLICY.md)): jamais comitar PDFs comerciais ou textos protegidos sem autorização; usar `private_local_only` para exemplares pessoais legítimos (recusando DRM `/Encrypt`) e `cf-book-pack-v1` apenas para conteúdo autoral, autorizado ou em domínio público global verificado (`vida + 70 anos`).
  3. Jamais inventar citações autorais ou metadados FEN omitidos na fonte impressa (`missing_fen_fields_json`).

---

## 3. Decisões Arquiteturais Consolidadas

1. **Separação estrita em 5 camadas (`AGENTS.md`):** componentes React (`src/components/`), regras de xadrez (`chess.js` no TypeScript + `cozy-chess` no Rust), transporte Tauri IPC/Channel e Web Workers (`src/infrastructure/`), persistência SQLite (`src-tauri/src/`) e infraestrutura UCI (`src-tauri/src/engine.rs`), sempre fora da thread de interface.
2. **Coexistência sem duplicação entre `Livros` (`v18`) e `Biblioteca` (`v17`):** `Livros` hospeda leitura acompanhada, cursos interativos, treinamento nas 20 modalidades e pacotes `cf-book-pack-v1`, referenciando partidas de `library_games`/`games` e exemplares de `library_private_pdfs` por chave estrangeira lógica sem duplicar PGNs nem binários PDF.
3. **Processamento pesado no Desktop, consumo imediato no Android:** pacotes JSON `cf-book-pack-v1` e `cf-edu-pack-v1` chegam pré-validados com SHA-256 ao Android (`arm64-v8a`), operando 100% offline sem reextração documental pesada.
4. **Política rigorosa de domínio real + FSRS-5 unificado (`fsrs-5-v1`):** concluir 100% da leitura isolada trava o domínio demonstrado em `<= 15%` (`v12`/`v18`) ou `<= 20%` (`v15`/`v16`); o status `mastered` exige aproveitamento prático, independência de dicas, aprovação em exercício inédito de transferência e retenção espaçada ativa.
5. **Isolamento absoluto de dados de adversários:** partidas com `ownership = 'opponent'` nunca contaminam estatísticas pessoais, diagnósticos `Player Intelligence`, lacunas de repertório nem recomendações de estudo em academias/livros.

---

## 4. Auditoria Git, Branches e Estado do Remoto (`2026-12-04`)

- **Cadeia linear validada integrada à `main`:** todas as branches concluídas (`fix/audit-0.4.1-baseline`, `feat/personal-history-profiles-sync`, `feat/professional-analysis-engine`, `feat/player-intelligence`, `feat/opening-intelligence`, `feat/academy-adaptive-coach`, `feat/android-mobile-tauri2`, `feat/portable-backup-exchange`, `feat/competitive-prep-pro`, `release/1.0.0-rc.1` e `feat/chessforge-academy-platform` até `v18`) compõem uma única linha evolutiva sem conflitos e foram consolidadas em `main` e publicadas em `origin/main`.
- **Branch divergente preservada sem merge (`feat/persistent-uci-streaming` — `a42554b`):** protótipo inicial de streaming UCI criado em `2026-11-30` antes da refatoração `main.rs → lib.rs` (`73781da`) e integralmente superado pela arquitetura multiplataforma `EngineBackend`/`EngineSession` de `fefa8af`. Apresenta conflito estrutural em 12 arquivos (`git merge-tree` código `1`), sendo **preservada localmente intacta** (sem exclusão nem merge em `main`).
- **Workflows CI:** [`.github/workflows/windows.yml`](.github/workflows/windows.yml) (compilação + empacotamento NSIS 3.13 com verificação SHA-256) e [`.github/workflows/android.yml`](.github/workflows/android.yml) (testes host + APK debug `arm64-v8a` com `gradlew` `100755` e versão dinâmica).

---

## 5. Verificações Executadas nesta Consolidação (`2026-12-04`)

- **`npm run build` (`tsc --noEmit && vite build`):** aprovado em `4,12 s` (`0` erros TypeScript).
- **`npm test` (Vitest):** **38/38 aprovados** em 10 arquivos (`1,27 s`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com **`0` avisos**.
- **`cargo test --locked`:** **131/131 aprovados** (`58` unitários + `73` de integração SQLite `v1 → v18`).
- **Testes reais com Stockfish 19 oficial (`--ignored`):** **2/2 aprovados** (`native_integration` e `analysis_subsystem`, sessão persistente + lote com cache).
- **`npm run test:e2e` (Playwright no Microsoft Edge):** **29/29 fluxos aprovados** (`23,2 s`), cobrindo os 14 módulos em desktop (`1440×900`) e mobile Android (`390×844` / `844×390`), modo offline e acessibilidade.
- **Auditorias de segurança:** `npm audit --audit-level=low` (**`0` vulnerabilidades**) e `cargo audit --file src-tauri/Cargo.lock` (**`0` vulnerabilidades**, código `0`).
- **Build de produção Windows x64 (`v18`):**
  - `src-tauri/target/release/chessforge.exe` — SHA-256 `6DC5AD9D3F79C5EE38EEC615AECA0F16CA39FD799A6553303FE08C495C8DD160`
  - `src-tauri/target/release/bundle/nsis/ChessForge_1.0.0-rc.1_x64-setup.exe` (`6,68 MiB`) — SHA-256 `0365E7A400137E185CEE80BBAC02334DD197F9AC8E0B44902E7A9DA42BEBB5BF`

---

## 6. Limitações, Bloqueios e Próximas Etapas

### Limitações e bloqueios externos conhecidos
1. **Hardware Android físico (`adb devices` vazio neste ambiente):** APK/AAB `arm64-v8a` compilam e passam nos testes de contrato/viewport, mas a validação presencial em smartphone ARM64 físico (SAF nativo, rotação, bateria/térmico e `libstockfish.so` real) permanece obrigatória antes da tag `v1.0.0`.
2. **Renderização inline de PDF bruto no Android WebView:** no Modo 1 (`Leitura acompanhada`), o WebView padrão do Android pode não renderizar `application/pdf` inline em `<iframe>` como o WebView2 do Windows; o painel de referências de página, FENs, notas e tabuleiro alternável funciona integralmente e pacotes `cf-book-pack-v1` dispensam o PDF no Android.
3. **Requisitos pré-release `1.0.0` definitiva:** definição do arquivo `LICENSE` próprio pelo titular do repositório, instalação/desinstalação NSIS em máquina Windows limpa e assinatura Authenticode / Google Play.
4. **Otimização técnica opcional:** chunk JS principal em `1.094,84 kB` minificado (`307,74 kB` gzip) — candidato a *code-splitting* por rota (`React.lazy`) em etapa dedicada.

### Próximas etapas imediatas
1. **Executar o Complemento `16-B`** em lotes controlados (**1 livro/documento por vez**, leitura seletiva, sem anexar múltiplos PDFs simultaneamente no prompt).
2. Expandir pacotes autorizados `cf-book-pack-v1` e lotes `.pgn` verificados rumo às ~825 partidas históricas dos 12 GMs prioritários.
3. Realizar validação presencial em dispositivo Android físico e máquina Windows limpa para corte da `1.0.0` final.
