# Relatório de Auditoria Final — ChessForge `1.0.0-rc.1`

**Data da auditoria:** `2026-12-01` · **Branch:** `release/1.0.0-rc.1` · **Versão candidata:** `1.0.0-rc.1`  
**Ambiente de execução:** AMD Ryzen 7 5700X (8 núcleos / 16 threads), 31,89 GiB RAM, Windows 11 Pro (`10.0.26300`), Node.js 24 LTS, Rust estável, NSIS 3.13, JDK 17, Android SDK 36, Android NDK `27.2.12479018`, Microsoft Edge (Playwright), Stockfish 19 oficial (`nn-1a298aa575a0.nnue`).  
**Dispositivos Android conectados (`adb devices`):** nenhum neste ambiente (diferenciação explícita abaixo).

> **Veredito técnico:** **APROVADO COMO RELEASE CANDIDATA (`1.0.0-rc.1`) — NÃO AUTORIZADO AINDA PARA `1.0.0` DEFINITIVA** até a conclusão dos bloqueios externos listados na Seção 5 (licença própria do projeto, assinatura de código Windows/Android, testes presenciais em hardware Android físico e validação em máquina Windows limpa).

---

## 1. Artefatos gerados e checksums SHA-256 reais (`1.0.0-rc.1`)

| Artefato | Plataforma | Tamanho real | SHA-256 |
| --- | --- | ---: | --- |
| `src-tauri/target/release/chessforge.exe` | Windows x64 | `26.699.264 bytes` (`25,46 MiB`) | `57683975EEC35D20CC9A78DBF5E700A50871B572716F16E7049E75617BB0E590` |
| `src-tauri/target/release/bundle/nsis/ChessForge_1.0.0-rc.1_x64-setup.exe` | Windows x64 (NSIS) | `5.354.253 bytes` (`5,11 MiB`) | `18177C1E251978D5D21047FDCDB1BAE4589015554EABABC8AA4C0C15109D83AC` |
| `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk` | Android `arm64-v8a` (APK) | `11.879.950 bytes` (`11,33 MiB`) | `A73F159A1A9A547822003E2D15E9EDA200FD5A6B3A9172562E33BD799DE9CD7A` |
| `src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab` | Android `arm64-v8a` (AAB) | `12.780.747 bytes` (`12,19 MiB`) | `F58AA2B38D1FE2D51A29450A4CFE7E4C3FE635B2BF0C4C6B8DCECE36F56C3763` |

---

## 2. Benchmarks reais medidos (sem estimativas)

### 2.1 Escala do banco local (100, 1.000 e 10.000 partidas — modo `--release`)

Executado via `cargo test --release --locked --manifest-path src-tauri/Cargo.toml --test release_audit_benchmarks -- --ignored --nocapture`:

| Conjunto | Posições indexadas | Importação | Importação/s | Indexação ProDB+FTS5 | Indexação/s | Banco após importação | Banco após indexação (SQLite+WAL) | Catálogo keyset | Posição exata (hash+colisão) | Estrutura de peões | Sequência de lances | Busca SQLite FTS5 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **100** | 1.700 | `46 ms` | `2.173,9 g/s` | `46 ms` | `2.173,9 g/s` | `0,51 MiB` | `0,90 MiB` | `2,06 ms` | `2,33 ms` | `1,94 ms` | `1,87 ms` | `2,01 ms` |
| **1.000** | 17.000 | `195 ms` | `5.128,2 g/s` | `294 ms` | `3.401,4 g/s` | `1,07 MiB` | `4,96 MiB` | `2,40 ms` | `4,06 ms` | `3,88 ms` | `2,35 ms` | `2,24 ms` |
| **10.000** | 170.000 | `2.164 ms` | `4.621,1 g/s` | `13.356 ms` | `748,7 g/s` | `7,02 MiB` | `46,58 MiB` | `2,23 ms` | `24,92 ms` | `25,29 ms` | `5,98 ms` | `2,41 ms` |

### 2.2 Análise real com Stockfish 19 oficial e taxa de acerto do cache

Executado via `$env:CHESSFORGE_TEST_STOCKFISH = "...\stockfish-windows-x86-64-universal.exe"` (`depth=12`, `time_ms=2000`, `multi_pv=2`, `threads=2`, `hash_mb=64`, NNUE `nn-1a298aa575a0.nnue`):

- **Partida individual (cache frio, 16 meios-lances):** `1.211 ms`, `1.635.914` nós, precisão Brancas `100,0%` (ACPL `0,0`), Pretas `97,7%` (ACPL `6,3`).
- **Lote 2 partidas seguintes (32 meios-lances / 34 posições):** `1.072 ms`, **`11` cache hits** (`32,4%` de taxa de acerto por reaproveitamento de aberturas), `40` entradas gravadas no cache.
- **Persistência da sessão UCI:** `40` buscas consecutivas no mesmo processo (`PID 9668`), **`0` reinícios**.

