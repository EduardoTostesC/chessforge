# Estado do Projeto — ChessForge (`PROJECT_STATE.md`)

**Última atualização:** `2026-12-03`  
**Repositório:** `https://github.com/EduardoTostesC/chessforge`  
**Versão nos manifests:** `1.0.0-rc.1` (`package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`)  
**Branch ativa:** `feat/chessforge-academy-platform`  
**Schema SQLite atual:** `v18` (`001_initial.sql` → `018_interactive_books.sql`)  

---

## 1. Estado Atual do Projeto

O **ChessForge** opera como plataforma profissional `local-first` em português brasileiro (`pt-BR`) para **Windows x64** e **Android (`arm64-v8a`)**, sobre **Tauri 2**, **React 19**, **TypeScript**, **Rust**, **SQLite (WAL + FTS5)** e **Stockfish via UCI**.

- **Progresso de etapas registradas:**
  - **Prompts 00 a 16:** concluídos e verificados até `6031e43` (`v17`).
  - **Complemento 16-A — ChessForge Interactive Books (`v18`):** **concluído e verificado** nesta sessão, adicionando a aba independente **`Livros`** (mantendo **`Biblioteca`** como acervo de partidas históricas de GMs, coleções e estudos), 17 novas tabelas SQLite, 11 categorias, 4 modos independentes de estudo, leitor enxadrístico interativo completo, 20 tipos de unidades pedagógicas com critérios específicos, 5 camadas explícitas de atribuição, pacotes portáveis `cf-book-pack-v1`, integração com as próprias partidas do jogador e transporte criptografado via `cf-backup-v1` (`v18`) entre Windows e Android.

---

## 2. Funcionalidades Concluídas (Verificadas em Código e Testes)

1. **Integração Chess.com e Lichess:** sincronização incremental e completa, múltiplas contas locais, retomada HTTP 429, histórico `sync_runs` e tombstones restauráveis.
2. **Análise Completa de Partidas e Stockfish:** engine persistente com streaming Tauri `Channel`, fila SQLite em segundo plano com preempção interativa, cache SHA-256 ciente de repetição/50 lances/NNUE, métrica `cf-eval-v1` e PGN anotado não destrutivo.
3. **Diagnóstico de Erros Recorrentes (`Player Intelligence`):** 19 padrões verificáveis, IC 95% de Wilson, evolução longitudinal e drill-down para a posição exata na Revisão.
4. **Academia de Táticas (`Tactical Academy`, `v13`):** 31 trilhas, 12 modos, ciclos de repetição 50–500+ (conhecidas vs. inéditas), base Lichess CC0 streaming cancelável e pacotes offline.
5. **Academia de Aberturas (`Opening Academy` + `Opening Intelligence`, `v9`/`v14`):** 3.865 linhas ECO CC0, 37 famílias + subvariantes nomeadas, repertórios em DAG por modalidade (`blitz`/`rapid`/`classical`), lacunas planejado vs. real e prática **FSRS-5**.
6. **Academia de Meio-Jogo (`Strategy Academy`, `v16`):** 28 conceitos originais, 28 partidas modelo no modo Adivinhe o Lance (5 categorias) e Laboratório de Cálculo em 9 categorias (incluindo cálculo sem mover peças).
7. **Academia de Finais (`Endgame Academy`, `v15`):** 40 módulos do Básico ao Especialista (Saavedra, Réti, Lucena, Philidor), 10 modos de estudo, integração Syzygy (WDL/DTZ/50 lances) e conversão automática dos finais reais do jogador.
8. **Biblioteca de Partidas Históricas (`ChessForge Library`, `v17`):** aba `Biblioteca` com 12 GMs prioritários (12 obras-primas iniciais verificadas + meta editorial ~825 partidas), 4 estudos clássicos, 14 fichas bibliográficas, conversor de notação EN/PT com revisão humana e pipeline editorial.
9. **Livros Interativos (`ChessForge Interactive Books`, `v18`):**
   - Aba independente **`Livros`** nas **11 categorias obrigatórias** (`Fundamentos`, `Aberturas`, `Táticas`, `Combinações`, `Meio-jogo`, `Estratégia`, `Ataque`, `Defesa`, `Finais`, `Partidas de mestres`, `Preparação competitiva`).
   - **4 modalidades independentes:** `Modo 1 — Leitura acompanhada` (lado a lado no Windows e painéis alternáveis no Android com PDF pessoal anti-DRM), `Modo 2 — Curso interativo`, `Modo 3 — Treinamento` (ocultando soluções/avaliações durante tentativas) e `Modo 4 — Revisão` integrada ao **FSRS-5**.
   - **Leitor Enxadrístico Interativo completo:** primeiro/anterior/próximo/último lance, autoplay com velocidades `0.5x`/`1x`/`2x` e pausa, troca de variante, setas, casas destacadas, identificação de peças, Stockfish MultiPV, exploração livre não destrutiva e gravação de variantes pessoais separadas.
   - **20 tipos de unidades pedagógicas** com critérios específicos de avaliação (cálculo sem mover peças, refutação de sacrifícios incorretos, escolha de plano, ameaças, conversão/defesa de finais, transferência inédita etc.).
   - **5 camadas explícitas de comentários/atribuição** e registro honesto de metadados FEN ausentes (`missing_fen_fields_json`, sem inventar roque/en passant/histórico).
   - **Progresso separado** (ler 100% do livro trava domínio em `<= 15%`), retomada exata da última posição/página, pacote demonstrativo original `cf-book-pack-v1`, recomendações automáticas baseadas nas próprias partidas (`ownership != 'opponent'`) e transporte em `cf-backup-v1` (`v18`).
