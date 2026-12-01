# Changelog — ChessForge

Todas as alterações relevantes do ChessForge estão registradas neste documento (formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e [SemVer 2.0](https://semver.org/lang/pt-BR/)).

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