### 2.3 Inicialização nativa, memória Windows e responsividade da interface

- **Inicialização nativa Windows (`chessforge.exe` `1.0.0-rc.1`):** `MainWindowHandle` criado e título `"ChessForge"` pronto em **`454 ms`**.
- **Memória do processo host Rust/Tauri (`chessforge.exe` em repouso):** Working Set **`41,81 MiB`**, Private Memory **`6,36 MiB`** *(processos filhos de renderização do WebView2 são gerenciados separadamente pelo runtime Microsoft Edge WebView2)*.
- **Responsividade de UI (Playwright sobre `vite preview`):** todas as 11 trocas de tela concluídas abaixo do limite de `2000 ms`, `0` botões visíveis sem nome acessível, `0` erros de console/página e `0` overflow horizontal em `1440×900` e `390×844` nos temas Escuro e Claro.
- **Consumo de recursos em Android físico:** **não medido em hardware real** (sem dispositivo/emulador conectado via ADB neste host).

---

## 3. Auditoria de segurança, permissões, SBOM e licenças

- **Capacidades Tauri ([main.json](src-tauri/capabilities/main.json)):** restritas exclusivamente a `core:default`, `dialog:allow-open` e `dialog:allow-save`.
- **CSP:** restritiva tanto no Windows ([tauri.conf.json](src-tauri/tauri.conf.json)) quanto no Android ([tauri.android.conf.json](src-tauri/tauri.android.conf.json)), impedindo exfiltração direta pelo WebView (`connect-src` limitado a `ipc:`/`tauri.localhost`).
- **TLS e rede:** todas as chamadas públicas Chess.com e Lichess ocorrem em Rust (`reqwest`) sobre HTTPS com domínios fixos, sem redirecionamentos automáticos (`native-tls` no Windows; `rustls` no Android). `usesCleartextTraffic="false"` no Android release.
- **Proteção de backup e segredos:** `android:allowBackup="false"` aplicado em `AndroidManifest.xml` durante esta auditoria; `0` arquivos `.jks`/`.keystore`/`.pem`/`.env` versionados no Git; `engine_path`, `configured_engines` e `syzygy_settings` estritamente máquina-locais; backup `cf-backup-v1` usa SQLite Online Backup API + Argon2id + XChaCha20-Poly1305 com AAD.
- **Auditoria de dependências:** `npm audit --audit-level=low` = **0 vulnerabilidades**; `cargo audit --file src-tauri/Cargo.lock` = **0 vulnerabilidades, 0 crates yanked** (525 crates auditados).
- **SBOM CycloneDX 1.5 ([sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json)):** **524 crates Rust + 135 pacotes npm = 659 componentes**; **0 ocorrências GPL/AGPL em dependências de runtime**. Stockfish permanece executável externo sob GPLv3, sem redistribuição binária no instalador Windows nem no APK/AAB padrão.

---

## 4. Separação objetiva de verificação

### 4.1 Funcionalidades concluídas e verificadas (nativo real + automatizado)
- Núcleo SQLite WAL e cadeia de migrações `v1 → v11` (`legacy_upgrade_v1_to_v11`, `v2`, `v3`, `v5` preservando dados).
- Importação PGN streaming em Web Worker, validação dupla (`chess.js` + `cozy-chess`), deduplicação SHA-256 e tombstones restauráveis.
- Engine Stockfish persistente (`EngineBackend`/`EngineSession`), streaming `Channel`, fila persistente, cache SHA-256 ciente de repetição/50 lances, métrica `cf-eval-v1` e PGN anotado não destrutivo (verificados com **Stockfish 19 oficial real**).
- Player Intelligence (19 padrões, IC 95% de Wilson, ratings separados por plataforma), Opening Intelligence (base CC0 3.865 linhas, transposições, árvore editável e **FSRS-5**), ChessForge Academy (Lichess CC0 streaming `.csv`/`.csv.zst`, gerador 7 critérios, cálculo sem mover peças) e Treinador Adaptativo (`cf-coach-v1`).
- Banco Profissional (posição exata, estrutura de peões com proteção anti-colisão, sequências SAN/UCI, SQLite FTS5, benchmark até 10.000 partidas), Torneios, Adversários isolados (`ownership='opponent'`), Multi-Engine UCI + sparring, Syzygy local (WDL/DTZ/mate/50 lances) e 7 Relatórios exportáveis (MD/HTML/JSON).
- Backup Portátil e Intercâmbio (`cf-backup-v1`): snapshot Online Backup API, Argon2id + XChaCha20-Poly1305, modos `import`/`merge`/`restore`, confirmação explícita, limpeza FTS5 pós-restore e rollback atômico + `.pre-restore.bak`.
- Compilação real de artefatos `1.0.0-rc.1`: `chessforge.exe`, instalador NSIS, APK `arm64-v8a` e AAB `arm64-v8a`.
- Acessibilidade básica, temas Escuro/Claro, responsividade desktop/mobile e funcionamento 100% offline.

