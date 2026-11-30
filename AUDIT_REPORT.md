# Relatório de Auditoria Técnica — ChessForge (Baseline `0.4.1`)

- **Versão de referência auditada:** `0.4.0` (commit `376896c852e30e6d14aa3570d38157ed05004683` em `main`; confirmado via `git log` que não havia commits posteriores na `main`)
- **Candidata estabilizada:** `0.4.1` (branch `fix/audit-0.4.1-baseline`)
- **Escopo inspecionado:** 100% dos arquivos em `src/`, `src-tauri/src/`, `src-tauri/migrations/`, `tests/`, `.github/workflows/`, `licenses/`, manifestos (`package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`) e documentação do repositório.

---

## 1. Causa Raiz do Problema Crítico Confirmado (CI NSIS — Run `46516828052`)

### Evidências coletadas
- **Execução GitHub Actions:** [`46516828052`](https://github.com/EduardoTostesC/chessforge/actions/runs/46516828052) (job `142194570290`, `windows-latest`, `2026-11-30T21:26:51Z`–`21:45:29Z`).
- Todos os passos de validação (`npm ci`, `npm audit`, `cargo audit`, `npm run build`, `npm test`, `npm run test:e2e`, `cargo fmt --check`, `cargo clippy`, `cargo test`) e a compilação de `chessforge.exe` foram concluídos com sucesso.
- A falha ocorreu na etapa de empacotamento `npm run tauri -- build --bundles nsis` com:
  `failed to bundle project: hash mismatch of downloaded file` durante o download de `nsis-3.13.zip`.
- **Inspeção forense do `tauri-bundler 2.10.6` (`@tauri-apps/cli@2.12.6`):**
  - URL oficial embutida: `https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip` (publicado em `2026-10-09T03:52:39Z`, `2.363.925` bytes).
  - SHA-1 esperado pelo `tauri-bundler`: `DB14F8AF2EA346B786C6AE19343F61AAF5E09B8E` (SHA-256 oficial do asset GitHub: `BA63DFFC4410EE89193E1CB5A41989991BD77C61068DA17E3156D136B7B0B3D8`).
  - O arquivo oficial upstream **não foi alterado** e corresponde bit a bit ao hash esperado (confirmado por download direto e por build limpo local).
  - Em `crates/tauri-bundler/src/utils/http_utils.rs`, `download()` realiza uma **única requisição HTTP (`ureq 3`) sem retentativas e sem validação de `Content-Length`**; qualquer truncamento transitório de stream/CDN/Azure Blob em `release-assets.githubusercontent.com` devolve bytes parciais e aciona `Error::HashError` imediatamente.
  - Adicionalmente, `@tauri-apps/cli@2.12.6` usava diretório de cache não versionado (`NSIS/`), `nsis_tauri_utils` `0.5.3` verificado apenas por SHA-1, não suportava `NSIS_PATH` no Windows, e o workflow `.github/workflows/windows.yml` executava compilação e empacotamento em um único passo monolítico, descartando o artefato compilado quando o bundler falhava.

### Correção implementada (sem desabilitar ou enfraquecer validação de integridade)
1. **Atualização do bundler:** `@tauri-apps/cli` atualizado de `2.12.6` para **`2.13.0`** (`tauri-bundler 2.11.0`, mantendo `@tauri-apps/api@2.12.5` alinhado à crate `tauri@2.12.7`), trazendo cache isolado por versão (`NSIS-3.13`, `NSIS-plugins/nsis_tauri_utils-0.6.1`), suporte a `NSIS_PATH` no Windows e validação **SHA-256** de `nsis_tauri_utils 0.6.1` e de todas as DLLs extraídas.
2. **Pré-preparo criptograficamente verificado (`scripts/prepare-nsis-tools.ps1`):** baixa as URLs oficiais com TLS 1.2+, até 4 tentativas com backoff exponencial, conferência de tamanho (`2.363.925` bytes), validação dupla **SHA-256 + SHA-1** de `nsis-3.13.zip`, SHA-1 de `NSIS.exe` (`6D45D4E8CCF18FE1FDAC9164058F356102A2ECF2`) e **SHA-256** de `nsis_tauri_utils.zip` e das 3 DLLs (`x86-unicode`, `x86-ansi`, `amd64-unicode`), mantendo limpeza atômica em falha. O `tauri-bundler` continua executando integralmente suas próprias checagens de hash sobre o cache.
3. **Separação de compilação e empacotamento em `.github/workflows/windows.yml`:**
   - Job `verify-and-compile`: executa todas as verificações, auditorias e testes, compila apenas o binário (`npm run tauri -- build --no-bundle`) e publica o artefato de diagnóstico **`ChessForge-Windows-x64-binary-diagnostic`** com `SHA256SUMS-binary.txt` (claramente identificado como artefato de diagnóstico, não instalador/release final).
   - Job `package-nsis` (`needs: verify-and-compile`): valida o SHA-256 do binário recebido, usa cache versionado das ferramentas NSIS + `scripts/prepare-nsis-tools.ps1`, executa `npm run tauri -- bundle --bundles nsis` com `NSIS_PATH` explícito e publica **`ChessForge-Windows-x64-nsis-installer`** com `SHA256SUMS-nsis.txt`. Se o empacotamento falhar, o workflow falha visivelmente sem marcar entrega incompleta como estável, preservando o diagnóstico do binário.

---

## 2. Achados de Auditoria por Severidade

### P0 — Crítico

| ID | Área | Achado verificado na `0.4.0` | Status na `0.4.1` |
| --- | --- | --- | --- |
| **P0-1** | CI / Empacotamento | Falha `hash mismatch of downloaded file` em `nsis-3.13.zip` sem retentativa no `tauri-bundler 2.10.6` e workflow monolítico sem separação entre compilação e empacotamento. | **Corrigido** (`@tauri-apps/cli@2.13.0`, `scripts/prepare-nsis-tools.ps1`, `.github/workflows/windows.yml` em 2 jobs). |
| **P0-2** | Catálogo / Deduplicação | `fingerprint()` ignorava `UTCTime`/`StartTime`/`Link` e `import_remote()` vinculava dois `external_id` distintos da mesma plataforma ao mesmo `game_id` em revanches no mesmo dia com lances idênticos, descartando o segundo PGN e corrompendo `game_sources`. | **Corrigido** (`catalog.rs`: desambiguadores opcionais `UTCTime`/`StartTime`/`Link` compatíveis com v1 + invariante `same_platform_conflict` com `remote_disambiguated_fingerprint`; coberto em `native_integration.rs`). |
| **P0-3** | Engine UCI / Shutdown | Ausência de Windows Job Object (`KILL_ON_JOB_CLOSE`) permitindo `stockfish.exe` órfão em crash; possível stall do pipe `sync_channel(64)` durante `quit_gracefully()`; falha de `quit_gracefully()` em erros de handshake; bloqueio duplo síncrono na main thread em `ExitRequested` + `Exit`. | **Corrigido** (`engine.rs`: `win_job::JobGuard`, drenagem de `lines` em `quit_gracefully()`, cleanup unificado em `analyze()`; `lib.rs`: guarda `AtomicBool` single-shot no shutdown). |

### P1 — Alto

| ID | Área | Achado verificado na `0.4.0` | Status na `0.4.1` |
| --- | --- | --- | --- |
| **P1-1** | Sync / Tombstones | `delete_game` removia `game_sources` em cascata sem registrar tombstone, fazendo partidas excluídas do mês atual/anterior (Chess.com), últimos 7 dias (Lichess) ou `full_history` ressuscitarem na próxima sincronização. | **Corrigido** (migração v5 `005_sync_tombstones.sql` com tabela `deleted_game_sources`, `delete_game` transacional, pré-filtro e defesa em profundidade em `catalog.rs` e `online/mod.rs`; importação manual PGN continua permitida). |
| **P1-2** | UI / Histórico | `MoveHistory.tsx` usava `active.offsetTop` sem `position: relative` em `.moves`, calculando offset relativo a `<body>` e quebrando o auto-scroll ao voltar para os primeiros lances. | **Corrigido** (`MoveHistory.tsx` via `getBoundingClientRect()` + `position: relative` em `.moves`). |
| **P1-3** | Preservação de PGN | (a) Regex de `hasVariations` falhava com `{` em cabeçalhos ou tag+comentário na mesma linha; (b) `appendMove()` via `chess.js` descartava NAGs (`!`, `$1`), `;` e `%`; (c) `pgn-stream.ts` contava whitespace final contra `MAX_PGN_BYTES` e não tratava CR-only (`\r`); (d) `NotationDialog.tsx` usava `file.text()` (UTF-8 permissivo) em vez de UTF-8 fatal. | **Corrigido** (`chess.ts`: scanner dedicado `scanPgnFeatures` + flag `preserveOriginal`; `pgn-stream.ts`: buffer de espaço pendente + suporte CR-only; `NotationDialog.tsx`: `TextDecoder('utf-8', { fatal: true })`; novos testes em `chess.test.ts` e `pgn-stream.test.ts`). |
| **P1-4** | Acessibilidade / Atalhos | Atalhos globais (`←`, `→`, `F`, `Home`, `End`) vazavam por trás do modal de promoção (`role="dialog"`), `Shift+F` era bloqueado por `event.shiftKey`, modal de promoção não tinha focus trap nem devolvia foco ao confirmar, e `Home`/`End`/`↑`/`↓` eram sequestrados com foco no tabuleiro/sidebar. | **Corrigido** (`App.tsx`, `Board.tsx` e novo teste Playwright em `tests/studio.spec.ts`). |
| **P1-5** | Validação IPC | `catalog.rs` não validava contadores 5/6 de `initial_fen` nem faixa `10..=4000` de `white_elo`/`black_elo` e `source.*_rating`; `save_workspace` aceitava bytes de controle NUL. | **Corrigido** (`catalog.rs` reutiliza `engine::validate_fen`, valida/sanitiza ratings; `persistence.rs` bloqueia caracteres de controle em `workspace.pgn`; coberto em `native_integration.rs`). |
| **P1-6** | Licenças & Jurídico | (a) Ausência de arquivo `LICENSE` na raiz e campo `license` em `package.json`/`Cargo.toml` para o código-fonte do ChessForge; (b) `licenses/` no instalador NSIS omitia crates Rust diretas (`cozy-chess`, `serde`, `serde_json`, `sha2`, `time`, `tokio`, `tauri`) e transitivas de runtime com obrigações específicas (`option-ext` MPL-2.0, `icu_*` Unicode-3.0, `foldhash` Zlib). | **Parcialmente corrigido / Pendência jurídica registrada:** todos os textos oficiais de terceiros de runtime foram adicionados em `licenses/` e documentados em `THIRD_PARTY_LICENSES.md`. A escolha da licença do código-fonte próprio do ChessForge permanece **pendente de decisão expressa do proprietário** (nenhuma licença foi adotada unilateralmente). |
| **P1-7** | Compatibilidade Android APK | 7 bloqueadores reais identificados: `.exe` hardcoded em `engine.rs`/`desktop.ts`, ausência de `lib.rs` (resolvido parcialmente nesta entrega) e `mobile_entry_point`/`crate-type`, `reqwest` com `native-tls` (OpenSSL no NDK), CSP `http://ipc.localhost` e apenas `icon.ico`, Drag-and-Drop HTML5 no `Board.tsx`, `<a download>` de `blob:` em `NotationDialog.tsx`, e buffer de 64 MiB JSON do Chess.com em RAM. | **Registrado para Fase 7 (`MOBILE.md`)**; estrutura `src-tauri/src/lib.rs` já preparada na `0.4.1`, demais itens documentados explicitamente em `MOBILE.md` sem implementação prematura antes da baseline estável. |

### P2 — Médio

| ID | Área | Achado verificado na `0.4.0` | Status na `0.4.1` |
| --- | --- | --- | --- |
| **P2-1** | Engine / UX | Sair da aba Análise não cancelava o Stockfish em execução, travando botões em Configurações sem explicação. | **Corrigido** (`App.tsx`: `navigate()` cancela análise ativa ao sair de `'analysis'`). |
| **P2-2** | Compatibilidade CSS | `100dvh` em `.studio-grid` e `.board-stage` sem fallback `vh` conflita com `build.target: 'chrome107'` (`dvh` exige Chromium 108+). | **Corrigido** (`styles.css`: fallback `100vh` explícito antes de `100dvh`). |
| **P2-3** | Contraste WCAG AA | Coordenadas em casas escuras (`#f6f4e4` sobre `#707d5e` com `opacity: .9`) tinham contraste ~3,5:1 (< 4,5:1 AA). | **Corrigido** (`styles.css`: `--board-dark: #5f6d4d`, `#ffffff`, `opacity: 1` → contraste **5,55:1** AA). |
| **P2-4** | Engine / PV | Clicar na linha PV no fim de um estudo aberto (`Result "*"`) mutava o PGN em vez de abrir exploração temporária. | **Corrigido** (`App.tsx`: `playUci()` sempre usa `forceExploration = true`; coberto em `studio.spec.ts`). |
| **P2-5** | Rede / Sync | Fluxo NDJSON do Lichess sem limite total de bytes/registros; HTTP 429 podia dormir 60 s duas vezes na mesma chamada `get()`. | **Corrigido** (`providers.rs`: limites de `128 MiB` e `50.000` registros; `http.rs`: encerra após persistir cooldown na segunda resposta 429). |
| **P2-6** | Backfill / ECO | `pgn_tag_value` e `pgn_eco` falhavam em PGNs com múltiplas tags na mesma linha (`[White "A"][ECO "C88"]`). | **Corrigido** (`persistence.rs::pgn_tag_value` parser compartilhado com `providers.rs::pgn_eco`; coberto em `native_integration.rs`). |
| **P2-7** | Dependências | `tailwindcss` + `@tailwindcss/vite` presentes apenas para o Preflight (zero classes utilitárias no JSX); `sha2 0.11.2` marcado como `yanked` no `Cargo.lock`. | **`sha2` corrigido (`0.11.3`, 0 yanked no `cargo audit`)**; uso apenas de Preflight do Tailwind documentado em `README.md`/`ARCHITECTURE.md` (remoção opcional futura sem risco de regressão visual na `0.4.1`). |
| **P2-8** | Acessibilidade / Semântica | Botões `"Abrir"` em `OverviewView` sem `aria-label` contextual; destinos legais/capturas ausentes do `aria-label` da casa; `ErrorBoundary` fixo em `data-theme="dark"`; `<button>` sem `type="button"`. | **Corrigido** (`OverviewView.tsx`, `Board.tsx`, `ErrorBoundary.tsx`, `App.tsx`, `GameCatalog.tsx`, `OnlineSync.tsx`). |
| **P2-9** | Limites UCI | `supported` options e `MultiPvTracker.by_depth` sem teto de memória; tokens de `pv` não validados como UCI no Rust. | **Corrigido** (`engine.rs`: teto de 128 opções/profundidades + `is_valid_uci_move()`). |
| **P2-10** | Estratégia de Testes | Playwright simulava `__TAURI_INTERNALS__` sem exercitar SQLite real, migrações em disco, Serde IPC real, WAL concorrente ou Stockfish real em fluxo integrado. | **Corrigido / Mitigado** (nova suíte nativa real `src-tauri/tests/native_integration.rs` com 5 testes integrados + 1 teste integrado com Stockfish real; limites remanescentes de WebView2/UI nativa e rede pública documentados em `TESTING.md`). |
| **P2-11** | Consistência Docs × Código | 8 divergências identificadas entre documentação (`DATABASE_SCHEMA.md`, `ENGINE_PROTOCOL.md`, `README.md`, `IMPLEMENTATION_STATUS.md`, `THIRD_PARTY_LICENSES.md`) e o código real. | **Corrigido** (toda documentação sincronizada na `0.4.1`). |

### P3 — Baixo

| ID | Achado verificado na `0.4.0` | Status na `0.4.1` |
| --- | --- | --- |
| **P3-1** | Coluna legada `search_text` mantida sem leituras após migração v4. | **Documentado** em `DATABASE_SCHEMA.md` (preservada para compatibilidade de schema sem `ALTER TABLE DROP COLUMN` arriscado). |
| **P3-2** | `providers.rs` formatava `"1 dias/lance"` no plural. | **Corrigido** (`"1 dia/lance"` vs `"{days} dias/lance"`). |
| **P3-3** | Subqueries de `SUMMARY_SELECT` sem `ORDER BY` determinístico antes de `LIMIT 1`. | **Corrigido** (`ORDER BY platform, external_id LIMIT 1`). |
| **P3-4** | `headerRating` (`App.tsx`) divergia de `parseElo`; `timeControl` em `catalog.ts` media UTF-16 em vez de bytes UTF-8. | **Corrigido** (`App.tsx` e `catalog.ts` alinhados a Rust). |
| **P3-5** | `catalog::list` alocava `fold_search_text` antes de limitar o tamanho da busca; faltavam dobras `ß`, `æ`, `œ`, `ș`, `ț`, `ķ`, `ļ`. | **Corrigido** (`catalog.rs` + `persistence.rs`; testado com `Sträßer` e `Ștefan`). |
| **P3-6** | Nova conexão SQLite aberta por comando IPC (sem pool compartilhado). | **Pendente (otimização futura)** — desempenho atual adequado e seguro em WAL com `busy_timeout(5s)` + cache de inicialização. |
| **P3-7** | `chess_id()` rejeitava `/` final em URLs do Chess.com; `lichess_row` exige ID de 8 caracteres. | **Corrigido** `chess_id()` para tolerar barra final `/`; ID de 8 caracteres mantido como validação estrita do formato Lichess. |
| **P3-8** | `GamePage.totalCount?` opcional no TypeScript por causa de mock incompleto em `tests/sync.spec.ts`. | **Corrigido** (`totalCount: number` obrigatório em `catalog.ts` e `tests/sync.spec.ts`). |
| **P3-9** | `isSaved` ficava `false` ao restaurar workspace com cursor truncado; `NotationDialog` não limpava `setTimeout` ao desmontar; dica de atalhos omitia `↑`/`↓`. | **Corrigido** (`App.tsx`, `NotationDialog.tsx`). |
| **P3-10** | `catalog::import` aborta lote inteiro de 40 se 1 partida falhar validação Rust; `positionAt` é O(n); aperto leve em `.wdl-legend` na largura mínima 850px. | **Pendente (baixa prioridade)** — lote local é pré-validado no Web Worker antes do envio. |
| **P3-11** | Versões transitivas duplicadas no `Cargo.lock` (via Tauri/proc-macros) e `time` usado apenas para data UTC em `providers.rs`. | **Documentado** (sem impacto funcional ou de segurança). |

---

## 3. Verificações Executadas e Limites Reais

- **Aprovados nesta máquina Windows x64:**
  - `npm ci` (0 vulnerabilidades)
  - `npm run build` (`tsc --noEmit` + `vite build`)
  - `npm test` (18/18 Vitest)
  - `npm run test:e2e` (8/8 Playwright no Microsoft Edge sobre `vite preview`)
  - `cargo fmt --manifest-path src-tauri/Cargo.toml --check`
  - `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
  - `cargo test --locked --manifest-path src-tauri/Cargo.toml` (21 unitários + 5 integração nativa real em `native_integration.rs`)
  - `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored` com **Stockfish 19 oficial** (2/2 aprovados: `stockfish_smoke` + `native_stockfish_workspace_and_analysis_integration`)
  - `npm audit --audit-level=low` (0 vulnerabilidades)
  - `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked, 3 avisos informativos fora do alvo Windows x64)
  - `scripts/prepare-nsis-tools.ps1` (validação criptográfica SHA-256 + SHA-1 + DLLs)
  - `npm run tauri -- build --bundles nsis` → gerou `chessforge.exe` (`14.220.800` bytes) e `ChessForge_0.4.1_x64-setup.exe` (`3.610.255` bytes)
  - `npm run tauri -- bundle --bundles nsis` (inclusive sem `dist/`, validando o job isolado `package-nsis` do CI)
- **Verificações pendentes / limites externos:**
  - Execução remota do novo workflow `.github/workflows/windows.yml` no GitHub Actions após push da branch.
  - Teste manual de instalação/desinstalação do `ChessForge_0.4.1_x64-setup.exe` e interação completa dentro da janela WebView2 nativa em máquina Windows limpa.
  - Teste de sincronização ao vivo contra as APIs públicas reais do Chess.com e Lichess (evitado em testes automatizados por dependência de rede externa e rate limit).
  - Decisão expressa do proprietário sobre a licença do código-fonte do ChessForge (`LICENSE` na raiz e campo `license` nos manifestos).
  - Ambiente Android SDK/NDK não instalado nesta máquina (Fase 7 Mobile).
