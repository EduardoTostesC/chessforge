# ChessForge

**Estação local-first de análise e treinamento competitivo de xadrez em português brasileiro.**

Construído com **Tauri 2**, **React 19**, **TypeScript**, **Rust**, **SQLite (WAL + FTS5)** e integração nativa com **Stockfish via UCI**, em arquitetura compartilhada para **Windows x64** e **Android (`arm64-v8a`)**.

> **Versão atual:** `1.0.0-rc.1` *(release candidata — `SQLite v18`, 14 módulos)* · **Plataformas:** Windows x64 (NSIS) e Android `arm64-v8a` (APK / AAB) · **Idioma:** Português do Brasil (`pt-BR`) · **Dados:** 100% locais por padrão

**Continuidade rápida:** [Estado do Projeto (`PROJECT_STATE.md`)](PROJECT_STATE.md) · [Handoff (`HANDOFF.md`)](HANDOFF.md) · [Estado da Implementação](IMPLEMENTATION_STATUS.md) · [Book Pipeline (`BOOK_PIPELINE.md`)](BOOK_PIPELINE.md)  
**Documentação essencial:** [Interactive Books](INTERACTIVE_BOOKS.md) · [Arquitetura de Livros](BOOKS_ARCHITECTURE.md) · [Formato `cf-book-pack-v1`](BOOK_CONTENT_FORMAT.md) · [Importação de Livros](BOOK_IMPORT.md) · [Paridade Windows/Android](PLATFORM_PARITY.md) · [Tactical Academy](TACTICAL_ACADEMY.md) · [Opening Academy](OPENING_ACADEMY.md) · [Endgame Academy](ENDGAME_ACADEMY.md) · [Strategy Academy](STRATEGY_ACADEMY.md) · [ChessForge Library](LIBRARY.md) · [Fontes de Conteúdo](CONTENT_SOURCES.md) · [Política de Conteúdo](CONTENT_POLICY.md) · [Currículo da Academia](CURRICULUM.md) · [Formato de Pacotes (`cf-edu-pack-v1`)](CONTENT_FORMAT.md) · [Metodologia Pedagógica](PEDAGOGY.md) · [Algoritmos de Treinamento](TRAINING_ALGORITHM.md) · [Instalação e Atualização](INSTALL.md) · [Guia do Usuário](USER_GUIDE.md) · [Guia do Desenvolvedor](DEVELOPER_GUIDE.md) · [Changelog](CHANGELOG.md) · [Auditoria `1.0.0-rc.1`](RELEASE_AUDIT_1.0.0-rc.1.md) · [Backup Portátil (`cf-backup-v1`)](BACKUP_FORMAT.md) · [SBOM CycloneDX](sbom/chessforge-sbom.cdx.json)

---

## Princípios do projeto

- **Local-first e privacidade por padrão:** partidas, estudos, preferências e histórico ficam armazenados localmente em SQLite (`chessforge.sqlite3`), sem necessidade de conta própria nem dependência de nuvem.
- **Validação defensiva em duas camadas:** posições FEN, cabeçalhos PGN e lances são validados no domínio TypeScript (`chess.js`) e revalidados de forma independente em Rust (`cozy-chess`) antes de persistência ou envio à engine.
- **Arquitetura separada e fora da thread de UI:** SQLite, processamento HTTPS e protocolo UCI rodam em tarefas bloqueantes/assíncronas no Rust; importação PGN em lotes e validação remota rodam em Web Workers dedicados.
- **Uso ético e procedência explícita:** a assistência da engine destina-se ao estudo pós-partida e análise de posições; todo material didático ou base aberta registra origem e licença ([CONTENT_POLICY.md](CONTENT_POLICY.md)).

---

## O que já funciona na `1.0.0-rc.1` (`SQLite v18` — 14 Módulos)

