# Estado Consolidado do Projeto — ChessForge (`PROJECT_STATE.md`)

**Última auditoria e atualização:** `2026-12-08` (após processamento incremental de *Xadrez Vitorioso: Táticas*, págs. físicas `1–40`)  
**Repositório oficial:** `https://github.com/EduardoTostesC/chessforge`  
**Versão nos manifests:** `1.0.0-rc.1` (`package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`)  
**Branch principal sincronizada:** `main`  
**Schema SQLite atual:** `v18` (`001_initial.sql` → `018_interactive_books.sql`)  
**Navegação ativa:** **14 módulos independentes** (`Visão geral`, `Táticas`, `Aberturas`, `Meio-jogo`, `Finais`, `Livros`, `Biblioteca`, `Campeonatos`, `Análise`, `Banco de partidas`, `Treinador pessoal`, `Revisões`, `Integrações`, `Configurações`)

---

## 1. Resumo Executivo e Histórico de Etapas

O **ChessForge** opera como plataforma profissional `local-first` de análise, treinamento deliberado, literatura interativa e preparação competitiva de xadrez em português brasileiro (`pt-BR`) para **Windows x64** e **Android (`arm64-v8a`)**, sobre **Tauri 2**, **React 19**, **TypeScript**, **Rust**, **SQLite (WAL + FTS5)**, **Stockfish via UCI** e o **Book Content Processor** em Python (`tools/book_pipeline/`).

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
| **Complemento 16-B.1** — `Book Content Processor` (pipeline incremental Python `0 GPL/AGPL`, CLI 10 comandos, lotes `<= 10`, esquemas JSON, visão 8×8 + deskew + OCR localizado + decodificador `font_glyph_decode` Merida/Chessole, ponte `cf-book-pack-v1` / SQLite `v18`) | **Concluído** | `tools/book_pipeline` | [BOOK_PIPELINE.md](BOOK_PIPELINE.md), `tools/book_pipeline/*`, `schemas/books/*`, `docs/books/*`, `9/9` `pytest` |
| **Curadoria Incremental — *Xadrez Vitorioso: Táticas* (`p. fís. 1–40`)** — 40/212 págs., `49` posições privadas (`43` validadas + Stockfish 19, `6` em `review_queue`), `79` referências Modo 1 e 2 pacotes autorais (`Caderno Tático I` e `Caderno Tático II`, 12 posições + 12 exercícios) | **Em progresso (`40/212`, `18,87%`)** | `docs/books/packs/` | `docs/books/packs/cf-book-pack-{fundamentos-reconhecimento-tatico,descobertos-duplos-garfos}-v1.json`, `interactive_books.rs` |

---

## 2. Infraestrutura `Book Content Processor` (`16-B.1`) e Estado da Pasta Privada

- **Licenças auditadas (`0 GPL / 0 AGPL`):** `PyMuPDF` (`AGPL-3.0`) e `python-chess` (`GPL-3.0+`) foram formalmente descartadas. Adotaram-se `pypdfium2` (`Apache-2.0 OR BSD-3-Clause`), `pypdf` (`BSD-3-Clause`), `opencv-python-headless` (`Apache-2.0`), `rapidocr-onnxruntime` (`Apache-2.0` + `onnxruntime` `MIT`), motor FIDE autoral (`chess_rules.py`) e Stockfish 19 isolado via processo externo UCI.
- **Inventário e curadoria privada em `C:\ChessForge-Private\Books`:** estrutura `_pipeline/{manifests,checkpoints,intermediate,review_queue,reports,exports}` ativa fora do Git com `inventory_manifest.json` e `coverage_manifest.json`.
- **Curadoria págs. físicas `1–40` (*Xadrez Vitorioso: Táticas*, `212` págs. totais):**
  - `1–20` (`imp. 0–19`): introdução, 4 elementos, definições, sinais de combinação e abertura de ataque duplo (`0` diagramas impressos; pacote autoral `cf-book-pack-fundamentos-reconhecimento-tatico-v1`).
  - `21–40` (`imp. 20–39`): decodificador determinístico de diagramas tipográficos (fontes Merida/Chessole, `font_glyph_decode`) reconstruiu `47` diagramas/testes impressos (`49` posições totais incluindo `2` sequências de abertura); `43` com FEN parcial validada (`partial_metadata`, roque/en passant/contadores não informados na fonte) analisadas com Stockfish 19 e `6` em `review_queue` (lado a jogar implícito/1ª pessoa ou notação a confirmar). Pacote autoral `cf-book-pack-descobertos-duplos-garfos-v1` (6 posições + 6 exercícios). Próximo intervalo recomendado: `41–50` (reduzir se alta densidade de diagramas).

