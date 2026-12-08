# Estado Consolidado do Projeto — ChessForge (`PROJECT_STATE.md`)

**Última auditoria e atualização:** `2026-12-08` (Consolidação Global e Release Candidata Tudo-em-Um **`v1.0.0-rc.2`**)  
**Repositório oficial:** `https://github.com/EduardoTostesC/chessforge`  
**Versão nos manifests:** `1.0.0-rc.2` (`package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `tauri.properties` `versionCode=1000002`)  
**Branch principal sincronizada:** `main` · **Tag de release:** `v1.0.0-rc.2`  
**Schema SQLite atual:** `v18` (`001_initial.sql` → `018_interactive_books.sql`)  
**Navegação ativa:** **14 módulos independentes** (`Visão geral`, `Táticas`, `Aberturas`, `Meio-jogo`, `Finais`, `Livros`, `Biblioteca`, `Campeonatos`, `Análise`, `Banco de partidas`, `Treinador pessoal`, `Revisões`, `Integrações`, `Configurações`)

---

## 1. Resumo Executivo e Histórico de Etapas

O **ChessForge** é uma plataforma completa, `local-first` e **tudo-em-um** de análise, treinamento deliberado, literatura interativa e preparação competitiva de xadrez em `pt-BR` para **Windows x64** e **Android (`arm64-v8a`)**, sobre **Tauri 2**, **React 19**, **TypeScript**, **Rust**, **SQLite (WAL + FTS5)**, **Stockfish 19 oficial embarcado de fábrica** e o **Book Content Processor** em Python (`tools/book_pipeline/`).

| Etapa / Escopo | Estado Real | Migração / Marco | Evidência Principal |
| --- | --- | --- | --- |
| **Prompts 00 a 10** — Fundação, Perfis/Sync, Stockfish Persistente, Player Intelligence, Opening Intelligence, Academy/Coach, Android Tauri 2, Backup `.cfbackup` e Preparação Pro | **Concluído** | `v1` → `v11` + `1.0.0-rc.1` | `8668def` … `f71d74c`, `RELEASE_AUDIT_1.0.0-rc.1.md` |
| **Prompts 11 a 16** — Plataforma Educacional, Tactical Academy, Opening Academy (37 famílias), Endgame Academy (40 módulos), Strategy Academy (28 conceitos) e Library (12 GMs + PDFs anti-DRM) | **Concluído** | `v12` → `v17` | `95dcb87` … `6031e43` |
| **Complemento 16-A** — `ChessForge Interactive Books` (aba `Livros`, 11 categorias, 4 modos, 20 unidades, `cf-book-pack-v1`) | **Concluído** | `v18` | `280f38f`, `src-tauri/src/books/*`, `InteractiveBooksView.tsx` |
| **Complemento 16-B.1** — `Book Content Processor` (pipeline incremental Python `0 GPL/AGPL`, CLI 10 comandos, `font_glyph_decode`, OpenCV, Stockfish 19) | **Concluído** | `tools/book_pipeline` | [BOOK_PIPELINE.md](BOOK_PIPELINE.md), `pytest 9/9`, `ruff 0` |
| **Curadoria Incremental — *Xadrez Vitorioso: Táticas* (`p. fís. 1–40`)** | **Em progresso (`40/212`, `18,87%`)** | `docs/books/packs/` | `Caderno Tático I` e `Caderno Tático II` pré-instalados no app (`13` livros offline), [BOOKS_COVERAGE_REPORT.md](BOOKS_COVERAGE_REPORT.md) |
| **Prompt 17 — Auditoria Global, Empacotamento Tudo-em-Um (`Stockfish 19`) e Release `v1.0.0-rc.2`** | **Concluído (aguardando testes presenciais em hardware)** | `1.0.0-rc.2` / `v1.0.0-rc.2` | [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md), [TEST_REPORT.md](TEST_REPORT.md), [FEATURE_MATRIX.md](FEATURE_MATRIX.md), `.github/workflows/release.yml`, artefatos Windows + Android em `dist-release/` |

---

## 2. Distribuição Tudo-em-Um (`1.0.0-rc.2`)

- **Windows x64:** Instalador NSIS (`78,04 MiB`) + Portátil ZIP (`86,84 MiB`), ambos com `stockfish/stockfish-windows-x86-64.exe` (Stockfish 19 oficial), `licenses/stockfish/{COPYING,AUTHORS}.txt`, `THIRD_PARTY_LICENSES.md` e autodescoberta automática no primeiro clique.
- **Android `arm64-v8a`:** APK otimizado `--release` com assinatura de teste (`89,67 MiB`), contendo `lib/arm64-v8a/libchessforge.so` + `lib/arm64-v8a/libstockfish.so` (Stockfish 19 oficial `arm64-v8a`), `0` arquivos `.exe` e `COPYING.txt`, verificado com `apksigner verify`.
- **Scripts de staging verificados por SHA-256:** `scripts/prepare-bundled-stockfish.ps1` e `scripts/prepare-bundled-stockfish.sh`.

---

## 3. Verificações Executadas (`2026-12-08`, `1.0.0-rc.2`)

- **Segurança & SBOM:** `npm audit` (`0` vuln.) · `cargo audit` (`0` vuln., `serde_json 1.0.157`) · SBOM CycloneDX (`659` componentes, `0` GPL/AGPL runtime).
- **Frontend & E2E:** `npm run build` (`0` erros) · Vitest **`38/38`** · Playwright **`29/29`** (14 módulos em desktop `1440×900`, Android `390×844` / `844×390`, temas claro/escuro e modo offline).
- **Backend Rust:** `cargo fmt --check` OK · `cargo clippy --locked --all-targets -- -D warnings` (`0` avisos) · `cargo test --locked` **`134/134`** + Stockfish 19 real **`2/2`**.
- **Book Pipeline Python:** `ruff` (`0` avisos) · `pytest` **`9/9`**.
- **Relatório detalhado:** [TEST_REPORT.md](TEST_REPORT.md) e [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md).

---

## 4. Limitações, Bloqueios e Próximas Etapas

1. **Testes reais do proprietário ([USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md)):** validar o APK `89,67 MiB` em smartphone Android `arm64-v8a` físico (`adb devices` vazio neste ambiente) e o instalador NSIS `78,04 MiB` em Windows limpo.
2. **Continuidade incremental de *Xadrez Vitorioso: Táticas* (`C:\ChessForge-Private\Books`):** páginas físicas `1–40` concluídas (`18,87%`); próximo lote recomendado **`41–50`** (Cap. 3 — *A cravada*, a partir do *Diagrama 29*) e revisão dos `6` itens em `review_queue`.
3. **Pré-requisitos para `v1.0.0` estável:** correções oriundas dos testes reais, certificado Authenticode (Windows), assinatura de produção Android e definição do arquivo `LICENSE` raiz.