### 1. Mesa de análise enxadrística
- **Peças Staunton vetoriais SVG autorais** ([`ChessPiece.tsx`](src/components/ChessPiece.tsx)): nitidez total em qualquer escala DPI do Windows (100%–200%), nos temas **Escuro** e **Claro**, sem dependência de fontes Unicode pesadas.
- **Tabuleiro interativo completo:** clique ou arraste na casa inteira, promoção acessível, roque, *en passant* com anel de captura, destaque de último lance, xeque, xeque-mate, afogamento, material insuficiente e empate reivindicável (tripla repetição / 50 lances).
- **Faixas de jogadores e saldo material:** exibe nomes, ratings Elo (quando presentes no PGN), indicador de turno ativo, peças capturadas e vantagem material (`+1`, `+3`, …), invertendo automaticamente com o tabuleiro.
- **Linha de exploração não destrutiva:** mova peças livremente a partir de **qualquer lance no meio da partida** (ou de PGNs com variantes) para testar ideias e linhas da engine sem corromper o PGN original; navegue dentro da variante com `←`/`→`, desfaça lances ou volte à linha principal em um clique.
- **Ferramentas visuais de cálculo:** barra de avaliação vertical alinhada ao tabuleiro (curva logística calibrada), seta do melhor lance da engine, seta de preview ao passar o mouse sobre variantes PV e **marcações manuais com botão direito** (clique para destacar casa, arraste para desenhar setas de cálculo).
- **Notação PGN e FEN:** importação (exigindo `SetUp "1"` com `FEN`), cópia rápida de PGN ou FEN, exportação com nome de arquivo sugerido pelos jogadores e auto-scroll interno do histórico de lances.

### 2. Engine Stockfish local via UCI
- Execução local do executável oficial do **Stockfish** (sem shell, `CREATE_NO_WINDOW` no Windows), instalado separadamente pelo usuário.
- **Histórico completo de lances (`position fen <root> moves ...`):** enviado e validado em Rust para que a engine reconheça corretamente repetições anteriores à posição exibida.
- **Três perfis configurados** (`Rápido`, `Padrão`, `Profundo`) com limites de profundidade, tempo, MultiPV, hash e ajuste automático de `Threads` aos núcleos da máquina.
- **`MultiPvTracker`:** preserva o snapshot completo mais profundo de variantes (sem perder linhas 2..N quando o tempo encerra uma iteração pela metade) e protege avaliações exatas contra sobrescrita por `lowerbound`/`upperbound`.
- **Suporte a posições terminais (`mate 0` / `cp 0`), barra visual WDL** (Vitória / Empate / Derrota na perspectiva das brancas), **linhas PV clicáveis** para testar o lance no tabuleiro, **análise automática opcional ao navegar**, cancelamento automático ao mudar de posição e encerramento gracioso.

### 3. Banco de partidas profissional e sincronização local (`SQLite v18`, WAL + FTS5)
- **Importação PGN em lotes via Web Worker:** lê arquivos UTF-8 estritos com uma ou várias partidas (também aplicado na importação individual em `PGN / FEN`), mede o limite de 256 KiB em bytes UTF-8 reais, trata quebras CR-only, separa registros sem lances, recupera após aspas abertas em tags e conserva lotes já gravados em caso de cancelamento.
- **Deduplicação determinística (SHA-256) e tombstones:** preserva o PGN original (incluindo comentários, NAGs e variantes), distingue partidas legitimamente diferentes no mesmo dia via `UTCTime`/`StartTime`/`Link` e identidade de plataforma, e grava tombstones (`deleted_game_sources`, migração v5) para impedir que partidas sincronizadas excluídas voltem na próxima sincronização.
- **Metadados completos na interface:** extração e backfill (migração v4) de **ECO**, **ratings Elo**, **modalidade** e **controle de tempo** (tanto de PGNs locais quanto de partidas sincronizadas).
- **Busca e gestão:** busca multi-termo tolerante a acentos (por jogador, evento ou ECO), filtros por **Origem** (`PGN local`, `Chess.com`, `Lichess`) e **Resultado**, paginação por cursor (30 partidas por página) com contagem total em snapshot transacional e **exclusão segura em dois passos**.

