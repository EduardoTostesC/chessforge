# ChessForge

**Estação local-first de análise e treinamento competitivo de xadrez em português brasileiro.**

Construído com **Tauri 2**, **React 19**, **TypeScript**, **Rust**, **SQLite (WAL + FTS5)** e integração nativa com **Stockfish via UCI**, em arquitetura compartilhada para **Windows x64** e **Android (`arm64-v8a`)**.

> **Versão atual:** `1.0.0-rc.1` *(release candidata)* · **Plataformas:** Windows x64 (NSIS) e Android `arm64-v8a` (APK / AAB) · **Idioma:** Português do Brasil (`pt-BR`) · **Dados:** 100% locais por padrão

**Documentação essencial:** [Interactive Books](INTERACTIVE_BOOKS.md) · [Arquitetura de Livros](BOOKS_ARCHITECTURE.md) · [Formato `cf-book-pack-v1`](BOOK_CONTENT_FORMAT.md) · [Importação de Livros](BOOK_IMPORT.md) · [Paridade Windows/Android](PLATFORM_PARITY.md) · [Tactical Academy](TACTICAL_ACADEMY.md) · [Opening Academy](OPENING_ACADEMY.md) · [Endgame Academy](ENDGAME_ACADEMY.md) · [Strategy Academy](STRATEGY_ACADEMY.md) · [ChessForge Library](LIBRARY.md) · [Fontes de Conteúdo](CONTENT_SOURCES.md) · [Política de Conteúdo](CONTENT_POLICY.md) · [Currículo da Academia](CURRICULUM.md) · [Formato de Pacotes (`cf-edu-pack-v1`)](CONTENT_FORMAT.md) · [Metodologia Pedagógica](PEDAGOGY.md) · [Algoritmos de Treinamento](TRAINING_ALGORITHM.md) · [Instalação e Atualização](INSTALL.md) · [Guia do Usuário](USER_GUIDE.md) · [Guia do Desenvolvedor](DEVELOPER_GUIDE.md) · [Changelog](CHANGELOG.md) · [Auditoria `1.0.0-rc.1`](RELEASE_AUDIT_1.0.0-rc.1.md) · [Backup Portátil (`cf-backup-v1`)](BACKUP_FORMAT.md) · [SBOM CycloneDX](sbom/chessforge-sbom.cdx.json)

---

## Princípios do projeto

- **Local-first e privacidade por padrão:** partidas, estudos, preferências e histórico ficam armazenados localmente em SQLite (`chessforge.sqlite3`), sem necessidade de conta própria nem dependência de nuvem.
- **Validação defensiva em duas camadas:** posições FEN, cabeçalhos PGN e lances são validados no domínio TypeScript (`chess.js`) e revalidados de forma independente em Rust (`cozy-chess`) antes de persistência ou envio à engine.
- **Arquitetura separada e fora da thread de UI:** SQLite, processamento HTTPS e protocolo UCI rodam em tarefas bloqueantes/assíncronas no Rust; importação PGN em lotes e validação remota rodam em Web Workers dedicados.
- **Uso ético e procedência explícita:** a assistência da engine destina-se ao estudo pós-partida e análise de posições; todo material didático ou base aberta registra origem e licença ([CONTENT_POLICY.md](CONTENT_POLICY.md)).

---

## O que já funciona na `v0.4.1`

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

### 3. Banco de partidas local (SQLite v5)
- **Importação PGN em lotes via Web Worker:** lê arquivos UTF-8 estritos com uma ou várias partidas (também aplicado na importação individual em `PGN / FEN`), mede o limite de 256 KiB em bytes UTF-8 reais, trata quebras CR-only, separa registros sem lances, recupera após aspas abertas em tags e conserva lotes já gravados em caso de cancelamento.
- **Deduplicação determinística (SHA-256) e tombstones:** preserva o PGN original (incluindo comentários, NAGs e variantes), distingue partidas legitimamente diferentes no mesmo dia via `UTCTime`/`StartTime`/`Link` e identidade de plataforma, e grava tombstones (`deleted_game_sources`, migração v5) para impedir que partidas sincronizadas excluídas voltem na próxima sincronização.
- **Metadados completos na interface:** extração e backfill (migração v4) de **ECO**, **ratings Elo**, **modalidade** e **controle de tempo** (tanto de PGNs locais quanto de partidas sincronizadas).
- **Busca e gestão:** busca multi-termo tolerante a acentos (por jogador, evento ou ECO), filtros por **Origem** (`PGN local`, `Chess.com`, `Lichess`) e **Resultado**, paginação por cursor (30 partidas por página) com contagem total em snapshot transacional e **exclusão segura em dois passos**.

### 4. Sincronização de partidas públicas (Chess.com e Lichess)
- Importa partidas públicas concluídas de xadrez clássico usando apenas o nome de usuário (sem senha nem token).
- **Sincronização incremental real:** cache mensal com `ETag`/`Last-Modified` no Chess.com e janela sobreposta de 7 dias com cursor por conta no Lichess, além de opção para **Revisar histórico completo**.
- **Eficiência e resiliência:** pré-filtra IDs já existentes em `game_sources` antes de acionar o Web Worker, isola erros por partida, persiste pausas de `HTTP 429` (`Retry-After`), valida domínios oficiais sobre HTTPS e executa encerramento coordenado ao fechar o aplicativo (`SyncState::shutdown()`).

