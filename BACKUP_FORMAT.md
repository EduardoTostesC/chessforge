# Formato de Backup Portátil e Intercâmbio (`cf-backup-v1`)

Este documento especifica o formato portátil `.cfbackup` (`cf-backup-v1`), a criptografia opcional, as regras determinísticas de deduplicação e resolução de conflitos, o procedimento de transferência Windows ↔ Android, a recuperação após falhas e a avaliação arquitetural para futuras sincronizações opcionais (LAN e nuvem criptografada *opt-in*).

---

## 1. Princípio Local-First e Escopo

A sincronização independente com **Chess.com** e **Lichess** permite baixar novamente partidas públicas nos dois dispositivos, mas **não** transporta repertórios, estudos, anotações, marcações gráficas, análises Stockfish, exercícios gerados ou importados, histórico de revisão **FSRS-5**, planos do **Treinador Adaptativo** nem preferências.

O formato **`cf-backup-v1`** resolve essa lacuna mantendo o ChessForge **100% local-first**, sem exigir conta central nem servidor remoto.

### Domínios transportados (12 domínios)

| # | Domínio | Tabelas SQLite exportadas |
|---|---------|---------------------------|
| 1 | Perfis locais | `player_profiles` |
| 2 | Contas públicas vinculadas | `player_accounts` |
| 3 | Partidas, origens e tombstones | `games`, `game_sources`, `deleted_game_sources` |
| 4 | PGNs originais preservados | `games.pgn` (inalterado), `games.fingerprint` (32 bytes em Base64) |
| 5 | Análises Stockfish e orçamentos | `game_analyses`, `game_move_analyses` |
| 6 | Inteligência diagnóstica | `game_intelligence_index`, `move_diagnostic_tags` |
| 7 | Repertórios de aberturas | `repertoires`, `repertoire_nodes`, `repertoire_edges`, `repertoire_reference_games` |
| 8 | Estudos / tabuleiro aberto | `analysis_workspace` |
| 9 | Anotações e marcações gráficas | `repertoire_nodes.comment`, `repertoire_nodes.markings_json`, `repertoire_edges.comment`, `repertoire_edges.nag` |
| 10 | Exercícios e tentativas da Academia | `academy_exercises`, `academy_attempts` |
| 11 | Histórico de revisão espaçada (FSRS-5) | `srs_cards`, `srs_review_logs` |
| 12 | Planos de treinamento e preferências portáveis | `coach_profiles`, `coach_plans`, `coach_session_logs`, `application_settings` (subconjunto portável) |

### Dados estritamente excluídos (nunca exportados nem sobrescritos)

- `application_settings.engine_path`: caminho local do executável Stockfish (`.exe` no Windows ou `libstockfish.so` no Android). **Nunca** aparece no `.cfbackup` e **nunca** é alterado em `import`, `merge` ou `restore`.
- Credenciais, segredos ou tokens de autenticação (`credentials`, `authTokens`).
- Estado efêmero de rede e fila local (`sync_cooldowns`, `analysis_queue_jobs`, `position_eval_cache`).

---

## 2. Estratégia de Snapshot Consistente (WAL Seguro)

O banco SQLite local do ChessForge opera em modo **WAL** (`journal_mode = WAL`). Copiar diretamente os arquivos `chessforge.sqlite3`, `-wal` ou `-shm` enquanto o aplicativo está aberto pode gerar arquivos corrompidos ou inconsistentes.

Para impedir esse risco:

1. **Na exportação (`snapshot_sqlite_to_memory`)**: o Rust utiliza a API oficial **SQLite Online Backup API** (`rusqlite::backup::Backup`) para copiar as páginas consistentes do banco em uso para um banco SQLite isolado em memória antes de ler qualquer tabela.
2. **Antes de qualquer `restore` (`snapshot_sqlite_to_file`)**: antes de abrir a transação de substituição, o sistema grava um snapshot consistente `<db>.pre-restore.bak` usando a mesma API oficial `rusqlite::backup::Backup` (via arquivo temporário + `rename` atômico).
3. **Na gravação em disco (`write_atomic_bytes`)**: o arquivo `.cfbackup` é escrito em `<destino>.cfbackup.tmp`, sincronizado com `File::sync_all()` e promovido por `rename` atômico. Em caso de falta de espaço em disco ou erro de I/O, o temporário é removido e nenhum arquivo parcial permanece no destino.

