# Changelog — ChessForge

Todas as alterações relevantes do ChessForge estão registradas neste documento (formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e [SemVer 2.0](https://semver.org/lang/pt-BR/)).

---

## [1.0.0-rc.4] — 2026-12-15 *(Estabilidade Android 4 KB/16 KB, Onboarding Personalizado, Treino de Hoje e Modo Simples vs. Avançado)*

### Corrigido (Fase 19.1 — Bloqueador Crítico P0 Android)
- **Crash imediato na abertura do APK Android (`"ChessForge parou"`):**
  - Causa raiz forense comprovada via `adb logcat -b crash -d` e simbolicação contra `mapping.txt`: em `src-tauri/gen/android/app/build.gradle.kts`, o build `release` ativava R8 (`isMinifyEnabled = true`) sem `getDefaultProguardFile("proguard-android-optimize.txt")` e com `proguard-rules.pro` vazio, removendo `SerializationFeature.values()` usado por reflexão pelo Jackson dentro de `app.tauri.plugin.PluginManager.<clinit>()` ([ANDROID_CRASH_REPORT.md](ANDROID_CRASH_REPORT.md)).
  - Adicionado `getDefaultProguardFile("proguard-android-optimize.txt")` e regras completas em `src-tauri/gen/android/app/proguard-rules.pro` preservando enums, Jackson, Tauri/Wry, JNI, `@JavascriptInterface` e metadados Kotlin/AndroidX.
- **Compatibilidade real com Android 15/16 (páginas de memória de 16 KB) e PIE API 24+:**
  - Adicionado `.cargo/config.toml` com `-C link-arg=-Wl,-z,max-page-size=16384` para `aarch64-linux-android` e `x86_64-linux-android` (`libchessforge.so` 100% em `PT_LOAD align 2**14`).
  - Atualizados `scripts/prepare-bundled-stockfish.ps1` e `scripts/prepare-bundled-stockfish.sh` para compilar o código-fonte oficial `sf_19` (SHA-256 verificado) + rede NNUE oficial `nn-1a298aa575a0.nnue` (SHA-256 verificado) com NDK 27 em modo **PIE (`ET_DYN`) + alinhamento ELF 16 KB (`align 2**14`) + API 24+**, mantendo conformidade integral GPLv3.
  - Verificação automatizada de alinhamento ELF 16 KB adicionada a `.github/workflows/android.yml` (agora compilando build release com R8!) e `.github/workflows/release.yml`.
- **Qualidade nativa Android capturada ao vivo em emuladores Android 15 (4 KB e 16 KB):**
  - Contraste adequado da barra de status/navegação em `MainActivity.kt` (`SystemBarStyle.dark`), safe-area superior/inferior sem sobreposição com a barra de gestos e correção da barra de avaliação (`EvalBar`) em largura total acima do tabuleiro mobile.
  - Removidos `.expect()` na inicialização dos pipes UCI (`src-tauri/src/engine.rs`) e protegida a restauração do rascunho de workspace em `src/App.tsx`.

### Adicionado (Fases 19.2–19.6 — Onboarding, Treino de Hoje, Minha Evolução e Modo Simples)
- **Migração SQLite não destrutiva `v19` (`src-tauri/migrations/019_onboarding_goals_and_training.sql` + `src-tauri/src/onboarding.rs`):**
  - Preferências portáveis de experiência em `application_settings` (`show_advanced_technical = 0` por padrão, `enable_gamification = 1`, `reduce_animations = 0`, `sound_effects = 1`, `informal_blunder_label = 0`, `active_profile_id`), transportadas no formato `cf-backup-v1` (schema `v19`).
  - Entidades isoladas por perfil (`profile_key`): `onboarding_profiles`, `player_rating_history` (separado rigorosamente por plataforma e modalidade), `training_goals` (curto/médio/longo prazo com nota construtiva de realismo), `training_availability` (orçamento por dia da semana + dias de descanso), `daily_training_tasks`, `coach_plan_adjustments` e `pedagogical_achievements`.
- **Onboarding personalizado em 11 etapas (`src/components/OnboardingWizard.tsx`, [ONBOARDING.md](ONBOARDING.md)):**
  - Fluxo progressivo offline com rascunho salvo, botão *Voltar*, etapas opcionais puláveis, convite não destrutivo para usuários existentes, diagnóstico rápido opcional e resumo visual *"Seu plano está pronto"*.
- **Treino de hoje, Rotina semanal e Minha evolução (`src/components/TodayWorkoutView.tsx`, [PERSONALIZED_TRAINING.md](PERSONALIZED_TRAINING.md), [ADAPTIVE_COACH.md](ADAPTIVE_COACH.md), [RATING_GOALS.md](RATING_GOALS.md)):**
  - Atividades diárias vinculadas diretamente aos módulos reais, cronômetro que conta apenas tempo com a janela ativa, respeito rigoroso ao orçamento diário e aos dias de descanso (inclusive na sequência de estudo), gráficos de rating estritamente separados por plataforma/modalidade e gamificação pedagógica opcional.
- **Modo Simples por padrão + Modo Avançado opcional (`PreferencesContext.tsx`, `src/domain/terminology.ts`, [TERMINOLOGY_GUIDE.md](TERMINOLOGY_GUIDE.md)):**
  - Preferência global persistida **"Mostrar informações técnicas avançadas"** (desativada por padrão em `Configurações → Aparência e experiência`).
  - No Modo Simples, oculta `RD ±220`, `FSRS-5`, `ACPL`, `MultiPV`, `NNUE`, `FTS5`, `Pipeline Editorial` e títulos em inglês nas telas principais, mantendo 100% da terminologia enxadrística legítima e todas as métricas avançadas acessíveis sob demanda.
  - Pesquisa documental e avaliação heurística registradas em [UX_RESEARCH.md](UX_RESEARCH.md).

---

## [1.0.0-rc.3] — 2026-12-09 *(Confiabilidade da Engine em Variantes, Maturidade UX/UI e Correção de CI Android/Release)*

### Corrigido (Etapa 18.1 — Confiabilidade Analítica)
- **Bug crítico da barra de avaliação em variantes (`GameReview.tsx` / `EvalBar.tsx` / `evaluation.ts`):**
  - Extraído controlador compartilhado [`src/hooks/useInteractiveAnalysis.ts`](src/hooks/useInteractiveAnalysis.ts) com `nextEngineRequestId()` global, identidade composta por histórico completo (`rootFen|uciMoves|fen`), preempção interativa, cancelamento idempotente, detecção determinística de xeque-mate/empate e controle térmico Android.
  - Introduzido contrato explícito de perspectiva `WhiteEval` (`uciLineToWhiteEval`, `evalSnapshotToWhiteEval`, `terminalWhiteEval`), eliminando inversões duplicadas e congelamentos em `~0,1` ao alternar turnos ou inverter o tabuleiro.
  - Separados estritamente **Modo Revisão da Partida** (usando `evalBefore` em `cursor === 0` e `evalAfter` em `cursor > 0`) e **Modo Exploração de Variantes** (análise Stockfish ao vivo a cada lance alternativo, sem vazar diagnóstico histórico nem desenhar setas ilegais de `fenBefore` sobre `fenAfter`).
  - Proteção contra respostas atrasadas em `loadGameAnalysis`, preservação de cursor/variante ao concluir jobs de outras partidas na fila e compatibilidade total com engine embarcada (`embeddedEngineAvailable`).
  - Nova suíte de regressão E2E [`tests/variant-analysis-regression.spec.ts`](tests/variant-analysis-regression.spec.ts), novos testes unitários em [`src/domain/evaluation.test.ts`](src/domain/evaluation.test.ts) e nova regressão nativa com **Stockfish 19 real** em [`src-tauri/tests/analysis_subsystem.rs`](src-tauri/tests/analysis_subsystem.rs) ([ENGINE_REGRESSION_REPORT.md](ENGINE_REGRESSION_REPORT.md)).
- **Workflows Android & Release Unificada (CI/CD):**
  - Corrigida falha do `android-actions/setup-android@v3` no `ubuntu-26.04` (pacote legado `tools`) declarando explicitamente `packages: 'platform-tools platforms;android-36 build-tools;36.0.0 ndk;27.2.12479018'` em [`.github/workflows/android.yml`](.github/workflows/android.yml) e [`.github/workflows/release.yml`](.github/workflows/release.yml).
  - Endurecimento de [`release.yml`](.github/workflows/release.yml): permissão `contents: write` restrita apenas ao job de publicação, validação estrita de tag sem interpolação de shell, verificação de ABI/assinatura/`0 .exe` no APK antes do upload e `sha256sum -c` antes de criar a GitHub Release.
  - Definido `"versionCode": 1000003` explícito em [`src-tauri/tauri.android.conf.json`](src-tauri/tauri.android.conf.json) garantindo atualização contínua sobre `1.0.0-rc.2`.

### Aprimorado (Etapas 18.2–18.4 — Design System, Navegação e Experiência do Jogador)
- **Navegação por intenção do jogador:** reorganização da barra lateral desktop (`Início`, `Jogar e Analisar`, `Treinar`, `Estudar`, `Evoluir`, `Preferências`), renomeação `Banco de partidas → Minhas partidas`, remoção de "Módulos planejados" da barra operacional e nova navegação inferior mobile (`Início`, `Treinar`, `Analisar`, `Estudar`, `Mais`) com gaveta categorizada e proteção contra sobreposição por safe-area.
- **Visão Geral orientada à ação ([`OverviewView.tsx`](src/components/OverviewView.tsx)):** foco em *Continuar de onde parou*, *Treinamento recomendado*, *Treinar e estudar agora*, *Sua evolução* e *Partidas recentes* (com botão direto **Revisar**), removendo detalhes técnicos de SQLite/UCI da tela inicial.
- **Divulgação progressiva, métricas legíveis e Modo de concentração:** métricas em português natural (`Avaliação antes`, `Avaliação depois`, `Mudança na avaliação`, `Precisão do lance`, `Perda estimada de chance de vitória` em `p.p.`, `Erro grave` como padrão + opção informal `Capivarada` em Configurações), detalhes técnicos recolhidos em `<details>`, Configurações organizadas em 5 categorias e **Modo de concentração** na Análise e na Revisão.
- **Documentação de maturidade de produto:** [`UX_AUDIT.md`](UX_AUDIT.md), [`UX_FEATURE_MIGRATION.md`](UX_FEATURE_MIGRATION.md), [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md), [`UX_GUIDELINES.md`](UX_GUIDELINES.md) e [`ENGINE_REGRESSION_REPORT.md`](ENGINE_REGRESSION_REPORT.md).

---

## [1.0.0-rc.2] — 2026-12-08 *(Release Candidata Tudo-em-Um — Windows x64 + Android `arm64-v8a`)*

### Adicionado
- **Distribuição Tudo-em-Um com Stockfish 19 Oficial Embarcado (`Zero Config`):**
  - Scripts reproduzíveis [`scripts/prepare-bundled-stockfish.ps1`](scripts/prepare-bundled-stockfish.ps1) e [`scripts/prepare-bundled-stockfish.sh`](scripts/prepare-bundled-stockfish.sh) com verificação estrita de SHA-256 dos binários oficiais **Stockfish 19 (`sf_19`)** para Windows x64 (`stockfish-windows-x86-64.exe`) e Android `arm64-v8a` (`jniLibs/arm64-v8a/libstockfish.so`).
  - Conformidade GPLv3 completa para sidecar isolado: inclusão de [`licenses/stockfish/COPYING.txt`](licenses/stockfish/COPYING.txt), [`licenses/stockfish/AUTHORS.txt`](licenses/stockfish/AUTHORS.txt), referência ao código-fonte oficial `sf_19` e atualização integral de [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
  - Autodescoberta automática da engine embarcada (`detect_bundled_stockfish()` em `src-tauri/src/engine.rs`, fallback transparente em `persistence.rs` e `engines_hub.rs`, `android:extractNativeLibs="true"` no `AndroidManifest.xml`), permitindo analisar posições no 1º clique sem downloads adicionais, preservando suporte opcional a engines UCI externas no Windows.
- **Conteúdo Inicial Pré-Instalado (13 Livros Offline):**
  - Pré-embutimento via `include_str!` dos dois cadernos autorais verificados (`Caderno Tático I — Fundamentos e Reconhecimento Tático` e `Caderno Tático II — Ataques Descobertos, Duplos e Garfos`) em `src-tauri/src/books/seed.rs`, somando **13 livros interativos** prontos offline desde a instalação.
- **Painel Real de Visão Geral & Diagnóstico Técnico:**
  - Novo comando nativo `load_dashboard_snapshot` exibindo métricas reais do SQLite em [`OverviewView.tsx`](src/components/OverviewView.tsx) (ratings por plataforma, precisão média, V/E/D, top aberturas, revisões FSRS-5, livros, torneios e próxima ação sugerida).
  - Novo comando nativo `get_technical_diagnostics` e painel de diagnóstico/licenças com exportação sanitizada em JSON em [`SettingsView.tsx`](src/components/SettingsView.tsx).
- **Release Automation, Templates e Documentação de Lançamento:**
  - Workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) para compilação e publicação automática de releases tudo-em-um (Windows NSIS + Portátil ZIP + Android `arm64-v8a` APK + checksums SHA-256) ao publicar tags `v*`, e atualização de `windows.yml` e `android.yml`.
  - 6 templates de issue em [`.github/ISSUE_TEMPLATE/`](.github/ISSUE_TEMPLATE/) (`bug-windows.md`, `bug-android.md`, `chess-validation.md`, `engine-analysis.md`, `book-content.md`, `feature-request.md`).
  - Novos documentos: [`FEATURE_MATRIX.md`](FEATURE_MATRIX.md), [`TEST_REPORT.md`](TEST_REPORT.md), [`BOOKS_AUDIT_REPORT.md`](BOOKS_AUDIT_REPORT.md), [`BOOKS_COVERAGE_REPORT.md`](BOOKS_COVERAGE_REPORT.md), [`CHAMPIONSHIP_MODE.md`](CHAMPIONSHIP_MODE.md), [`USER_TESTING_CHECKLIST.md`](USER_TESTING_CHECKLIST.md), [`RELEASE_NOTES.md`](RELEASE_NOTES.md), [`FINAL_RELEASE_REPORT.md`](FINAL_RELEASE_REPORT.md) e capturas reais da interface em [`docs/screenshots/`](docs/screenshots/).
- **Book Content Processor — Complemento 16-B.1 (`2026-12-07` a `2026-12-08`, [BOOK_PIPELINE.md](BOOK_PIPELINE.md)):**
  - Pipeline modular em Python ([`tools/book_pipeline/`](tools/book_pipeline/)) com **0 dependências GPL/AGPL** (`pypdf` BSD-3-Clause, `pypdfium2` BSD-3-Clause/Apache-2.0, `opencv-python-headless` Apache-2.0, `rapidocr-onnxruntime` Apache-2.0 + `onnxruntime` MIT e motor FIDE próprio em [`chess_rules.py`](tools/book_pipeline/chess_rules.py), descartando `PyMuPDF` AGPL-3.0 e `python-chess` GPL-3.0+).
  - Esquemas formais JSON Schema 2020-12 em [`schemas/books/`](schemas/books/) (`book-inventory`, `extracted-position`, `batch-checkpoint` e `cf-book-pack-v1`) e guias de curadoria em [`docs/books/`](docs/books/).
  - CLI incremental com 10 comandos (`inventory`, `select-book`, `select-pages`, `process-batch`, `validate-positions`, `status`, `resume`, `export-authorized`, `import-app`, `report`), limite estrito de lotes (`<= 10` páginas), correção de rotação OpenCV, grade 8×8, OCR localizado, decodificação determinística `font_glyph_decode` (Merida/Chessole) e curadoria inicial de *Xadrez Vitorioso: Táticas* (págs. físicas `1–40`, `40/212 = 18,87%`).

### Corrigido e Atualizado na `1.0.0-rc.2`
- **Segurança (`cargo audit`):** atualizado `serde_json` `1.0.154 → 1.0.157` (corrigindo `RUSTSEC-2026-0649` e `RUSTSEC-2026-0650`) e `pin-project-lite` `0.2.18 → 0.2.19`, com SBOM CycloneDX 1.5 regenerado (`659` componentes, `0` vulnerabilidades e `0` GPL/AGPL em runtime).
- **Resiliência da UI:** degradação graciosa em `OverviewView.tsx` quando `load_dashboard_snapshot` não está disponível no modo navegador/mock (`29/29` Playwright E2E).

### Alterações Consolidadas desde `1.0.0-rc.1` (`SQLite v12 → v18`)
- **Consolidação de Contexto, Governança Documental e Blindagem Git/CI (`2026-12-04`):**
  - Sincronização integral de [PROJECT_STATE.md](PROJECT_STATE.md), [HANDOFF.md](HANDOFF.md), [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md), [ROADMAP.md](ROADMAP.md), [TESTING.md](TESTING.md), [PLATFORM_PARITY.md](PLATFORM_PARITY.md) e [README.md](README.md) com o estado real verificado (`SQLite v18`, 14 módulos).
  - Blindagem preventiva em [`.gitignore`](.gitignore) contra inclusão acidental de PDFs comerciais/privados (`*.pdf`, `private_library_pdfs/`), bancos SQLite pessoais (`*.sqlite*`, `*.db`), backups `.cfbackup`, chaves criptográficas e temporários.
  - Alinhamento de permissão executável (`100755`) em `src-tauri/gen/android/gradlew` e nomeação dinâmica de versão em [`.github/workflows/android.yml`](.github/workflows/android.yml).
- **ChessForge Interactive Books — Complemento 16-A (migração SQLite `v18`, `2026-12-03`):**
  - Aba independente **`Livros`** (coexistindo com **`Biblioteca`**, totalizando **14 módulos** no Windows x64 e Android `arm64-v8a`) com busca, filtros, ordenação e favoritos nas **11 categorias obrigatórias** (`Fundamentos`, `Aberturas`, `Táticas`, `Combinações`, `Meio-jogo`, `Estratégia`, `Ataque`, `Defesa`, `Finais`, `Partidas de mestres`, `Preparação competitiva`).
  - **4 modalidades independentes de estudo:** `Modo 1 — Leitura acompanhada` (lado a lado no Windows e painéis alternáveis no Android com PDF pessoal anti-DRM), `Modo 2 — Curso interativo`, `Modo 3 — Treinamento` (ocultando soluções e avaliações durante tentativas) e `Modo 4 — Revisão` integrada ao **FSRS-5**.
  - **Leitor Enxadrístico Interativo completo:** navegação lance a lance, autoplay (`0.5x`/`1x`/`2x`), troca de variantes, setas pedagógicas, casas destacadas, identificação de peças, Stockfish MultiPV sob demanda, exploração livre não destrutiva e gravação de variantes pessoais separadas.
  - **20 tipos de unidades pedagógicas** com critérios específicos de avaliação, **5 camadas explícitas de atribuição**, rastreamento honesto de metadados FEN ausentes (`missing_fen_fields_json`), pacotes portáveis **`cf-book-pack-v1`**, recomendações cruzadas com as partidas do jogador (`ownership != 'opponent'`) e transporte criptografado via `cf-backup-v1` (`v18`).
- **ChessForge Library — Prompt 16 (migração SQLite `v17`, `2026-12-03`):**
  - Acervo pesquisável com **12 Grandes Mestres prioritários** (12 obras-primas iniciais 100% reais + meta editorial de ~825 partidas), **4 estudos clássicos** (Saavedra, Réti, Lucena, Philidor) e **14 livros de referência** com análise jurisdicional vida+70 (Project Gutenberg `#33870` e `#5614`).
  - **Biblioteca Privada de PDFs locais** (`private_local_only`, recusa automática anti-DRM `/Encrypt`), **Conversor de Notação** (algébrica, figurinhas e descritiva histórica EN/PT com revisão humana obrigatória) e **Pipeline Editorial** com manifesto SHA-256 e travas contra vazamento privado ou falsa atribuição.
- **ChessForge Strategy Academy — Prompt 15 (migração SQLite `v16`, `2026-12-02`):**
  - Aba própria **`Meio-jogo`** com **28 conceitos originais em `pt-BR`**, **28 partidas modelo** no modo **Adivinhe o Lance** (diferenciando 5 categorias de decisão) e **Laboratório de Cálculo** em **9 categorias** (incluindo cálculo sem mover peças e variantes livres SAN/UCI sem restringir à única PV da engine).
- **ChessForge Endgame Academy — Prompt 14 (migração SQLite `v15`, `2026-12-02`):**
  - Aba própria **`Finais`** com **40 módulos** em 4 níveis (incluindo Saavedra `c8=T!` e Réti `Rg7!`), **10 modos de estudo**, integração **Syzygy** (WDL/DTZ/Mate/50 lances) com fallback transparente Stockfish e conversão automática dos finais reais do jogador.
- **ChessForge Opening Academy — Prompt 13 (migração SQLite `v14`, `2026-12-02`):**
  - Aba própria **`Aberturas`** com **37 famílias obrigatórias** e subvariantes nomeadas sobre `lichess-org/chess-openings` (`CC0-1.0`), dupla validação (`cozy-chess` + `chess.js`), repertórios por modalidade, detecção de lacunas planejado vs. real, prática adaptativa em 3 políticas com **FSRS-5** e pipeline editorial.
- **ChessForge Tactical Academy — Prompt 12 (migração SQLite `v13`, `2026-12-02`):**
  - Aba própria **`Táticas`** com **31 trilhas progressivas**, **12 modos persistentes**, ciclos de repetição intensiva (50–500+) separando posições conhecidas vs. inéditas, importador Lichess CC0 cancelável e 3 pacotes offline leves.
- **Plataforma Educacional & Academia Profissional — Prompt 11 (migração SQLite `v12`, `2026-12-02`):**
  - Arquitetura curricular reutilizável (`Cursos → Módulos → Capítulos → Lições`), pacotes versionados **`cf-edu-pack-v1`** (SHA-256 + `cozy-chess`), **12 tipos pedagógicos de atividade**, política rigorosa de domínio em 4 pilares (leitura isolada limitada a `<= 15%`) e avaliação diagnóstica orientativa sem bloqueios.

---

## [1.0.0-rc.1] — 2026-12-01 *(Release Candidata — aguardando autorização para 1.0.0 definitiva)*

### Adicionado
- **Auditoria final multiplataforma (`release/1.0.0-rc.1`):** alinhamento de versão (`1.0.0-rc.1`) em todos os manifests (`package.json`, `Cargo.toml`, `tauri.conf.json`, lockfiles, Android `tauri.properties` e interface).
- **SBOM CycloneDX 1.5 e inventário auditado de licenças:** script reproduzível [scripts/generate-sbom.mjs](scripts/generate-sbom.mjs) gerando [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json) (524 crates Rust + 135 pacotes npm = 659 componentes; **0 dependências GPL/AGPL**).
- **Benchmarks reais de escala (`release_audit_benchmarks.rs`):** medições reais em modo `--release` para 100, 1.000 e 10.000 partidas (até 170.000 posições indexadas), upgrade legado `v1 → v11`, fluxo 100% offline e validação de limpeza do índice FTS5 pós-restauração.
- **Auditoria automatizada de acessibilidade, temas e responsividade (`tests/release-audit.spec.ts`):** verificação de nomes acessíveis em todos os botões visíveis, ausência de overflow horizontal (desktop 1440px e mobile 390px), temas Claro/Escuro, estado offline e zero erros de console/página.
- **Documentação completa de lançamento:** [INSTALL.md](INSTALL.md), [USER_GUIDE.md](USER_GUIDE.md), [DEVELOPER_GUIDE.md](DEVELOPER_GUIDE.md) e relatório técnico [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md).
- **Preparação Competitiva Pro (Fase 6, migração SQLite v11):**
  - Banco profissional com busca por posição exata (`pos_hash` + verificação completa de `pos_key`), estrutura de peões (`pawn_hash` + `pawn_key`), sequências de lances (SAN/UCI, prefixo e subsequência), abertura CC0, **SQLite FTS5** tolerante a acentos, indexação incremental e paginação por cursor.
  - Preparação para torneios com planos pré-torneio em 6 frentes baseados em evidências, checklist e revisão pós-rodada.
  - Preparação contra adversários com isolamento estrito (`ownership = 'opponent'`), repertório por cor/modalidade, desvios recorrentes, padrões observáveis, IC 95% de Wilson e aviso de incerteza.
  - Múltiplas engines UCI configuráveis no Windows, comparação lado a lado (consenso/dispersão) e sparring com força ajustável (`UCI_LimitStrength`, `UCI_Elo`, `Skill Level`).
  - Tablebases **Syzygy** locais com validação de assinatura mágica (`.rtbw`/`.rtbz`), pacotes compactos recomendados (3–5 peças sem exigir 7 peças completas), integração UCI `SyzygyPath` + oráculo elementar diferenciando WDL, DTZ, mate e regra FIDE dos 50 lances (`CursedWin`/`BlessedLoss`).
  - 7 tipos de relatórios competitivos exportáveis (Markdown, HTML e JSON) com data, filtros, cobertura de análise, metodologia, fonte dos dados e aviso de jogo limpo.
- **Backup Portátil e Intercâmbio Windows ↔ Android (`cf-backup-v1`):**
  - Snapshot SQLite consistente via API **SQLite Online Backup** (`rusqlite::backup::Backup`), escrita atômica, SHA-256 com `float_roundtrip`, criptografia opcional **Argon2id + XChaCha20-Poly1305** com AAD, modos `import`/`merge`/`restore`, confirmação explícita, snapshot `.pre-restore.bak` e preservação absoluta de `engine_path`.
- **Versão Android (Tauri 2 Mobile, `arm64-v8a`):**
  - Arquitetura compartilhada no mesmo repositório (`tauri.android.conf.json`), `reqwest` com `rustls`, tabuleiro migrado para **Pointer Events**, navegação inferior + gaveta tátil, retrato/paisagem, safe areas, botão Voltar, `AndroidNativeLibraryBackend` compatível com W^X/SELinux, gestão térmica/bateria, SAF/Web Share e geração de APK + AAB.
- **ChessForge Academy & Adaptive Coach (migração v10):**
  - Importador streaming `.csv`/`.csv.zst` da base Lichess CC0 (`ruzstd` MIT) aplicando `Moves[0]`, currículo original, gerador de exercícios com 7 critérios, laboratórios (tática, cálculo sem mover peças, finais, defesa, conversão, prática vs. Stockfish) e Treinador Adaptativo `cf-coach-v1`.
- **Opening Intelligence & FSRS-5 (migração v9):**
  - Base oficial CC0 `lichess-org/chess-openings` (3.865 linhas), explorador local com transposições, árvore de repertório persistente em grafo acíclico com PGN aninhado `(...)` e repetição espaçada **FSRS-5**.
- **Player Intelligence (migração v8):**
  - Extração de características, motivos táticos verificáveis, classificação multi-rótulo em 19 padrões, IC 95% de Wilson, evolução longitudinal, separação de ratings por plataforma e drill-down para a Revisão.
- **Engine Stockfish Persistente e Análise Completa (migração v7):**
  - `EngineBackend`/`EngineSession` persistente com streaming Tauri `Channel`, fila persistente em segundo plano, cache SHA-256 ciente de repetição e regra dos 50 lances, métrica `cf-eval-v1`, revisão interativa e PGN anotado não destrutivo.
- **Perfis Locais, Múltiplas Contas e Sincronização Completa (migração v6):**
  - Perfis locais com múltiplas contas Chess.com/Lichess, normalização de ritmos/modalidades, histórico `sync_runs`, retomada HTTP 429 e reconciliação de propriedade/cor.

### Corrigido na auditoria `1.0.0-rc.1`
- Adicionado `android:allowBackup="false"` em `AndroidManifest.xml` para impedir cópia crua automática do banco SQLite WAL pelo Android Auto Backup fora do formato criptografado `cf-backup-v1`.
- Adicionada limpeza explícita da tabela virtual `games_fts` durante `BackupMode::Restore`, eliminando entradas órfãs de busca textual pós-restauração.
- Corrigido parsing de roque UCI (`cozy_chess::util::parse_uci_move`) em `pro_db.rs`, `engines_hub.rs` e `syzygy.rs` e leitura direta do 5º campo `halfmove_clock` da FEN em `syzygy.rs`.
- Alinhada a exibição de versão na barra lateral (`Sidebar.tsx`) diretamente ao `package.json`.

---

## [0.4.1] — Baseline estabilizada Windows x64
- Correção do empacotamento NSIS 3.13 com validação dupla de integridade (`scripts/prepare-nsis-tools.ps1`), separação de compilação e empacotamento no CI Windows, melhorias de deduplicação, tombstones restauráveis e segurança IPC/CSP.
