# ChessForge

**Estação completa, local-first e tudo-em-um de análise, treinamento deliberado, literatura interativa e preparação competitiva de xadrez em português brasileiro (`pt-BR`).**

Construído com **Tauri 2**, **React 19**, **TypeScript**, **Rust**, **SQLite (WAL + FTS5)** e **Stockfish 19 oficial embarcado de fábrica**, em arquitetura compartilhada para **Windows x64** e **Android (`arm64-v8a`)**.

> **Versão atual:** `1.0.0-rc.4` *(release candidata tudo-em-um — `SQLite v19`, Android 4 KB & 16 KB, Onboarding personalizado, Treino de hoje, Modo Simples/Avançado, 14 módulos, 13 livros offline)* · **Plataformas:** Windows x64 (Instalador NSIS + Portátil ZIP) e Android `arm64-v8a` (APK) · **Engine:** Stockfish 19 oficial incluso de fábrica · **Dados:** 100% locais e offline por padrão

[![Release](https://img.shields.io/badge/release-v1.0.0--rc.4-84cc16)](https://github.com/EduardoTostesC/chessforge/releases/tag/v1.0.0-rc.4)
[![Windows x64](https://img.shields.io/badge/Windows-x64%20(NSIS%20%2B%20ZIP)-0078D6)](BUILD_WINDOWS.md)
[![Android arm64-v8a](https://img.shields.io/badge/Android-arm64--v8a%20(APK)-3DDC84)](BUILD_ANDROID.md)
[![Stockfish 19](https://img.shields.io/badge/Stockfish-19%20Embarcado%20(GPLv3)-1f2937)](THIRD_PARTY_LICENSES.md)
[![Offline First](https://img.shields.io/badge/Modo-100%25%20Local--First-0f766e)](BACKUP_FORMAT.md)

---

## Instalação Rápida (Tudo-em-Um — Zero Configuração Externa)

Você **não** precisa baixar Stockfish separadamente, nem instalar dependências extras, nem criar conta em servidor algum. Basta instalar e abrir:

### Windows x64
1. Acesse [**GitHub Releases (`v1.0.0-rc.4`)**](https://github.com/EduardoTostesC/chessforge/releases/tag/v1.0.0-rc.4) e baixe:
   - **Instalador recomendado:** `ChessForge-v1.0.0-rc.4-windows-x64-setup.exe` *(NSIS, inclui Stockfish 19 + 13 livros offline + licenças)*, **ou**
   - **Versão portátil:** `ChessForge-v1.0.0-rc.4-windows-x64-portable.zip` *(basta extrair e abrir `ChessForge.exe`)*.
2. *(Opcional)* Confira a integridade com `SHA256SUMS.txt` (`Get-FileHash -Algorithm SHA256 <arquivo>`).
3. Ao executar o instalador pela primeira vez (binário ainda sem assinatura Authenticode comercial), caso o Windows SmartScreen apareça, clique em **Mais informações → Executar assim mesmo**.
4. Abra o **ChessForge**: o **Stockfish 19 embarcado** já é detectado automaticamente no primeiro clique! *(Conectar Chess.com ou Lichess dentro do app é 100% opcional.)*

### Android (`arm64-v8a`)
1. Baixe `ChessForge-v1.0.0-rc.4-android-arm64-v8a-debug.apk` em [**GitHub Releases (`v1.0.0-rc.4`)**](https://github.com/EduardoTostesC/chessforge/releases/tag/v1.0.0-rc.4).
2. *(Opcional)* Verifique o hash em `SHA256SUMS-android.txt`.
3. No celular Android (ARM64 — compatível com páginas de 4 KB e 16 KB), habilite **Instalar apps desconhecidos** para o gerenciador de arquivos/navegador, toque no APK e conclua a instalação.
4. Abra o **ChessForge**: a biblioteca nativa `libstockfish.so` (Stockfish 19 oficial PIE + 16 KB) e os 13 livros iniciais já estão embutidos no APK e funcionam offline.

> Roteiro completo de uso e testes reais em [USER_GUIDE.md](USER_GUIDE.md) e [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md).

---

## Capturas Reais da Interface (`1.0.0-rc.4`)

| Visão Geral Orientada à Ação | Mesa de Análise & Stockfish 19 |
| :---: | :---: |
| ![Visão Geral ChessForge](docs/screenshots/desktop-overview.png) | ![Mesa de Análise ChessForge](docs/screenshots/desktop-analysis.png) |

| Livros Interativos (13 Livros · 4 Modos) | Interface Mobile Android (`390×844`) |
| :---: | :---: |
| ![Estante de Livros Interativos](docs/screenshots/desktop-books.png) | ![Interface Mobile Android ChessForge](docs/screenshots/android-mobile.png) |

---

## Os 14 Módulos do ChessForge (`SQLite v18`)

| # | Módulo | O que entrega na prática |
| --- | --- | --- |
| 1 | **Visão geral** | Painel real SQLite: ratings separados por plataforma, precisão média, V/E/D, top aberturas, revisões FSRS-5 pendentes, livros em andamento, torneios e próxima ação recomendada. |
| 2 | **Táticas** | **31 trilhas progressivas**, **12 modos de treinamento** (incluindo cálculo sem mover peças e velocidade), ciclos de repetição `50–500+` (conhecidas vs. inéditas) e importação streaming Lichess CC0. |
| 3 | **Aberturas** | **37 famílias** e subvariantes nomeadas sobre `3.865` linhas ECO CC0, repertórios editáveis em DAG, detecção de lacunas (planejado vs. real) e treino ativo **FSRS-5**. |
| 4 | **Meio-jogo** | **28 conceitos estratégicos** em `pt-BR`, **28 partidas modelo** no modo *Adivinhe o Lance* (5 categorias de decisão) e **Laboratório de Cálculo** em 9 categorias. |
| 5 | **Finais** | **40 módulos** em 4 níveis (incluindo Saavedra `c8=T!` e Réti `Rg7!`), **10 modos**, tablebases **Syzygy** locais (WDL/DTZ/50 lances) e conversão automática dos finais reais do jogador. |
| 6 | **Livros** | **13 livros interativos pré-instalados offline** nas 11 categorias obrigatórias (incluindo *Caderno Tático I* e *II*), 4 modos independentes (`Leitura acompanhada`, `Curso`, `Treinamento`, `Revisão FSRS-5`), 20 unidades pedagógicas e pacotes `cf-book-pack-v1`. |
| 7 | **Biblioteca** | **12 Grandes Mestres prioritários**, 4 estudos clássicos, 14 livros de referência, Biblioteca Privada de PDFs locais anti-DRM (`/Encrypt`), Conversor de Notação EN/PT e Pipeline Editorial. |
| 8 | **Campeonatos** | Preparação competitiva completa ([CHAMPIONSHIP_MODE.md](CHAMPIONSHIP_MODE.md)): banco FTS5/posicional/estrutura de peões, planos pré-torneio em 6 frentes, preparação contra adversários isolados (`ownership='opponent'`), multi-engine, Syzygy e 7 relatórios exportáveis. |
| 9 | **Análise** | Tabuleiro Staunton SVG interativo, exploração livre não destrutiva, barra de avaliação, setas manuais (botão direito), **Stockfish 19 embarcado** com streaming MultiPV, WDL e importação/exportação PGN/FEN. |
| 10 | **Banco de partidas** | Importação PGN em lotes via Web Worker, deduplicação SHA-256, tombstones, busca multi-termo sem acentos e paginação por cursor sobre SQLite WAL + FTS5. |
| 11 | **Treinador pessoal** | **Player Intelligence** (19 padrões verificáveis com IC 95% de Wilson) + **Adaptive Coach** (`cf-coach-v1`) com diagnósticos auditáveis e drill-down direto à posição. |
| 12 | **Revisões** | Fila unificada de revisões e análise profunda de partidas com precisão (`cf-eval-v1`), gráfico interativo, momentos críticos, relógios e exportação de PGN anotado. |
| 13 | **Integrações** | Sincronização incremental opcional de partidas públicas do **Chess.com** e **Lichess** (apenas nome de usuário, sem senhas/tokens), com retomada de `HTTP 429` e múltiplos perfis locais. |
| 14 | **Configurações** | Status do **Stockfish 19 embarcado** (com opção de engine UCI personalizada no Windows), temas Escuro/Claro, **Backup Portátil Criptografado** Windows ↔ Android (`.cfbackup` com Argon2id + XChaCha20-Poly1305) e **Diagnóstico Técnico** exportável em JSON sanitizado. |

---

## Arquitetura, Privacidade e Backup Offline

| Camada | Tecnologia / Diretório | Responsabilidade |
| --- | --- | --- |
| **Interface (UI)** | React 19 + TypeScript (`src/components/`, `src/App.tsx`) | 14 módulos responsivos (Desktop + Android Pointer Events), peças Staunton SVG e `ErrorBoundary` em `pt-BR`. |
| **Domínio Enxadrístico** | TypeScript + `chess.js` (`src/domain/`) | Validação independente FEN/PGN, métricas `cf-eval-v1`, conversor EN/PT e stream PGN. |
| **Transporte & Workers** | Tauri API + Web Workers (`src/infrastructure/`) | IPC tipado, detecção multiplataforma, throttle térmico Android e workers de importação/validação. |
| **Backend Nativo** | Rust + Tauri 2 (`src-tauri/src/`) | SQLite off-thread (`spawn_blocking`), `EngineBackend` persistente (Windows Job Object + Android `libstockfish.so` W^X), academias, livros, Syzygy, sync HTTPS e backup criptografado. |
| **Persistência Local** | SQLite embutido (`rusqlite`, `src-tauri/migrations/`) | WAL + FTS5, chaves estrangeiras e 18 migrações transacionais (`v1 → v18`). |
| **Book Pipeline (Offline/Dev)** | Python 3.12 (`tools/book_pipeline/`, **0 GPL/AGPL**) | Processamento incremental de livros locais (`<= 10` págs./lote), visão OpenCV, `font_glyph_decode`, validação Stockfish 19 e exportação `cf-book-pack-v1`. |

- **Privacidade absoluta:** zero telemetria, zero conta proprietária, `android:allowBackup="false"` (impedindo cópia crua em nuvem do banco SQLite) e PDFs privados sempre fora do Git, do instalador e do APK.
- **Intercâmbio Windows ↔ Android:** use **Configurações → Backup Portátil (`.cfbackup`)** para transferir partidas, perfis, repertórios, FSRS-5, livros e anotações entre PC e celular com criptografia **Argon2id + XChaCha20-Poly1305** ([BACKUP_FORMAT.md](BACKUP_FORMAT.md)).

---

## Compilar a partir do Código-Fonte

### Windows x64
```powershell
npm ci
powershell -ExecutionPolicy Bypass -File scripts/prepare-bundled-stockfish.ps1 -Target windows
powershell -ExecutionPolicy Bypass -File scripts/prepare-nsis-tools.ps1
$env:NSIS_PATH = Join-Path $env:LOCALAPPDATA "tauri\NSIS-3.13"
npm run tauri -- build --bundles nsis
```
Guia completo em [BUILD_WINDOWS.md](BUILD_WINDOWS.md).

### Android (`arm64-v8a`)
```powershell
npm ci
powershell -ExecutionPolicy Bypass -File scripts/prepare-bundled-stockfish.ps1 -Target android
npm run tauri -- android build --apk --target aarch64 --debug --config src-tauri/tauri.android.conf.json
```
Guia completo em [BUILD_ANDROID.md](BUILD_ANDROID.md).

---

## Licenças e Conformidade

- **Dependências de runtime do ChessForge:** **659 componentes** (`524` Rust + `135` npm) auditados em [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json) com **0 dependências GPL/AGPL em runtime** e **0 vulnerabilidades** (`npm audit` + `cargo audit`).
- **Stockfish 19 (sidecar embarcado):** licenciado sob **GNU GPLv3**, executado como processo filho isolado via protocolo UCI. Os avisos legais completos, texto integral da licença (`licenses/stockfish/COPYING.txt`), autores (`licenses/stockfish/AUTHORS.txt`) e referência ao código-fonte oficial (`sf_19`) acompanham todas as distribuições. Consulte [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

---

## Índice da Documentação

- **Lançamento & Qualidade:** [RELEASE_NOTES.md](RELEASE_NOTES.md) · [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md) · [ENGINE_REGRESSION_REPORT.md](ENGINE_REGRESSION_REPORT.md) · [FEATURE_MATRIX.md](FEATURE_MATRIX.md) · [TEST_REPORT.md](TEST_REPORT.md) · [CHANGELOG.md](CHANGELOG.md) · [ROADMAP.md](ROADMAP.md)
- **UX, Design System & Uso:** [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md) · [UX_GUIDELINES.md](UX_GUIDELINES.md) · [UX_AUDIT.md](UX_AUDIT.md) · [UX_FEATURE_MIGRATION.md](UX_FEATURE_MIGRATION.md) · [USER_GUIDE.md](USER_GUIDE.md) · [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md) · [CHAMPIONSHIP_MODE.md](CHAMPIONSHIP_MODE.md) · [PLATFORM_PARITY.md](PLATFORM_PARITY.md)
- **Build & Desenvolvimento:** [BUILD_WINDOWS.md](BUILD_WINDOWS.md) · [BUILD_ANDROID.md](BUILD_ANDROID.md) · [DEVELOPER_GUIDE.md](DEVELOPER_GUIDE.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) · [ENGINE_PROTOCOL.md](ENGINE_PROTOCOL.md) · [TESTING.md](TESTING.md)
- **Livros & Pipeline Editorial:** [INTERACTIVE_BOOKS.md](INTERACTIVE_BOOKS.md) · [BOOKS_ARCHITECTURE.md](BOOKS_ARCHITECTURE.md) · [BOOK_PIPELINE.md](BOOK_PIPELINE.md) · [BOOKS_AUDIT_REPORT.md](BOOKS_AUDIT_REPORT.md) · [BOOKS_COVERAGE_REPORT.md](BOOKS_COVERAGE_REPORT.md) · [CONTENT_POLICY.md](CONTENT_POLICY.md)
- **Continuidade:** [PROJECT_STATE.md](PROJECT_STATE.md) · [HANDOFF.md](HANDOFF.md) · [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) · [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)