---

## 3. Especificação do Envelope `.cfbackup` (`cf-backup-v1`)

O arquivo `.cfbackup` é um documento JSON UTF-8 com limite defensivo de leitura de **128 MiB**:

```json
{
  "manifest": {
    "formatVersion": "cf-backup-v1",
    "appVersion": "0.4.1",
    "schemaVersion": 10,
    "minCompatibleSchema": 6,
    "sourcePlatform": "windows",
    "createdAtMs": 1764500000000,
    "encrypted": false,
    "kdf": null,
    "cipher": null,
    "saltB64": null,
    "nonceB64": null,
    "payloadSha256": "<64 hex chars>",
    "payloadBytes": 12840,
    "recordCounts": {
      "profiles": 1,
      "accounts": 2,
      "games": 42,
      "...": 0
    },
    "excludedFields": [
      "enginePath",
      "credentials",
      "authTokens",
      "syncCooldowns",
      "analysisQueueJobs"
    ]
  },
  "payload": { "...": "presente apenas quando encrypted == false" },
  "ciphertextB64": "<Base64 presente apenas quando encrypted == true>"
}
```

### Validações obrigatórias antes de qualquer gravação local

1. **Formato e versão de schema**:
   - `formatVersion` deve ser `"cf-backup-v1"`.
   - `MIN_COMPATIBLE_SCHEMA` (`v6`) ≤ `schemaVersion` ≤ `CURRENT_SCHEMA_VERSION` (`v10`).
   - Backups de versões **mais novas** (`schemaVersion > 10`) são rejeitados explicitamente orientando a atualização do aplicativo.
   - Backups de versões **mais antigas compatíveis** (`v6`–`v9`) exibem aviso explícito e aplicam normalmente (tabelas inexistentes no schema antigo assumem vetores vazios).
2. **Integridade SHA-256**:
   - Em backups não criptografados, o payload é serializado com `serde_json` + `float_roundtrip` (garantindo fidelidade IEEE-754 bit-exata para métricas FSRS-5 e avaliações) e comparado ao `manifest.payloadSha256`.
   - Em backups criptografados, o SHA-256 é verificado diretamente sobre os bytes planos descriptografados.
3. **Validação de domínio enxadrístico**:
   - Todos os `fingerprintB64` devem decodificar exatamente em 32 bytes.
   - Todo `initialFen`, `rootFen` de repertório e `promptFen` de exercício é validado independentemente via `cozy-chess` (`engine::validate_fen`).
   - Partidas sem PGN ou com `plyCount <= 0` são rejeitadas.

---

## 4. Criptografia Opcional Autenticada

Quando o usuário ativa a proteção por senha na exportação:

- **Derivação de chave (KDF)**: **Argon2id v19** (`argon2` crate), parâmetros `m = 32768 KiB` (32 MiB — equilibrado para Android e Windows), `t = 3` iterações, `p = 1`, salt criptográfico aleatório de 16 bytes (`OsRng`), saída de 32 bytes (`Zeroizing<[u8; 32]>`).
- **Cifra autenticada (AEAD)**: **XChaCha20-Poly1305** (`chacha20poly1305` crate), nonce estendido aleatório de 24 bytes (`OsRng`).
- **Dados associados autenticados (AAD)**: amarrados ao cabeçalho canônico do manifesto:
  `"{formatVersion}|{schemaVersion}|{sourcePlatform}|{createdAtMs}|{payloadSha256}|{payloadBytes}"`.
  Qualquer adulteração no texto cifrado **ou** nesses campos do manifesto invalida imediatamente a tag Poly1305.
- **Limpeza de memória**: a chave derivada é mantida em `Zeroizing` e zerada ao sair do escopo. Senhas nunca são gravadas em disco nem em logs.