### 4. Sincronização de partidas públicas (Chess.com e Lichess)
- Importa partidas públicas concluídas de xadrez clássico usando apenas o nome de usuário (sem senha nem token).
- **Sincronização incremental real:** cache mensal com `ETag`/`Last-Modified` no Chess.com e janela sobreposta de 7 dias com cursor por conta no Lichess, além de opção para **Revisar histórico completo**.
- **Eficiência e resiliência:** pré-filtra IDs já existentes em `game_sources` antes de acionar o Web Worker, isola erros por partida, persiste pausas de `HTTP 429` (`Retry-After`), valida domínios oficiais sobre HTTPS e executa encerramento coordenado ao fechar o aplicativo (`SyncState::shutdown()`).

### 5. Academias Especializadas, Biblioteca Histórica, Livros Interativos e Preparação Competitiva
- **Academias Completas com FSRS-5 (`v12`–`v16`):** **Táticas** (31 trilhas, 12 modos, ciclos 50–500+, base Lichess CC0), **Aberturas** (3.865 linhas ECO CC0, 37 famílias, repertórios em DAG e lacunas reais), **Meio-jogo** (28 conceitos, 28 partidas modelo no modo Adivinhe o Lance em 5 categorias e Laboratório de Cálculo em 9 categorias) e **Finais** (40 módulos, 10 modos, tablebases **Syzygy** WDL/DTZ/50 lances e finais das próprias partidas).
- **Biblioteca Histórica (`ChessForge Library`, `v17`):** 12 Grandes Mestres prioritários (obras-primas iniciais verificadas + meta ~825 partidas), 4 estudos clássicos, 14 livros de referência, Biblioteca Privada de PDFs locais anti-DRM (`/Encrypt`), Conversor de Notação algébrica/descritiva histórica EN/PT com revisão humana e Pipeline Editorial.
- **Livros Interativos (`ChessForge Interactive Books`, `v18`):** aba independente **`Livros`** nas 11 categorias, 4 modos independentes (`Leitura acompanhada`, `Curso interativo`, `Treinamento`, `Revisão FSRS-5`), 20 tipos de unidades pedagógicas, 5 camadas explícitas de atribuição, pacotes portáveis `cf-book-pack-v1` e transporte criptografado Windows ↔ Android (`.cfbackup`).
- **Inteligência do Jogador, Treinador Adaptativo e Preparação Pro (`v8`–`v11`):** 19 padrões verificáveis com IC 95% de Wilson, `Adaptive Coach` (`cf-coach-v1`), busca posicional/estrutura de peões/FTS5, torneios, adversários isolados (`ownership='opponent'`), múltiplas engines UCI e 7 relatórios exportáveis.
- **Painel Visão geral e estabilidade:** resume estudo salvo/aberto, estatísticas reais do banco, status do Stockfish e partidas recentes, protegido por `ErrorBoundary` dedicado em português.

---

## Atalhos e controles do enxadrista

| Ação | Atalho / Controle |
| --- | --- |
| Lance anterior / próximo lance | `←` / `→` *(ou botões do histórico; funciona na linha principal e na exploração)* |
| Ir para posição inicial / último lance | `Home` ou `↑` / `End` ou `↓` |
| Inverter orientação do tabuleiro | `F` *(ou botão **Inverter**)* |
| Destacar casa (cálculo) | Clique direito na casa |
| Desenhar seta de cálculo | Arrastar com botão direito de uma casa a outra |
| Limpar seleção / setas / cancelar promoção | `Esc` *(ou clique esquerdo no tabuleiro)* |
| Testar variante da engine | Clique em qualquer linha PV no painel **Engine de análise** |
| Pré-visualizar lance da engine | Passe o mouse sobre uma linha PV |
| Abrir importação / exportação | Botão **PGN / FEN** |