### 5. Visão geral e estabilidade
- **Painel Visão geral:** resume o estudo salvo/aberto, exibe totais reais do banco por origem (Total, PGN, Chess.com, Lichess), mostra o status do Stockfish e lista as 5 partidas mais recentes com abertura em um clique.
- **Proteção contra falhas de interface:** `ErrorBoundary` dedicado em português preservando os dados locais no SQLite, além de prévia funcional do tabuleiro no navegador (`npm run dev`).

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
| **Apresentação** | React 19, TypeScript, CSS customizado com Preflight do Tailwind 4 (`src/components/`, `src/App.tsx`, `src/styles.css`) | Mesa de análise, peças Staunton SVG, `EvalBar`, `PlayerStrip`, `MoveHistory`, `EnginePanel`, `GameCatalog`, `OnlineSync`, `OverviewView`, `SettingsView` e `ErrorBoundary` |
| **Domínio enxadrístico** | TypeScript + `chess.js` (`src/domain/`) | Validação FEN/PGN, saldo material e capturas, formatação/proporção de avaliação, extração de metadados e divisão streaming de PGN |
| **Infraestrutura Web** | Tauri API + Web Workers (`src/infrastructure/`) | Transporte tipado IPC, importação PGN em lotes e validação assíncrona de lotes remotos |
| **Backend nativo** | Rust + Tauri 2 (`src-tauri/src/lib.rs`, `src-tauri/src/`) | Comandos off-thread (`spawn_blocking`), ciclo de vida da engine UCI com Windows Job Object (`engine.rs`), catálogo (`catalog.rs`), persistência (`persistence.rs`) e cliente HTTPS (`online/*`) |
| **Banco de dados** | SQLite embutido via `rusqlite` (`src-tauri/migrations/`) | WAL + `synchronous = NORMAL`, chaves estrangeiras, migrações v1–v5 (incluindo tombstones) com `PRAGMA user_version` |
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

**Situação verificada na `v0.4.1`:**
- **18 testes Vitest** aprovados (regras, FEN/SetUp, scanner PGN para variantes/NAGs, `mate 0`, barra de avaliação, saldo material, metadados e parser PGN streaming com whitespace final e CR-only).
- **8 fluxos E2E Playwright** aprovados no Microsoft Edge sobre o bundle de produção (`vite preview`, testando Web Workers reais, bloqueio de atalhos no modal de promoção, salvamento de estudo, exploração, *en passant*, cancelamento de engine, catálogo e visão geral).
- **21 testes unitários Rust + 5 testes de integração nativa real (`src-tauri/tests/native_integration.rs`) + 2 testes reais com Stockfish 19** aprovados (migrações v1→v5, tombstones, revanches no mesmo dia, WAL concorrente, contratos Serde IPC, `MultiPvTracker`, `PositionHistory`, busca sem acentos e sync).
- **0 vulnerabilidades** em `npm audit` e `cargo audit` (e **0 crates yanked**).

Detalhes completos e limites conhecidos de teste em ambiente real constam em [AUDIT_REPORT.md](AUDIT_REPORT.md), [TESTING.md](TESTING.md) e [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md).

---

## Roadmap e visão de evolução (incluindo Mobile)

O projeto evolui em **8 fases incrementais** — detalhadas com checklist completo em [ROADMAP.md](ROADMAP.md):

| Fase | Escopo | Situação |
| --- | --- | --- |
| **1. Fundação** | App desktop Windows, SQLite, tabuleiro, PGN/FEN, Stockfish UCI e NSIS | **Concluída** (`v0.1.0`–`v0.4.0`) |
| **2. Importação e análise** | Catálogo local, sync Chess.com/Lichess, mesa avançada + **análise lance a lance, engine persistente, gráficos, classificação de falhas e precisão** | **Em andamento** (~65%; falta `v0.5.0`) |
| **3. Academia** | Puzzles CC0 Lichess, tática, cálculo, biblioteca curricular, cursos, meio-jogo, finais e exercícios das próprias partidas | Planejada (`v0.6.0`) |
| **4. Aberturas e revisão** | Explorador ECO (`chess-openings`), árvore de variantes persistente, repertório, transposições e revisão espaçada **FSRS** | Inicial (~10%; `v0.7.0`) |
| **5. Treinador adaptativo** | Diagnóstico com amostras reais, recomendações explicáveis, plano de estudo, calendário e relatórios | Planejada (`v0.8.0`) |
| **6. Ferramentas profissionais** | Busca posicional/FTS5, múltiplas engines, tablebases Syzygy, preparação de torneios, backup e IA opcional | Inicial (~5%; `v0.9.0`) |
| **7. Versão Mobile (Android e iOS)** | App local-first em **Tauri 2 Mobile**, tabuleiro tátil (*Pointer Events*), layout retrato/paisagem, Stockfish adaptado para mobile, treino offline e backup portátil Desktop ↔ Mobile | Planejada ([MOBILE.md](MOBILE.md) · `v0.10.0`) |
| **8. Lançamento** | Auditoria final, testes em Windows 10/11 e dispositivos reais, inventário completo de licenças transitivas e assinatura de código | Parcial (`v1.0.0`) |

---

## Documentação completa do repositório

| Documento | Conteúdo |
| --- | --- |
| [ROADMAP.md](ROADMAP.md) | Fases 1–8, checklist detalhado do que já foi feito e do que ainda falta |
| [MOBILE.md](MOBILE.md) | Arquitetura, desafios de engine/UX e marcos da versão Android e iOS |
| [AUDIT_REPORT.md](AUDIT_REPORT.md) | Relatório formal de auditoria técnica P0–P3 da baseline `0.4.1` |
| [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) | Estado verificado da versão `0.4.1`, auditorias executadas e limites conhecidos |
| [CHANGELOG.md](CHANGELOG.md) | Histórico de versões (`0.1.0` → `0.4.1`) |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Separação de camadas, fluxo IPC, Web Workers e decisões técnicas |
| [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) | Esquema SQLite v5, migrações, busca normalizada, deduplicação, tombstones e snapshots |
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