---

## 5. Modos de Aplicação e Resolução de Conflitos

Nenhum dado existente é sobrescrito sem **inspeção prévia (`inspect`)** e **confirmação explícita** (`confirmed: true` na API e checkbox obrigatório na interface).

| Modo | Comportamento | Snapshot `.pre-restore.bak` |
|------|---------------|-----------------------------|
| **`import`** | Adiciona apenas registros inexistentes; nunca modifica partidas, análises, repertórios ou cartões locais já presentes. | Não (não destrutivo) |
| **`merge`** *(recomendado)* | Preserva todos os registros locais, adiciona novos e resolve conflitos de forma determinística e idempotente. | Não (não destrutivo) |
| **`restore`** | Limpa as tabelas portáveis e restaura exatamente o conteúdo do backup dentro de uma única transação `BEGIN IMMEDIATE`, preservando `engine_path`. | **Sim** (automático antes da transação) |

### Matriz determinística de resolução de conflitos (modo `merge`)

| Entidade | Chave natural / deduplicação | Regra em caso de conflito |
|----------|------------------------------|---------------------------|
| **Perfis locais** | `LOWER(display_name)` | Reaproveita ID local e remapeia todas as FKs dependentes. |
| **Contas vinculadas** | `(platform, LOWER(username))` | Mantém maior `last_synced_at_ms` e maior `last_reconciled_at_ms`; preserva `auto_sync` ativo se qualquer lado estiver ativo. |
| **Partidas e PGNs** | `fingerprint` (SHA-256 canônico de 32 bytes) | PGN original nunca é adulterado; enriquece metadados faltantes (ex.: `eco`, `opening_name`, `profile_id`, `player_color`, `ownership = 'personal'` prevalece sobre `'reference'`). |
| **Origens e tombstones** | `(platform, external_id)` | União sem duplicatas (`INSERT OR IGNORE`). |
| **Análises Stockfish** | `game_id` remapeado | Ranking determinístico: 1) maior `coverage_pct` (> 0,1%), 2) maior profundidade `depth` do orçamento (impede regressão de análise desktop profunda para análise mobile mais rasa), 3) maior `total_nodes`, 4) maior `updated_at_ms`. |
| **Repertórios** | `(LOWER(name), color)` | Une nós e arestas; em conflito de comentários/marcações, preserva conteúdo não vazio ou o nó com maior `updated_at_ms`. |
| **Cartões FSRS-5** | `(repertoire_id, source_kind, pos_key, expected_move_uci)` | Mantém o estado com maior número de repetições (`reps`) ou revisão mais recente (`last_review_ms`). |
| **Histórico de revisões FSRS-5** | `(card_id, reviewed_at_ms, played_move_uci)` | União idempotente sem duplicar revisões já existentes. |
| **Exercícios da Academia** | `external_key` | Preserva progresso FSRS-5 mais avançado (`srs_reps` / `srs_last_review_ms`); tentativas são unidas sem duplicatas por `(exercise_id, attempted_at_ms, elapsed_ms)`. |
| **Treinador Adaptativo** | Perfil (`updated_at_ms`), planos (`generated_at_ms`), sessões (`date_ymd`, `logged_at_ms`) | Perfil mais recente vence; planos e sessões são unidos sem duplicação. |
| **Preferências portáveis** | Opt-in via checkbox `applyPreferences` | Tema e limites de análise ajustados ao teto seguro da plataforma de destino (ex.: Android limita threads ≤ 4 e hash ≤ 64 MB). `engine_path` **nunca** é alterado. |

---

## 6. Procedimento de Intercâmbio Windows ↔ Android e Recuperação

