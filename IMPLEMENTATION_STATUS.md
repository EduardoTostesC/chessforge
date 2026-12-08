# Estado da Implementação — ChessForge (`1.0.0-rc.2`)

## Plataforma Consolidada `1.0.0-rc.2` (`SQLite v18`, 14 Módulos, Tudo-em-Um Windows x64 + Android `arm64-v8a`)

Primeira versão completa e autossuficiente para testes reais do proprietário, empacotada com **Stockfish 19 oficial embarcado de fábrica** e **13 livros interativos pré-instalados** em **Windows x64** (instalador NSIS + pacote portátil ZIP) e **Android (`arm64-v8a` APK)**, sem exigir downloads externos nem configuração manual prévia.

Relatórios detalhados: [FEATURE_MATRIX.md](FEATURE_MATRIX.md) · [TEST_REPORT.md](TEST_REPORT.md) · [FINAL_RELEASE_REPORT.md](FINAL_RELEASE_REPORT.md) · [PROJECT_STATE.md](PROJECT_STATE.md).

| Área | Implementado e Verificado na `1.0.0-rc.2` |
| --- | --- |
| **Empacotamento Tudo-em-Um (`Stockfish 19` + `13` Livros)** | Stockfish 19 oficial embutido como sidecar GPLv3 no instalador/portátil Windows (`stockfish/stockfish-windows-x86-64.exe`) e no APK Android (`jniLibs/arm64-v8a/libstockfish.so`, `extractNativeLibs="true"` + `useLegacyPackaging=true`), com scripts reproduzíveis verificados por SHA-256 (`scripts/prepare-bundled-stockfish.{ps1,sh}`), avisos GPLv3 em `licenses/stockfish/`, autodescoberta automática (`detect_bundled_stockfish()`) no 1º uso e opção de apontar engine UCI personalizada no Windows. |
| **Visão Geral Real & Diagnóstico Técnico (`OverviewView.tsx`, `SettingsView.tsx`)** | Painel inicial alimentado por SQLite real (`load_dashboard_snapshot`: ratings por plataforma, precisão média, V/E/D, top aberturas, revisões FSRS-5 pendentes, livros em andamento, torneios e próxima ação recomendada); painel em Configurações com status zero-config do Stockfish 19 embarcado, diagnóstico técnico (`get_technical_diagnostics`), aviso de licenças e exportação sanitizada em JSON. |
| **ChessForge Interactive Books (`src-tauri/src/books/*`, `InteractiveBooksView.tsx`, `v18`)** | Aba independente **`Livros`** com **13 livros pré-instalados offline** (11 livros base nas 11 categorias obrigatórias + 2 cadernos autorais pré-embutidos via `include_str!`: *Caderno Tático I* e *Caderno Tático II*), 4 modalidades independentes (`Leitura acompanhada`, `Curso interativo`, `Treinamento`, `Revisão FSRS-5`), 20 tipos pedagógicos, 5 camadas de atribuição, rastreamento honesto de campos FEN ausentes, pacotes `cf-book-pack-v1` e transporte via `.cfbackup`. |
| **Book Content Processor (`tools/book_pipeline/`, Complemento `16-B.1`)** | Pipeline Python incremental com **0 dependências GPL/AGPL** (`pypdf`, `pypdfium2`, `opencv-python-headless`, `rapidocr-onnxruntime`, `chess_rules.py`), CLI de 10 comandos, lotes `<= 10` páginas, decodificador determinístico `font_glyph_decode` (Merida/Chessole), validação Stockfish 19, `review_queue` para ambiguidades e curadoria ativa de *Xadrez Vitorioso: Táticas* (`40/212` págs. físicas = `18,87%`). Relatórios em [BOOKS_AUDIT_REPORT.md](BOOKS_AUDIT_REPORT.md) e [BOOKS_COVERAGE_REPORT.md](BOOKS_COVERAGE_REPORT.md). |
| **Academias Especializadas (`v12`–`v16`)** | **Táticas** (`31` trilhas, `12` modos, ciclos `50–500+`, Lichess CC0 streaming), **Aberturas** (`37` famílias, `3.865` linhas ECO CC0, repertórios DAG, lacunas planejado vs. real, FSRS-5), **Meio-jogo** (`28` conceitos, `28` partidas modelo em Adivinhe o Lance 5 categorias, Lab. de Cálculo 9 categorias) e **Finais** (`40` módulos incluindo Saavedra/Réti, `10` modos, Syzygy WDL/DTZ/50 lances e finais próprios). |
| **Biblioteca Histórica (`v17`)** | **12 GMs prioritários** (12 obras-primas verificadas + meta ~825), **4 estudos clássicos**, **14 livros de referência** (jurisdição vida+70), Biblioteca Privada de PDFs locais anti-DRM (`/Encrypt`), Conversor de Notação EN/PT e Pipeline Editorial. |
| **Preparação Competitiva, Player Intelligence & Adaptive Coach (`v8`–`v11`)** | Busca posicional (`pos_hash`), estrutura de peões (`pawn_hash`), sequências SAN/UCI e FTS5; planos pré-torneio em 6 frentes ([CHAMPIONSHIP_MODE.md](CHAMPIONSHIP_MODE.md)); preparação contra adversários isolados (`ownership='opponent'`); multi-engine UCI; Syzygy; 7 relatórios exportáveis; 19 padrões com IC 95% de Wilson e Treinador Adaptativo `cf-coach-v1`. |
| **Backup Portátil & Segurança (`cf-backup-v1`, SBOM, CI/CD)** | Snapshot consistente SQLite Online Backup API + Argon2id + XChaCha20-Poly1305 com AAD, `android:allowBackup="false"`, `npm audit = 0`, `cargo audit = 0` (`serde_json 1.0.157`), SBOM CycloneDX 1.5 (`659` componentes, `0` GPL/AGPL em runtime), workflows `windows.yml`, `android.yml` e `release.yml`, e 6 templates de issue no GitHub. |