### 4.2 Funcionalidades parcialmente verificadas (simulado / sem hardware externo)
- **Versão Android (`arm64-v8a`):** compilação nativa NDK 27 + APK + AAB + lógica mobile/Pointer Events/SAF/thermal controller verificadas em testes automatizados e Playwright viewport mobile (`390×844` / `844×390`), **mas sem instalação/execução em emulador ou smartphone Android físico** (`adb devices` vazio).
- **Sincronização Chess.com e Lichess:** protocolos HTTP, `ETag`/`Last-Modified`, `Retry-After` 429, janelas incrementais, NDJSON e validação verificados com mocks e testes unitários/integração; **sem teste ao vivo contra as APIs públicas externas durante esta rodada**.
- **Instalação e desinstalação NSIS em Windows limpo:** instalador `ChessForge_1.0.0-rc.1_x64-setup.exe` gerado e executável `chessforge.exe` iniciado com sucesso no host de desenvolvimento, **pendente execução do assistente NSIS completo e desinstalação em máquina Windows 10/11 limpa**.
- **Tablebases Syzygy com arquivos completos em disco:** validado com headers mágicos oficiais, oráculo exato de finais/regra dos 50 lances e mocks UCI; pendente teste manual com pacote real Syzygy 3–5 peças (~1 GiB) conectado ao Stockfish.

### 4.3 Problemas identificados e corrigidos nesta auditoria
1. `AndroidManifest.xml` permitia Android Auto Backup por omissão (risco de cópia crua de SQLite WAL) → corrigido com `android:allowBackup="false"`.
2. `BackupMode::Restore` não limpava a tabela virtual `games_fts` (sem cascade FK), podendo deixar órfãos na busca FTS5 → corrigido em `src-tauri/src/backup/mod.rs` + teste de regressão em `release_audit_benchmarks.rs`.
3. `Sidebar.tsx` exibia versão fixa `v0.4.1` → corrigido para ler `package.json` dinamicamente (`v1.0.0-rc.1`).
4. `scripts/generate-sbom.ps1` falhava no PowerShell 5.1 com chave vazia `""` do `package-lock.json` → substituído por `scripts/generate-sbom.mjs` (Node 24 multiplataforma).

---

## 5. Bloqueios externos e riscos residuais

### Bloqueios externos (impedem publicar `1.0.0` definitiva hoje)
1. **Licença do código-fonte próprio do ChessForge:** ausência de arquivo `LICENSE` na raiz do repositório (aguardando definição expressa do proprietário).
2. **Validação em dispositivo Android físico (`arm64-v8a`):** confirmar instalação, abertura, SQLite entre reinícios, SAF real, `rustls` ao vivo, rotação física, consumo de RAM/bateria e `libstockfish.so` opcional.
3. **Validação em máquina Windows 10/11 limpa:** instalar e desinstalar `ChessForge_1.0.0-rc.1_x64-setup.exe`, validar WebView2 e sincronização ao vivo Chess.com/Lichess.
4. **Assinatura de código de produção:** certificado Authenticode (Windows, para mitigar alertas SmartScreen) e keystore oficial de upload (Google Play / Android).

### Riscos residuais
- Bundle principal JS (`569,53 kB` minificado / `162,94 kB` gzip) acima do alerta padrão de 500 kB do Vite — aceitável em app local empacotado, recomendável *code-splitting* por aba em versões `1.0.x`.
- Avisos transitivos não críticos do `cargo audit`: `chrono` (`unmaintained`, transitiva de `tauri-utils`/ecossistema) e `glib` (`unsound` apenas em Linux/GTK, inaplicável a Windows/Android).
- Avisos de depreciação de API legada do Gradle/AGP 9 gerados pelo template Tauri 2 Android (compatível hoje; acompanhar atualizações do Tauri CLI antes do Gradle 10).

---

## 6. Critérios objetivos para autorizar a versão `1.0.0` definitiva

O ChessForge deverá ser promovido de `1.0.0-rc.1` para **`1.0.0`** somente quando **todos** os critérios abaixo forem comprovados:
- [ ] Definição e inclusão do arquivo `LICENSE` próprio pelo proprietário do projeto.
- [ ] Execução aprovada de instalação, atualização a partir da `0.4.x`, sincronização ao vivo e desinstalação do instalador NSIS em máquina Windows 10/11 limpa.
- [ ] Execução aprovada do APK/AAB assinado em ao menos 1 aparelho físico Android `arm64-v8a` (abertura, SQLite entre reinícios, SAF `.cfbackup`, `rustls` ao vivo, medição real de RAM/bateria).
- [ ] Assinatura dos artefatos de produção (Windows Authenticode + Android release keystore) e revisão final de `SHA256SUMS`.
- [ ] Autorização explícita do proprietário para criação da tag pública `v1.0.0` e publicação da release.
