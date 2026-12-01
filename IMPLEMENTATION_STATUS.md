# Estado da implementação

## ChessForge — Release Candidata Multiplataforma `1.0.0-rc.1` (`release/1.0.0-rc.1`)

Auditoria técnica completa, alinhamento de versão (`1.0.0-rc.1`), SBOM CycloneDX 1.5 ([sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json)), benchmarks reais de 100 / 1.000 / 10.000 partidas, testes reais com Stockfish 19 oficial e compilação dos 4 artefatos Windows x64 + Android `arm64-v8a`. Relatório detalhado de auditoria e critérios de aprovação da `1.0.0` definitiva em [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md).

| Área | Implementado e verificado |
| --- | --- |
| Release Candidata `1.0.0-rc.1`, SBOM e Governança | Versão `1.0.0-rc.1` alinhada em `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `tauri.properties` e UI (`Sidebar.tsx`); SBOM CycloneDX 1.5 (659 componentes, **0 GPL/AGPL**); `android:allowBackup="false"`; limpeza de `games_fts` pós-`Restore`; [INSTALL.md](INSTALL.md), [CHANGELOG.md](CHANGELOG.md), [USER_GUIDE.md](USER_GUIDE.md), [DEVELOPER_GUIDE.md](DEVELOPER_GUIDE.md) e [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md) |
| Banco Profissional (`pro_db.rs`, migração v11) | Indexação incremental de posições (hash 64-bit + verificação exata `pos_key` contra colisões), estrutura de peões (`pawn_hash` + `pawn_key`), sequências de lances SAN/UCI, aberturas CC0, busca textual **SQLite FTS5** (`unicode61 remove_diacritics 2`), paginação por cursor e benchmarks reais em `--release` de 100 / 1.000 / 10.000 partidas (170.000 posições: `4.621,1 g/s` importação, `2,41 ms` FTS5, `24,92 ms` posição exata) |
| Preparação para Torneios, Adversários, Multi-Engine UCI, Syzygy e Relatórios (`tournaments.rs`, `opponents.rs`, `engines_hub.rs`, `syzygy.rs`, `reports.rs`, `CompetitivePrepView.tsx`) | Plano pré-torneio em 6 frentes + revisão pós-rodada; adversários estritamente isolados (`ownership='opponent'`) com IC 95% e aviso de incerteza; múltiplas engines UCI + sparring com força ajustável; Syzygy local WDL/DTZ/mate/50 lances sem exigir 7 peças; 7 relatórios exportáveis (MD/HTML/JSON) com metadados obrigatórios |
| Backup Portátil e Intercâmbio (`src-tauri/src/backup/*`, `BackupPanel.tsx`, [BACKUP_FORMAT.md](BACKUP_FORMAT.md)) | Formato versionado `.cfbackup` (`cf-backup-v1`, schema v6–v11) com snapshot consistente SQLite Online Backup API, criptografia opcional Argon2id + XChaCha20-Poly1305 com AAD, modos `import`/`merge`/`restore` com confirmação explícita e `.pre-restore.bak` |
| Fundação Android, Interface Mobile, Academy, Adaptive Coach, Opening & Player Intelligence, Engine Persistente e Sync | Integralmente preservados, testados e empacotados em Windows x64 (`chessforge.exe` + NSIS) e Android `arm64-v8a` (APK + AAB) |

## Verificações executadas

- **`npm run build`:** `tsc --noEmit` + `vite build` aprovados sem erros.
- **`npm test` (Vitest):** 22/22 aprovados em 5 arquivos.
- **`npm run test:e2e` (Playwright):** 17/17 aprovados no Microsoft Edge (incluindo `tests/release-audit.spec.ts` para acessibilidade, claro/escuro, overflow e offline).
- **`cargo fmt --check` e `cargo clippy --locked --all-targets -- -D warnings`:** aprovados com 0 avisos.
- **`cargo test --locked` + testes reais Stockfish 19 + benchmark `--release` 100/1k/10k:** **87/87 aprovados** (44 unitários + 40 integração + 2 Stockfish 19 oficiais + 1 benchmark de escala 100/1.000/10.000 partidas).
- **Auditorias e empacotamento Windows + Android (`1.0.0-rc.1`):** `npm audit --audit-level=low` (0 vulnerabilidades), `cargo audit --file src-tauri/Cargo.lock` (0 vulnerabilidades, 0 yanked), SBOM CycloneDX (0 GPL/AGPL), startup nativo Windows (`454 ms`, host `41,81 MiB` WS), e 4 artefatos com SHA-256 registrados em [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md).

## Limites conhecidos e pendências reais

- **Validação em emulador / dispositivo Android físico pendente (`adb devices` vazio neste ambiente):** a versão Android **não** deve ser considerada validada em hardware apenas pela compilação do APK; permanecem pendentes testes presenciais de instalação, abertura, SQLite entre reinícios, SAF nativo, `rustls` ao vivo, rotação física, memória/bateria e execução real de `libstockfish.so` em aparelho ARM64.
- **Stockfish embarcado no APK:** o APK padrão não inclui `libstockfish.so` (evitando redistribuição GPLv3 sem pacote-fonte correspondente); o guia de compilação NDK e obrigações GPLv3 está em [BUILD_ANDROID.md](BUILD_ANDROID.md) e [MOBILE.md](MOBILE.md).
- **Pendência jurídica do projeto próprio:** falta arquivo `LICENSE` na raiz (aguardando decisão do proprietário) e validação manual do instalador NSIS em máquina Windows limpa.