---

## Arquitetura e stack técnica

| Camada | Tecnologia / Caminho | Responsabilidade |
| --- | --- | --- |
| **Apresentação** | React 19, TypeScript, CSS customizado com Preflight do Tailwind 4 (`src/components/`, `src/App.tsx`, `src/styles.css`) | 14 módulos independentes (desktop e Android Pointer Events), peças Staunton SVG, `EvalBar`, `GameReview`, Academias (`Táticas`, `Aberturas`, `Meio-jogo`, `Finais`), `InteractiveBooksView`, `ChessForgeLibraryView`, `PlayerIntelligence`, `AdaptiveCoachView`, `CompetitivePrepView`, `BackupPanel` e `ErrorBoundary` |
| **Domínio enxadrístico** | TypeScript + `chess.js` (`src/domain/`) | Validação independente FEN/PGN, métricas `cf-eval-v1`, conversor de notação EN/PT, validação das academias e livros interativos e divisão streaming de PGN |
| **Infraestrutura Web** | Tauri API + Web Workers (`src/infrastructure/`) | Transporte tipado IPC/Channel, detecção multiplataforma SAF/Share, controle térmico mobile e Web Workers dedicados |
| **Backend nativo** | Rust + Tauri 2 (`src-tauri/src/lib.rs`, `src-tauri/src/`) | Comandos off-thread (`spawn_blocking`), `EngineBackend` persistente (Windows Job Object + Android `libstockfish.so` W^X), fila/cache de análise, academias, biblioteca, livros interativos, FTS5, Syzygy, backup Argon2id + XChaCha20-Poly1305 e sync HTTPS |
| **Banco de dados** | SQLite embutido via `rusqlite` (`src-tauri/migrations/`) | WAL + FTS5 + `synchronous = NORMAL`, chaves estrangeiras e 18 migrações transacionais (`v1–v18`) com `PRAGMA user_version` |
| **Engine** | Stockfish oficial (externo, GPLv3) | Análise UCI local executada em processo filho isolado |

Mais detalhes em [ARCHITECTURE.md](ARCHITECTURE.md), [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) e [ENGINE_PROTOCOL.md](ENGINE_PROTOCOL.md).

---

## Como executar e compilar (Windows x64)

### Pré-requisitos
Windows x64, Node.js 24 LTS, Rust estável (`x86_64-pc-windows-msvc`), Microsoft Edge / WebView2 Runtime e Visual Studio 2022 Build Tools (C++). Detalhes completos em [BUILD_WINDOWS.md](BUILD_WINDOWS.md).

### Desenvolvimento
```powershell
npm ci
npm run tauri -- dev
```

Para experimentar o tabuleiro, peças SVG, exploração e PGN/FEN diretamente no navegador (sem SQLite nem Stockfish nativos):

```powershell
npm run dev
```