## 3. Decisões Arquiteturais Consolidadas

1. **Separação estrita em camadas (`AGENTS.md`):** componentes React (`src/components/`), regras de xadrez (`chess.js` + `cozy-chess` + `chess_rules.py`), transporte Tauri IPC/Channel e Web Workers (`src/infrastructure/`), persistência SQLite (`src-tauri/src/`), infraestrutura UCI (`src-tauri/src/engine.rs`) e pipeline offline de documentos (`tools/book_pipeline/`).
2. **Controle rigoroso de contexto no processamento de livros:** 1 livro por tarefa semântica, lotes máximos de 10 páginas com redução adaptativa automática (`5` ou `3` páginas) sob alta densidade de diagramas/variantes, persistência página a página (`page_NNNN.json`), checkpoints atômicos e saída resumida no terminal.
3. **Integridade enxadrística e de direitos autorais:** posições incompletas ou diagramas gráficos sem FEN determinística nunca têm peças ou turnos inventados (encaminhados para `review_queue`); PDFs privados permanecem `private_local_only` fora do Git, instalador e APK.

---

## 4. Verificações Executadas (`2026-12-08`)

- **Python Book Pipeline:** `ruff check tools/book_pipeline` (**`0` avisos**) e `pytest tools/book_pipeline/tests -v` (**`9/9` aprovados**, incluindo Stockfish 19 real, OpenCV deskew + grade 8×8, decodificação `font_glyph_decode`, anti-DRM `/Encrypt`, duplicatas SHA-256, lotes adaptativos, retomada `resume`, marcos conceituais Modo 1, `coverage_manifest.json` e importação SQLite `v18` dos Cadernos Táticos I e II).
- **Frontend & E2E:** `npm run build` (`0` erros TS) · Vitest **`38/38`** · Playwright **`29/29`** (14 módulos em desktop e Android `390×844` + offline).
- **Backend Rust & Segurança:** `cargo fmt --check` OK · `cargo clippy -D warnings` **`0` avisos** · `cargo test --locked` **`133/133`** (`interactive_books` `7/7`) + Stockfish 19 real **`2/2`** · `npm audit` / `cargo audit` **`0` vulnerabilidades** · Instalador Windows x64 `ChessForge_1.0.0-rc.1_x64-setup.exe` compilado em `v18`.

---

## 5. Limitações, Bloqueios e Próximas Etapas

1. **Continuidade incremental de *Xadrez Vitorioso: Táticas* (`C:\ChessForge-Private\Books`):** páginas físicas `1–40` concluídas (`18,87%`); retomar pelo intervalo físico recomendado **`41–50`** (Cap. 3 — *A cravada*, iniciando no *Diagrama 29* na pág. física `41`; aplicar redução adaptativa se houver alta densidade de diagramas/testes) e revisar os `6` itens pendentes em `review_queue`.
2. **Requisitos pré-release `1.0.0` definitiva:** validação presencial em smartphone Android `arm64-v8a` físico, instalação NSIS em máquina Windows limpa, definição do arquivo `LICENSE` próprio e assinatura Authenticode / Google Play.