## Verificações Executadas (`2026-12-08`, `1.0.0-rc.2`)

- **Segurança & SBOM:** `npm audit --audit-level=low` (`0` vulnerabilidades) · `cargo audit --file src-tauri/Cargo.lock` (`0` vulnerabilidades) · SBOM CycloneDX (`659` componentes, `0` GPL/AGPL runtime).
- **Frontend:** `npm run build` (`0` erros TS) · Vitest **`38/38`** · Playwright **`29/29`** (14 módulos em desktop `1440×900`, Android `390×844` / `844×390`, temas claro/escuro e modo offline).
- **Backend Rust:** `cargo fmt --check` OK · `cargo clippy --locked --all-targets -- -D warnings` (`0` avisos) · `cargo test --locked` **`134/134`** + Stockfish 19 real **`2/2`**.
- **Book Pipeline Python:** `ruff check tools/book_pipeline` (`0` avisos) · `pytest` **`9/9`**.
- **Detalhes completos:** [TEST_REPORT.md](TEST_REPORT.md).

## Limites Conhecidos e Pendências Reais para `1.0.0` Estável

1. **Teste presencial em smartphone Android `arm64-v8a` físico:** obrigatório executar o roteiro [USER_TESTING_CHECKLIST.md](USER_TESTING_CHECKLIST.md) em aparelho real (o ambiente de build não possui dispositivo `adb` conectado).
2. **Teste de instalação limpa no Windows x64 + assinatura de código:** instalador NSIS ainda sem certificado Authenticode (SmartScreen exibirá aviso de editor desconhecido); APK Android assinado com chave de debug/teste (assinatura de produção/Play App Signing pendente para publicação em loja).
3. **Expansão contínua de acervo:** *Xadrez Vitorioso: Táticas* está em `40/212` páginas (`18,87%`, próximo lote `41–50`); demais livros privados e expansão histórica dos 12 GMs seguem incrementalmente no roadmap `P1/P2` ([ROADMAP.md](ROADMAP.md)).
4. **Licença do código próprio:** arquivo `LICENSE` na raiz aguarda escolha formal do proprietário.