10. **Treinamento Personalizado, Repetição Espaçada FSRS-5 e Preparação Competitiva Pro (`v10`–`v12`):** `Adaptive Coach`, banco profissional FTS5/posicional/peões, torneios, adversários isolados, múltiplas engines UCI, Syzygy e 7 relatórios exportáveis.
11. **Paridade Windows x64 e Android (`arm64-v8a`):** 14 módulos acessíveis no desktop e mobile (`0px` overflow em `390×844`), Pointer Events, controle térmico/bateria e backup portátil criptografado.

---

## 3. Funcionalidades Pendentes

1. **Expansão contínua de conteúdo:** ingestão de novos pacotes `cf-book-pack-v1` (complementos subsequentes da série 16) e lotes `.pgn` autorizados rumo às ~825 partidas históricas dos 12 GMs prioritários.
2. **Extensão do `cf-backup-v1` para tabelas restantes de `v11`–`v17`:** progresso dos livros (`v18`) e dos módulos `v6`–`v10` já estão no payload `.cfbackup`; tabelas auxiliares de `v11`–`v17` podem ser incluídas em revisões futuras.
3. **Validações externas para release `1.0.0` definitiva:** teste presencial em smartphone Android `arm64-v8a` físico, instalação/desinstalação NSIS em máquina Windows limpa, definição do arquivo `LICENSE` próprio e assinatura Authenticode / Google Play.

---

## 4. Decisões Arquiteturais

1. **Separação estrita de camadas (`AGENTS.md`):** React (`src/components/`), domínio enxadrístico (`chess.js` no TS + `cozy-chess` no Rust), transporte IPC/Workers (`src/infrastructure/`), persistência SQLite (`src-tauri/src/`) e engine UCI (`src-tauri/src/engine.rs`) fora da thread de UI.
2. **Pacotes `cf-book-pack-v1` prontos para Android:** processamento pesado de documentos ocorre em ambiente desktop/dev, entregando pacotes JSON compactos com SHA-256 consumidos offline no Android sem reextração.
3. **Integridade bibliográfica e enxadrística:** zero invenção de citações ou metadados FEN omitidos na fonte; 5 camadas separadas de comentários; PDFs pessoais estritamente locais (`private_local_only`) com recusa de DRM (`/Encrypt`).
4. **Eficiência de contexto:** leitura seletiva, processamento incremental (1 livro/documento por vez) e proibição de carregar múltiplos PDFs simultaneamente.

---

## 5. Última Tarefa Executada

- **Complemento 16-A — ChessForge Interactive Books (`2026-12-03`):** criação da migração `018_interactive_books.sql` (`v18`), módulo Rust `src-tauri/src/books/*`, transporte `cf-backup-v1` (`v18`), domínio TS `interactiveBooksPreview.ts`, componente `InteractiveBooksView.tsx` na nova aba independente `Livros`, suítes de testes Vitest/Rust/Playwright e documentação completa (`BOOKS_ARCHITECTURE.md`, `INTERACTIVE_BOOKS.md`, `BOOK_CONTENT_FORMAT.md`, `BOOK_IMPORT.md`, `PLATFORM_PARITY.md` e atualizações correlatas).

---

## 6. Próximas Tarefas

1. Aguardar o próximo prompt de continuidade (ex.: Complemento 16-B / novos pacotes ou pipelines específicos de livros interativos).
2. Aplicar *code-splitting* modular caso desejado para reduzir o chunk JS principal (`~1,09 MB` minificado).
3. Recompilar instalador NSIS e APK/AAB Android quando solicitado para corte de release.

---

## 7. Testes Realizados (`2026-12-03`)

- **`npm run build` (`tsc --noEmit && vite build`):** aprovado (0 erros TypeScript).
- **`npm test` (Vitest):** **38/38 aprovados** em 10 arquivos (incluindo `interactiveBooks.test.ts`).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com **0 avisos**.
- **`cargo test --locked`:** **131/131 aprovados** (58 unitários + 73 integração SQLite `v1` → `v18`, incluindo os 5 testes de `interactive_books.rs`).
- **`npm run test:e2e` (Playwright no Microsoft Edge):** **29/29 fluxos aprovados** (incluindo `interactive-books.spec.ts` e `release-audit.spec.ts` com 14 módulos verificados em desktop e Android `390×844` + modo offline).
- **`npm audit` / `cargo-audit`:** **0 vulnerabilidades**.

---

## 8. Problemas Conhecidos

1. **Visualização inline de PDF bruto no Android WebView:** no Modo 1 (`Leitura acompanhada`), o WebView2 do Windows renderiza o PDF inline no `<iframe>`, enquanto o WebView padrão do Android pode não renderizar `application/pdf` inline — porém todas as referências de página, diagramas FEN, notas e o tabuleiro alternável funcionam 100% nativamente no Android, e pacotes `cf-book-pack-v1` dispensam completamente o PDF no mobile.
2. **Tamanho do bundle JS principal (`1.094,84 kB` minificado / `307,74 kB` gzip):** acima do alerta padrão de 500 kB do Vite; candidato a *lazy loading* por rota.
3. **Avisos informativos transitivos no `cargo-audit`:** 0 vulnerabilidades, mantendo avisos conhecidos de manutenção (`chrono`, `proc-macro-error`, `glib` Linux-only e `pin-project-lite 0.2.18` yanked).