### Windows → Android
1. No Windows, abra **Configurações → Backup Portátil e Intercâmbio**.
2. (Recomendado) Marque **Criptografar backup com senha** e informe uma frase-senha forte.
3. Clique em **Exportar arquivo `.cfbackup`** e salve o arquivo.
4. Transfira o `.cfbackup` para o aparelho Android por cabo USB, compartilhamento local, cartão SD ou aplicativo de transferência de sua escolha.
5. No Android, abra **Configurações → Backup Portátil e Intercâmbio → Abrir `.cfbackup` (Android SAF)**.
6. Se criptografado, informe a senha e clique em **Descriptografar e inspecionar**.
7. Revise o selo **SHA-256 verificado**, os contadores e avisos, escolha **Mesclar** (ou **Restaurar completo**), marque a caixa de confirmação explícita e clique em **Confirmar**.

### Android → Windows
1. No Android, clique em **Exportar e compartilhar `.cfbackup`** e envie o arquivo via Share Sheet (USB/Drive/Nearby Share/arquivos locais) para o PC Windows.
2. No Windows, abra **Configurações → Backup Portátil e Intercâmbio → Selecionar `.cfbackup`**.
3. Inspecione a prévia, escolha **Mesclar** para incorporar revisões FSRS-5 e exercícios feitos no celular sem perder análises profundas feitas no Windows, confirme e aplique.

### Recuperação após falha ou interrupção
- Toda aplicação executa dentro de uma transação SQLite `BEGIN IMMEDIATE`. Se ocorrer erro de energia, fechamento inesperado ou falha antes do `COMMIT`, o SQLite reverte automaticamente a transação e o banco local permanece intacto.
- No modo **`restore`**, o snapshot consistente `<pasta_de_dados>/chessforge.sqlite3.pre-restore.bak` é criado **antes** da transação e só é removido após o `COMMIT` bem-sucedido. Caso a restauração seja interrompida, esse snapshot permanece em disco como cópia SQLite completa e íntegra para recuperação imediata.

---

## 7. Avaliação Arquitetural: Sincronização Futura Opcional (LAN e Nuvem E2EE *Opt-In*)

O formato `cf-backup-v1` foi projetado para suportar evoluções futuras **sem jamais quebrar o princípio local-first** nem introduzir servidor obrigatório:

### Opção A — Sincronização direta em rede local (LAN P2P) — *Próximo passo recomendado*
- **Mecanismo**: descoberta local via mDNS/DNS-SD + pareamento por código QR contendo chave efêmera (Noise XX / TLS com fingerprint fixado) + envio direto do pacote `cf-backup-v1` (ou delta por `updated_at_ms`) via HTTP/2 ou QUIC local sobre a mesma rede Wi-Fi.
- **Vantagens**: zero servidor externo, zero custo de infraestrutura, privacidade total, reaproveita 100% o motor de `inspect` + `merge` já implementado e testado.
- **Riscos e mitigações**: firewalls do Windows e isolamento de clientes Wi-Fi (*AP Isolation*); mitigado mantendo a transferência manual de `.cfbackup` sempre disponível como fallback universal.

### Opção B — Nuvem criptografada *opt-in* (Zero-Knowledge E2EE)
- **Mecanismo**: o usuário opcionalmente aponta uma pasta sincronizada existente (Syncthing, Nextcloud/WebDAV, Google Drive ou S3 compatível) onde o ChessForge grava envelopes `cf-backup-v1` **obrigatoriamente criptografados** (Argon2id + XChaCha20-Poly1305) antes de sair do dispositivo.
- **Vantagens**: o provedor de armazenamento enxerga apenas texto cifrado autenticado (zero conhecimento sobre partidas, repertórios ou hábitos de estudo); sem conta proprietária do ChessForge.
- **Riscos e mitigações**: conflitos simultâneos de edição offline entre dois dispositivos; resolvidos usando envelopes imutáveis por dispositivo (`device-<uuid>-<ts>.cfbackup`) + mesclagem determinística (`BackupMode::Merge`) e compactação periódica, evitando sobrescrever arquivos SQLite em pastas sincronizadas.

**Conclusão arquitetural**: a combinação **`.cfbackup` portátil (atual)** → **LAN P2P com QR Code (futuro)** → **armazenamento E2EE *opt-in* trazido pelo usuário (BYO-storage)** entrega sincronização contínua Windows ↔ Android com privacidade máxima e zero dependência obrigatória de backend central.