### Configurar o Stockfish
1. Baixe uma versão oficial para Windows em [Stockfish Releases](https://github.com/official-stockfish/Stockfish/releases) e extraia o executável `.exe`.
2. Abra **Configurações** no ChessForge e selecione o arquivo `.exe`.
3. Volte à **Análise de partidas**, escolha um perfil e clique em **Analisar posição** (ou ative **Analisar automaticamente ao navegar**).

### Build de produção (executável + instalador NSIS)
```powershell
npm ci
npm run tauri -- build --bundles nsis
```

Artefatos gerados:
- Executável: `src-tauri/target/release/chessforge.exe`
- Instalador NSIS: `src-tauri/target/release/bundle/nsis/`

---

## Testes, qualidade e auditoria

```powershell
npm run build
npm test
npm run test:e2e
npm audit --audit-level=low
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo audit --file src-tauri/Cargo.lock
```

Para executar também os testes nativos contra o **Stockfish oficial real**:

```powershell
$env:CHESSFORGE_TEST_STOCKFISH = 'C:\caminho\stockfish.exe'
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored
```

**Situação verificada em `2026-12-04` (`1.0.0-rc.1` / `SQLite v18`):**
- **38 testes Vitest** aprovados em 10 arquivos (domínio enxadrístico, métricas, academias, conversor de notação, livros interativos e mobile).
- **29 fluxos E2E Playwright** aprovados no Microsoft Edge sobre `vite preview` (cobrindo todos os 14 módulos em desktop `1440×900` e mobile Android `390×844` / `844×390`, modo offline, acessibilidade e zero overflow).
- **131 testes Rust (`58` unitários + `73` de integração SQLite `v1→v18`) + 2 testes reais com Stockfish 19** aprovados + benchmarks `--release` até 10.000 partidas (170.000 posições).
- **0 vulnerabilidades** em `npm audit` e `cargo audit`, **0 avisos** no `cargo clippy -D warnings` e build NSIS Windows x64 (`ChessForge_1.0.0-rc.1_x64-setup.exe`) verificado.

Detalhes completos e limites conhecidos de teste em ambiente real constam em [PROJECT_STATE.md](PROJECT_STATE.md), [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md), [TESTING.md](TESTING.md) e [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md).

---

## Roadmap e visão de evolução (Windows + Android)

O projeto evolui em **8 fases incrementais** — detalhadas com checklist completo em [ROADMAP.md](ROADMAP.md):

| Fase | Escopo | Situação |
| --- | --- | --- |
| **1. Fundação** | App desktop Windows, SQLite, tabuleiro SVG, PGN/FEN, Stockfish UCI e NSIS | **Concluída** (`v0.1.0`–`v0.4.1`) |
| **2. Importação e análise** | Perfis/contas, sync Chess.com/Lichess, engine persistente com streaming, fila/cache SHA-256, `cf-eval-v1` e Revisão | **Concluída** (`v0.5.0`) |
| **3. Academia, Biblioteca e Livros** | Plataforma `cf-edu-pack-v1`, Táticas (`v13`), Aberturas (`v14`), Finais (`v15`), Meio-jogo (`v16`), Biblioteca (`v17`) e Livros Interativos (`v18`) | **Concluída até 16-A** (expansão `16-B+` em curso) |
| **4. Aberturas e revisão** | Base ECO CC0 (`3.865` linhas), explorador com transposições, repertório DAG e revisão espaçada **FSRS-5** | **Concluída** (`v0.7.0`) |
| **5. Treinador adaptativo** | `Player Intelligence` (19 padrões, Wilson CI) + `Adaptive Coach` (`cf-coach-v1`) | **Concluída** (`v0.8.0`) |
| **6. Ferramentas profissionais** | Busca posicional/peões/FTS5, torneios, adversários isolados, multi-engine, Syzygy, relatórios e `.cfbackup` | **Concluída** (~95%; `v0.9.0`) |
| **7. Versão Mobile (Android e iOS)** | App Android `arm64-v8a` Tauri 2 Mobile, Pointer Events, UI mobile, `libstockfish.so` W^X, APK/AAB e CI | **Em andamento** (~80%: Android pronto; teste em aparelho físico e iOS pendentes) |
| **8. Lançamento** | Auditoria `1.0.0-rc.1`, SBOM CycloneDX, benchmarks 10k, guias e artefatos Windows/Android | **Release Candidata pronta** (~85%; faltam `LICENSE`, assinatura e hardware real) |

---

## Documentação completa do repositório

| Documento | Conteúdo |
| --- | --- |
| [PROJECT_STATE.md](PROJECT_STATE.md) | Estado consolidado do projeto, decisões arquiteturais, auditoria Git, testes e pendências |
| [HANDOFF.md](HANDOFF.md) | Guia compacto de continuidade para novas conversas sem estouro de contexto |
| [ROADMAP.md](ROADMAP.md) | Fases 1–8, checklist detalhado do que já foi entregue e do que falta para a `1.0.0` |
| [PLATFORM_PARITY.md](PLATFORM_PARITY.md) | Matriz funcional e técnica de paridade Windows x64 ↔ Android `arm64-v8a` |
| [MOBILE.md](MOBILE.md) | Arquitetura, desafios de engine/UX e marcos da versão Android e iOS |
| [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md) | Auditoria técnica completa, SBOM e benchmarks de escala da `1.0.0-rc.1` |
| [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) | Estado verificado sobre `SQLite v18`, suítes executadas e limites reais |
| [CHANGELOG.md](CHANGELOG.md) | Histórico completo de entregas (`0.1.0` → `1.0.0-rc.1` + `v12`–`v18`) |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Separação de camadas, fluxo IPC/Channel, Web Workers e módulos nativos |
| [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) | Esquema SQLite `v1`–`v18`, FTS5, cache SHA-256, FSRS-5, biblioteca e livros interativos |
| [INTERACTIVE_BOOKS.md](INTERACTIVE_BOOKS.md) | Aba independente `Livros`: 11 categorias, 4 modos, 20 unidades e pacotes `cf-book-pack-v1` |
| [BOOKS_ARCHITECTURE.md](BOOKS_ARCHITECTURE.md) | Arquitetura em camadas e regras de integridade do ChessForge Interactive Books |
| [STRATEGY_ACADEMY.md](STRATEGY_ACADEMY.md) | Academia de meio-jogo: 28 conceitos, Laboratório de Cálculo e Adivinhe o Lance |
| [LIBRARY.md](LIBRARY.md) | Biblioteca histórica: 12 GMs, 14 livros de referência, PDFs privados e conversor de notação |
| [ENGINE_PROTOCOL.md](ENGINE_PROTOCOL.md) | Integração UCI, `PositionHistory`, `MultiPvTracker`, limites e cancelamento |
| [ACCURACY_METRIC.md](ACCURACY_METRIC.md) | Avaliação atual e requisitos da futura métrica de precisão lance a lance |
| [TRAINING_ALGORITHM.md](TRAINING_ALGORITHM.md) | Diretrizes do futuro treinamento adaptativo e revisão espaçada FSRS |
| [DATA_SOURCES.md](DATA_SOURCES.md) | APIs públicas (Chess.com/Lichess), Stockfish e bases abertas futuras (CC0/ECO) |
| [REQUIREMENTS.md](REQUIREMENTS.md) | Requisitos verificáveis e diretrizes de produto |
| [BUILD_WINDOWS.md](BUILD_WINDOWS.md) | Compilação, instalação e desinstalação no Windows x64 |
| [TESTING.md](TESTING.md) | Comandos de teste, cobertura automatizada e auditorias de dependências |
| [TACTICAL_ACADEMY.md](TACTICAL_ACADEMY.md) | Academia tática: 31 trilhas, 12 modos, ciclos de repetição e base Lichess CC0 |
| [OPENING_ACADEMY.md](OPENING_ACADEMY.md) | Academia de aberturas: 37 famílias, subvariantes, prática FSRS-5, lacunas e pipeline editorial |
| [ENDGAME_ACADEMY.md](ENDGAME_ACADEMY.md) | Academia de finais: 40 módulos, 10 modos, Syzygy (WDL/DTZ/50 lances), Stockfish e finais próprios |
| [SECURITY.md](SECURITY.md) | Modelo local-first, CSP, validação de entradas e rede HTTPS |
| [CONTENT_POLICY.md](CONTENT_POLICY.md) | Política de autoria, procedência e direitos de conteúdo |
| [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) | Licenças de terceiros, peças SVG autorais e política GPLv3 do Stockfish |
