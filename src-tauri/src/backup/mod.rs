pub mod crypto;
pub mod export;
pub mod schema;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use crate::{
    engine::validate_fen,
    persistence::{connect, db_error},
    AppResult,
};

use self::{
    crypto::{decrypt_payload, sha256_hex},
    export::snapshot_sqlite_to_file,
    schema::{
        BackupApplyReport, BackupEnvelope, BackupManifest, BackupMode, BackupPayload,
        BackupPreviewReport, BACKUP_FORMAT_VERSION, CURRENT_SCHEMA_VERSION, MIN_COMPATIBLE_SCHEMA,
    },
};

const MAX_BACKUP_BYTES: usize = 128 * 1024 * 1024; // Limite de segurança: 128 MiB

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyBackupOptions {
    pub mode: BackupMode,
    #[serde(default)]
    pub passphrase: Option<String>,
    #[serde(default)]
    pub apply_preferences: bool,
    #[serde(default)]
    pub confirmed: bool,
}

fn pre_restore_snapshot_path(db_path: &Path) -> PathBuf {
    let mut name = db_path.as_os_str().to_os_string();
    name.push(".pre-restore.bak");
    PathBuf::from(name)
}

/// Faz o parsing, descriptografia opcional, validação de SHA-256, compatibilidade de schema e
/// verificação de integridade enxadrística (FENs e fingerprints) do pacote `.cfbackup`.
pub fn parse_and_verify_envelope(
    raw_json: &str,
    passphrase: Option<&str>,
) -> AppResult<(BackupManifest, Option<BackupPayload>)> {
    if raw_json.len() > MAX_BACKUP_BYTES {
        return Err("Arquivo de backup excede o limite seguro de 128 MiB.".into());
    }
    if raw_json.trim().is_empty() {
        return Err("Arquivo de backup vazio ou incompleto.".into());
    }

    let envelope: BackupEnvelope = serde_json::from_str(raw_json)
        .map_err(|e| format!("Arquivo de backup inválido, truncado ou corrompido: {e}"))?;

    let manifest = &envelope.manifest;
    if manifest.format_version != BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Versão de formato de backup não suportada: '{}' (esperado '{}').",
            manifest.format_version, BACKUP_FORMAT_VERSION
        ));
    }
    if manifest.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(format!(
            "Este backup foi gerado por uma versão mais nova do ChessForge (schema v{}, atual v{}). Atualize o aplicativo antes de importar.",
            manifest.schema_version, CURRENT_SCHEMA_VERSION
        ));
    }
    if manifest.schema_version < MIN_COMPATIBLE_SCHEMA {
        return Err(format!(
            "Schema v{} anterior ao mínimo compatível (v{}).",
            manifest.schema_version, MIN_COMPATIBLE_SCHEMA
        ));
    }

    if manifest.encrypted {
        let pass_clean = passphrase.map(str::trim).filter(|s| !s.is_empty());
        let Some(pwd) = pass_clean else {
            return Ok((envelope.manifest, None));
        };
        let ct = envelope.ciphertext_b64.as_deref().ok_or_else(|| {
            "Backup marcado como criptografado, mas sem conteúdo cifrado.".to_owned()
        })?;
        let salt = manifest
            .salt_b64
            .as_deref()
            .ok_or_else(|| "Salt criptográfico ausente no manifesto.".to_owned())?;
        let nonce = manifest
            .nonce_b64
            .as_deref()
            .ok_or_else(|| "Nonce criptográfico ausente no manifesto.".to_owned())?;
        let aad = manifest.canonical_aad();
        let decrypted = decrypt_payload(ct, pwd, salt, nonce, &aad)?;
        let actual_sha = sha256_hex(&decrypted);
        if actual_sha != manifest.payload_sha256 {
            return Err(
                "Falha de integridade: checksum SHA-256 divergente após descriptografia.".into(),
            );
        }
        let payload: BackupPayload = serde_json::from_slice(&decrypted)
            .map_err(|e| format!("Conteúdo descriptografado corrompido: {e}"))?;
        validate_payload_contents(&payload)?;
        return Ok((envelope.manifest, Some(payload)));
    }

    let payload = envelope
        .payload
        .ok_or_else(|| "Backup incompleto: campo 'payload' ausente.".to_owned())?;
    let canonical_bytes = serde_json::to_vec(&payload)
        .map_err(|e| format!("Falha ao verificar checksum do payload: {e}"))?;
    let actual_sha = sha256_hex(&canonical_bytes);
    if actual_sha != manifest.payload_sha256 {
        return Err(
            "Falha de integridade: checksum SHA-256 do backup não confere (arquivo corrompido ou modificado)."
                .into(),
        );
    }
    validate_payload_contents(&payload)?;
    Ok((envelope.manifest, Some(payload)))
}

fn validate_payload_contents(payload: &BackupPayload) -> AppResult<()> {
    for g in &payload.games {
        let fp = B64
            .decode(g.fingerprint_b64.trim())
            .map_err(|_| format!("Fingerprint inválido na partida #{}.", g.id))?;
        if fp.len() != 32 {
            return Err(format!(
                "Fingerprint corrompido na partida #{} (esperados 32 bytes).",
                g.id
            ));
        }
        if g.ply_count <= 0 || g.pgn.trim().is_empty() {
            return Err(format!(
                "Partida #{} com PGN ou contagem de lances inválida.",
                g.id
            ));
        }
        validate_fen(&g.initial_fen)
            .map_err(|_| format!("FEN inicial inválida na partida #{}.", g.id))?;
    }
    for r in &payload.repertoires {
        validate_fen(&r.root_fen)
            .map_err(|_| format!("FEN raiz inválida no repertório '{}'.", r.name))?;
    }
    for ex in &payload.academy_exercises {
        validate_fen(&ex.prompt_fen)
            .map_err(|_| format!("FEN inválida no exercício '{}'.", ex.external_key))?;
    }
    Ok(())
}

/// Inspeciona um arquivo `.cfbackup` (dry-run sem alterar o banco local), verificando checksum,
/// compatibilidade de versão e quantificando adições e conflitos antes da confirmação do usuário.
pub fn inspect_backup_json(
    db_path: &Path,
    raw_json: &str,
    passphrase: Option<&str>,
) -> AppResult<BackupPreviewReport> {
    let (manifest, maybe_payload) = parse_and_verify_envelope(raw_json, passphrase)?;
    let conn = connect(db_path)?;

    let existing_local_games: usize = conn
        .query_row("SELECT COUNT(*) FROM games", [], |r| {
            Ok(r.get::<_, i64>(0)? as usize)
        })
        .map_err(db_error)?;

    let Some(payload) = maybe_payload else {
        return Ok(BackupPreviewReport {
            manifest,
            checksum_verified: false,
            schema_compatible: true,
            requires_passphrase: true,
            requires_confirmation: true,
            new_games: 0,
            duplicate_games: 0,
            new_repertoires: 0,
            overlapping_repertoires: 0,
            new_exercises: 0,
            overlapping_exercises: 0,
            existing_local_games,
            warnings: vec![
                "Backup criptografado com Argon2id + XChaCha20-Poly1305. Informe a senha para validar e visualizar o conteúdo.".into(),
            ],
        });
    };

    let existing_fps: HashSet<Vec<u8>> = {
        let mut st = conn
            .prepare("SELECT fingerprint FROM games")
            .map_err(db_error)?;
        let iter = st
            .query_map([], |r| r.get::<_, Vec<u8>>(0))
            .map_err(db_error)?;
        iter.collect::<Result<HashSet<_>, _>>().map_err(db_error)?
    };
    let mut new_games = 0usize;
    let mut duplicate_games = 0usize;
    for g in &payload.games {
        if let Ok(fp) = B64.decode(g.fingerprint_b64.trim()) {
            if existing_fps.contains(&fp) {
                duplicate_games += 1;
            } else {
                new_games += 1;
            }
        }
    }

    let existing_reps: HashSet<(String, String)> = {
        let mut st = conn
            .prepare("SELECT LOWER(name), color FROM repertoires")
            .map_err(db_error)?;
        let iter = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(db_error)?;
        iter.collect::<Result<HashSet<_>, _>>().map_err(db_error)?
    };
    let mut new_repertoires = 0usize;
    let mut overlapping_repertoires = 0usize;
    for r in &payload.repertoires {
        if existing_reps.contains(&(r.name.to_lowercase(), r.color.clone())) {
            overlapping_repertoires += 1;
        } else {
            new_repertoires += 1;
        }
    }

    let existing_exs: HashSet<String> = {
        let mut st = conn
            .prepare("SELECT external_key FROM academy_exercises")
            .map_err(db_error)?;
        let iter = st
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db_error)?;
        iter.collect::<Result<HashSet<_>, _>>().map_err(db_error)?
    };
    let mut new_exercises = 0usize;
    let mut overlapping_exercises = 0usize;
    for ex in &payload.academy_exercises {
        if existing_exs.contains(&ex.external_key) {
            overlapping_exercises += 1;
        } else {
            new_exercises += 1;
        }
    }

    let mut warnings = Vec::new();
    if manifest.schema_version < CURRENT_SCHEMA_VERSION {
        warnings.push(format!(
            "Backup proveniente de schema mais antigo (v{} → atual v{}): módulos adicionados posteriormente permanecerão vazios ou intactos.",
            manifest.schema_version, CURRENT_SCHEMA_VERSION
        ));
    }
    if existing_local_games > 0 {
        warnings.push(format!(
            "Este dispositivo já possui {existing_local_games} partida(s). O modo 'Restaurar' substituirá os dados locais após snapshot automático de segurança; 'Mesclar' e 'Importar' preservam os registros locais."
        ));
    }
    warnings.push(
        "O caminho local da engine Stockfish e credenciais nunca são sobrescritos por backups portáveis."
            .into(),
    );

    Ok(BackupPreviewReport {
        manifest,
        checksum_verified: true,
        schema_compatible: true,
        requires_passphrase: false,
        requires_confirmation: true,
        new_games,
        duplicate_games,
        new_repertoires,
        overlapping_repertoires,
        new_exercises,
        overlapping_exercises,
        existing_local_games,
        warnings,
    })
}

pub fn inspect_backup_file(
    db_path: &Path,
    file_path: &Path,
    passphrase: Option<&str>,
) -> AppResult<BackupPreviewReport> {
    let raw = read_backup_file_bounded(file_path)?;
    inspect_backup_json(db_path, &raw, passphrase)
}

fn read_backup_file_bounded(file_path: &Path) -> AppResult<String> {
    let meta = fs::metadata(file_path)
        .map_err(|e| format!("Não foi possível acessar o arquivo de backup: {e}"))?;
    if meta.len() as usize > MAX_BACKUP_BYTES {
        return Err("Arquivo de backup excede o limite seguro de 128 MiB.".into());
    }
    fs::read_to_string(file_path).map_err(|e| {
        format!(
            "Não foi possível ler o arquivo de backup (UTF-8 inválido ou permissão negada): {e}"
        )
    })
}

/// Aplica um pacote `.cfbackup` no banco local no modo escolhido (`import`, `merge` ou `restore`),
/// exigindo confirmação explícita e garantindo atomicidade via transação SQLite + snapshot de segurança.
pub fn apply_backup_json(
    db_path: &Path,
    raw_json: &str,
    options: ApplyBackupOptions,
) -> AppResult<BackupApplyReport> {
    apply_backup_internal(db_path, raw_json, options, false)
}

pub fn apply_backup_file(
    db_path: &Path,
    file_path: &Path,
    options: ApplyBackupOptions,
) -> AppResult<BackupApplyReport> {
    let raw = read_backup_file_bounded(file_path)?;
    apply_backup_internal(db_path, &raw, options, false)
}

/// Ponto interno com suporte a simulação controlada de interrupção mid-restore (para testes de recuperação).
pub fn apply_backup_internal(
    db_path: &Path,
    raw_json: &str,
    options: ApplyBackupOptions,
    fail_before_commit_for_test: bool,
) -> AppResult<BackupApplyReport> {
    if !options.confirmed {
        return Err(
            "Confirmação explícita obrigatória antes de importar, mesclar ou restaurar o backup."
                .into(),
        );
    }

    let (_manifest, maybe_payload) =
        parse_and_verify_envelope(raw_json, options.passphrase.as_deref())?;
    let payload = maybe_payload.ok_or_else(|| {
        "Backup criptografado: informe a senha correta antes de aplicar.".to_owned()
    })?;

    // Em modo `Restore`, grava primeiro um snapshot consistente pré-restauração via API Online Backup!
    let mut safety_snapshot_created = false;
    let safety_path = pre_restore_snapshot_path(db_path);
    if options.mode == BackupMode::Restore {
        snapshot_sqlite_to_file(db_path, &safety_path)?;
        safety_snapshot_created = true;
    }

    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let mut report = BackupApplyReport {
        mode: options.mode,
        profiles_added: 0,
        accounts_added: 0,
        games_added: 0,
        games_skipped_duplicate: 0,
        games_merged: 0,
        analyses_applied: 0,
        repertoires_applied: 0,
        srs_cards_applied: 0,
        srs_logs_added: 0,
        exercises_applied: 0,
        attempts_added: 0,
        coach_items_applied: 0,
        conflicts_resolved: 0,
        preferences_applied: false,
        engine_path_preserved: true,
        safety_snapshot_created,
    };

    if options.mode == BackupMode::Restore {
        clear_portable_tables(&tx)?;
    }

    // Mapas de remapeamento de IDs externos (do backup) -> IDs locais no banco destino.
    let mut profile_map: HashMap<i64, i64> = HashMap::new();
    let mut account_map: HashMap<i64, i64> = HashMap::new();
    let mut game_map: HashMap<i64, i64> = HashMap::new();
    let mut analysis_map: HashMap<i64, i64> = HashMap::new();
    let mut repertoire_map: HashMap<i64, i64> = HashMap::new();
    let mut srs_card_map: HashMap<i64, i64> = HashMap::new();
    let mut exercise_map: HashMap<i64, i64> = HashMap::new();
    let mut plan_map: HashMap<i64, i64> = HashMap::new();

    // 1. Perfis locais
    for p in &payload.profiles {
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM player_profiles WHERE LOWER(display_name) = LOWER(?1) LIMIT 1",
                params![p.display_name],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(local_id) = existing {
            profile_map.insert(p.id, local_id);
        } else {
            tx.execute(
                "INSERT INTO player_profiles (display_name, is_primary, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    p.display_name,
                    i64::from(p.is_primary),
                    p.created_at,
                    p.updated_at
                ],
            )
            .map_err(db_error)?;
            profile_map.insert(p.id, tx.last_insert_rowid());
            report.profiles_added += 1;
        }
    }

    // 2. Contas públicas vinculadas
    for a in &payload.accounts {
        let Some(&local_profile_id) = profile_map.get(&a.profile_id) else {
            continue;
        };
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM player_accounts WHERE platform = ?1 AND username = ?2",
                params![a.platform, a.username],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(local_id) = existing {
            account_map.insert(a.id, local_id);
            if options.mode == BackupMode::Merge {
                tx.execute(
                    "UPDATE player_accounts
                     SET last_synced_at_ms = MAX(COALESCE(last_synced_at_ms, 0), COALESCE(?1, 0))
                     WHERE id = ?2",
                    params![a.last_synced_at_ms, local_id],
                )
                .map_err(db_error)?;
            }
        } else {
            tx.execute(
                "INSERT INTO player_accounts (
                    profile_id, platform, username, display_username, auto_sync,
                    last_synced_at_ms, last_reconciled_at_ms, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    local_profile_id,
                    a.platform,
                    a.username,
                    a.display_username,
                    i64::from(a.auto_sync),
                    a.last_synced_at_ms,
                    a.last_reconciled_at_ms,
                    a.created_at,
                ],
            )
            .map_err(db_error)?;
            account_map.insert(a.id, tx.last_insert_rowid());
            report.accounts_added += 1;
        }
    }

    // 3. Tombstones de exclusão (inseridos antes das partidas para respeitar exclusões em Import/Merge)
    let mut local_tombstones: HashSet<(String, String)> = {
        let mut st = tx
            .prepare("SELECT platform, external_id FROM deleted_game_sources")
            .map_err(db_error)?;
        let iter = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(db_error)?;
        iter.collect::<Result<HashSet<_>, _>>().map_err(db_error)?
    };
    for t in &payload.tombstones {
        tx.execute(
            "INSERT OR IGNORE INTO deleted_game_sources (
                platform, external_id, deleted_at, white, black, played_on, source_url, pgn
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                t.platform,
                t.external_id,
                t.deleted_at,
                t.white,
                t.black,
                t.played_on,
                t.source_url,
                t.pgn
            ],
        )
        .map_err(db_error)?;
        local_tombstones.insert((t.platform.clone(), t.external_id.clone()));
    }

    // Mapeia origens do backup por game_id para checar tombstones antes de importar partida deletada
    let mut sources_by_game: HashMap<i64, Vec<&schema::BackupGameSource>> = HashMap::new();
    for s in &payload.game_sources {
        sources_by_game.entry(s.game_id).or_default().push(s);
    }

    // 4. Partidas (deduplicação por fingerprint + respeito a tombstones + preservação de PGN original)
    for g in &payload.games {
        let fp = B64
            .decode(g.fingerprint_b64.trim())
            .map_err(|_| "Fingerprint corrompido.".to_owned())?;
        let mapped_profile = g.profile_id.and_then(|pid| profile_map.get(&pid).copied());

        // Se está em tombstone local e não é Restore, não ressuscita a partida deletada!
        if options.mode != BackupMode::Restore {
            let tombstoned = sources_by_game.get(&g.id).is_some_and(|srcs| {
                srcs.iter().any(|s| {
                    local_tombstones.contains(&(s.platform.clone(), s.external_id.clone()))
                })
            });
            if tombstoned {
                report.games_skipped_duplicate += 1;
                continue;
            }
        }

        let existing: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT id, ownership, opening_name FROM games WHERE fingerprint = ?1",
                params![fp],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_error)?;

        if let Some((local_id, cur_ownership, cur_opening)) = existing {
            game_map.insert(g.id, local_id);
            if options.mode == BackupMode::Merge {
                // Mesclagem segura: nunca altera `pgn` original; enriquece metadados ausentes ou promove `personal`.
                let next_ownership = if cur_ownership == "personal" || g.ownership == "personal" {
                    "personal"
                } else {
                    cur_ownership.as_str()
                };
                let next_opening = if cur_opening.is_empty() && !g.opening_name.is_empty() {
                    g.opening_name.as_str()
                } else {
                    cur_opening.as_str()
                };
                tx.execute(
                    "UPDATE games
                     SET ownership = ?1,
                         profile_id = COALESCE(profile_id, ?2),
                         player_color = COALESCE(player_color, ?3),
                         opening_name = ?4,
                         eco = CASE WHEN eco = '' THEN ?5 ELSE eco END
                     WHERE id = ?6",
                    params![
                        next_ownership,
                        mapped_profile,
                        g.player_color,
                        next_opening,
                        g.eco,
                        local_id,
                    ],
                )
                .map_err(db_error)?;
                report.games_merged += 1;
                report.conflicts_resolved += 1;
            } else {
                report.games_skipped_duplicate += 1;
            }
        } else {
            tx.execute(
                "INSERT INTO games (
                    fingerprint, white, black, event, site, played_on, round, result,
                    search_text, search_folded, initial_fen, ply_count, pgn, imported_at,
                    eco, white_elo, black_elo, time_control, ownership, profile_id, player_color,
                    played_at_ms, ended_at_ms, raw_modality, normalized_modality, modality_method,
                    time_control_raw, time_control_normalized, initial_time_sec, increment_sec,
                    time_control_origin, termination, opening_name, rated, source_url,
                    has_clocks, clocks_json, analysis_status
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                    ?9, ?10, ?11, ?12, ?13, ?14,
                    ?15, ?16, ?17, ?18, ?19, ?20, ?21,
                    ?22, ?23, ?24, ?25, ?26,
                    ?27, ?28, ?29, ?30,
                    ?31, ?32, ?33, ?34, ?35,
                    ?36, ?37, ?38
                 )",
                params![
                    fp,
                    g.white,
                    g.black,
                    g.event,
                    g.site,
                    g.played_on,
                    g.round,
                    g.result,
                    g.search_text,
                    g.search_folded,
                    g.initial_fen,
                    g.ply_count,
                    g.pgn,
                    g.imported_at,
                    g.eco,
                    g.white_elo,
                    g.black_elo,
                    g.time_control,
                    g.ownership,
                    mapped_profile,
                    g.player_color,
                    g.played_at_ms,
                    g.ended_at_ms,
                    g.raw_modality,
                    g.normalized_modality,
                    g.modality_method,
                    g.time_control_raw,
                    g.time_control_normalized,
                    g.initial_time_sec,
                    g.increment_sec,
                    g.time_control_origin,
                    g.termination,
                    g.opening_name,
                    g.rated,
                    g.source_url,
                    i64::from(g.has_clocks),
                    g.clocks_json,
                    g.analysis_status,
                ],
            )
            .map_err(db_error)?;
            game_map.insert(g.id, tx.last_insert_rowid());
            report.games_added += 1;
        }
    }

    // 5. Origens das partidas (`game_sources`)
    for s in &payload.game_sources {
        let Some(&local_game_id) = game_map.get(&s.game_id) else {
            continue;
        };
        let local_acc = s.account_id.and_then(|aid| account_map.get(&aid).copied());
        tx.execute(
            "INSERT OR IGNORE INTO game_sources (
                platform, external_id, game_id, account_id, played_at_ms, white_rating,
                black_rating, modality, time_control, rated, eco, source_url, started_at_ms,
                ended_at_ms, player_color, normalized_modality, modality_method,
                time_control_normalized, initial_time_sec, increment_sec, termination,
                opening_name, has_clocks, clocks_json
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17,
                ?18, ?19, ?20, ?21,
                ?22, ?23, ?24
             )",
            params![
                s.platform,
                s.external_id,
                local_game_id,
                local_acc,
                s.played_at_ms,
                s.white_rating,
                s.black_rating,
                s.modality,
                s.time_control,
                s.rated,
                s.eco,
                s.source_url,
                s.started_at_ms,
                s.ended_at_ms,
                s.player_color,
                s.normalized_modality,
                s.modality_method,
                s.time_control_normalized,
                s.initial_time_sec,
                s.increment_sec,
                s.termination,
                s.opening_name,
                i64::from(s.has_clocks),
                s.clocks_json,
            ],
        )
        .map_err(db_error)?;
    }

    // 6. Análises lance a lance (em conflito no modo Merge, preserva a análise mais completa/profunda;
    //    nunca regride uma análise profunda de desktop para uma análise mobile mais rasa!)
    fn extract_budget_depth(budget_json: &str) -> u64 {
        serde_json::from_str::<serde_json::Value>(budget_json)
            .ok()
            .and_then(|v| v.get("depth").and_then(|d| d.as_u64()))
            .unwrap_or(0)
    }

    for a in &payload.analyses {
        let Some(&local_game_id) = game_map.get(&a.game_id) else {
            continue;
        };
        let existing: Option<(i64, f64, String, i64, i64)> = tx
            .query_row(
                "SELECT id, coverage_pct, budget_json, total_nodes, updated_at_ms
                 FROM game_analyses WHERE game_id = ?1",
                params![local_game_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(db_error)?;

        if let Some((local_aid, cur_cov, cur_budget, cur_nodes, cur_upd)) = existing {
            let cur_depth = extract_budget_depth(&cur_budget);
            let inc_depth = extract_budget_depth(&a.budget_json);
            let same_cov = (a.coverage_pct - cur_cov).abs() <= 0.1;
            let incoming_better = options.mode == BackupMode::Merge
                && (a.coverage_pct > cur_cov + 0.1
                    || (same_cov && inc_depth > cur_depth)
                    || (same_cov && inc_depth == cur_depth && a.total_nodes > cur_nodes)
                    || (same_cov
                        && inc_depth == cur_depth
                        && a.total_nodes == cur_nodes
                        && a.updated_at_ms > cur_upd));
            if !incoming_better {
                continue;
            }
            tx.execute(
                "DELETE FROM game_analyses WHERE id = ?1",
                params![local_aid],
            )
            .map_err(db_error)?;
            report.conflicts_resolved += 1;
        }

        tx.execute(
            "INSERT INTO game_analyses (
                game_id, engine_name, nnue_network, algo_version, profile_name,
                options_json, budget_json, status, total_plies, evaluated_plies,
                coverage_pct, low_confidence_plies, white_accuracy, black_accuracy,
                white_acpl, black_acpl, white_acpl_samples, black_acpl_samples,
                white_counts_json, black_counts_json, critical_plies_json, elapsed_ms,
                total_nodes, cache_hits, error_message, created_at_ms, updated_at_ms
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5,
                ?6, ?7, ?8, ?9, ?10,
                ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18,
                ?19, ?20, ?21, ?22,
                ?23, ?24, ?25, ?26, ?27
             )",
            params![
                local_game_id,
                a.engine_name,
                a.nnue_network,
                a.algo_version,
                a.profile_name,
                a.options_json,
                a.budget_json,
                a.status,
                a.total_plies,
                a.evaluated_plies,
                a.coverage_pct,
                a.low_confidence_plies,
                a.white_accuracy,
                a.black_accuracy,
                a.white_acpl,
                a.black_acpl,
                a.white_acpl_samples,
                a.black_acpl_samples,
                a.white_counts_json,
                a.black_counts_json,
                a.critical_plies_json,
                a.elapsed_ms,
                a.total_nodes,
                a.cache_hits,
                a.error_message,
                a.created_at_ms,
                a.updated_at_ms,
            ],
        )
        .map_err(db_error)?;
        let new_aid = tx.last_insert_rowid();
        analysis_map.insert(a.id, new_aid);
        if a.status == "completed" {
            tx.execute(
                "UPDATE games SET analysis_status = 'analyzed' WHERE id = ?1",
                params![local_game_id],
            )
            .map_err(db_error)?;
        }
        report.analyses_applied += 1;
    }

    for m in &payload.move_analyses {
        let Some(&local_aid) = analysis_map.get(&m.analysis_id) else {
            continue;
        };
        tx.execute(
            "INSERT OR REPLACE INTO game_move_analyses (
                analysis_id, ply, side, move_uci, move_san, fen_before, fen_after,
                eval_before_json, eval_after_json, depth_before, depth_after,
                win_pct_before, win_pct_after, win_pct_loss, wdl_expected_before,
                wdl_expected_after, cpl, accuracy, classification, best_move_uci,
                alternatives_json, reason, is_critical, low_confidence, budget_comparable,
                clock_sec, time_spent_sec
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                ?8, ?9, ?10, ?11,
                ?12, ?13, ?14, ?15,
                ?16, ?17, ?18, ?19, ?20,
                ?21, ?22, ?23, ?24, ?25,
                ?26, ?27
             )",
            params![
                local_aid,
                m.ply,
                m.side,
                m.move_uci,
                m.move_san,
                m.fen_before,
                m.fen_after,
                m.eval_before_json,
                m.eval_after_json,
                m.depth_before,
                m.depth_after,
                m.win_pct_before,
                m.win_pct_after,
                m.win_pct_loss,
                m.wdl_expected_before,
                m.wdl_expected_after,
                m.cpl,
                m.accuracy,
                m.classification,
                m.best_move_uci,
                m.alternatives_json,
                m.reason,
                i64::from(m.is_critical),
                i64::from(m.low_confidence),
                i64::from(m.budget_comparable),
                m.clock_sec,
                m.time_spent_sec,
            ],
        )
        .map_err(db_error)?;
    }

    for idx in &payload.intelligence_index {
        let (Some(&local_aid), Some(&local_gid)) = (
            analysis_map.get(&idx.analysis_id),
            game_map.get(&idx.game_id),
        ) else {
            continue;
        };
        tx.execute(
            "INSERT OR REPLACE INTO game_intelligence_index (
                analysis_id, game_id, intel_version, white_reached_winning,
                black_reached_winning, white_reached_inferior, black_reached_inferior,
                opportunities_json, indexed_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                local_aid,
                local_gid,
                idx.intel_version,
                i64::from(idx.white_reached_winning),
                i64::from(idx.black_reached_winning),
                i64::from(idx.white_reached_inferior),
                i64::from(idx.black_reached_inferior),
                idx.opportunities_json,
                idx.indexed_at_ms,
            ],
        )
        .map_err(db_error)?;
    }

    for tag in &payload.diagnostic_tags {
        let (Some(&local_aid), Some(&local_gid)) = (
            analysis_map.get(&tag.analysis_id),
            game_map.get(&tag.game_id),
        ) else {
            continue;
        };
        tx.execute(
            "INSERT OR IGNORE INTO move_diagnostic_tags (
                analysis_id, game_id, ply, side, phase, pattern, confidence,
                win_pct_loss, cpl, evidence, under_time_pressure, intel_version
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                local_aid,
                local_gid,
                tag.ply,
                tag.side,
                tag.phase,
                tag.pattern,
                tag.confidence,
                tag.win_pct_loss,
                tag.cpl,
                tag.evidence,
                i64::from(tag.under_time_pressure),
                tag.intel_version,
            ],
        )
        .map_err(db_error)?;
    }

    // 7. Repertórios, nós, arestas e partidas de referência (mesclando por pos_key sem duplicar subárvores!)
    for rep in &payload.repertoires {
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM repertoires WHERE LOWER(name) = LOWER(?1) AND color = ?2 LIMIT 1",
                params![rep.name, rep.color],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(local_rid) = existing {
            repertoire_map.insert(rep.id, local_rid);
            if options.mode == BackupMode::Merge {
                report.repertoires_applied += 1;
                report.conflicts_resolved += 1;
            }
        } else {
            tx.execute(
                "INSERT INTO repertoires (name, color, modality_scope, description, root_fen, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    rep.name,
                    rep.color,
                    if matches!(rep.modality_scope.as_str(), "all" | "blitz" | "rapid" | "classical") {
                        rep.modality_scope.as_str()
                    } else {
                        "all"
                    },
                    rep.description,
                    rep.root_fen,
                    rep.created_at_ms,
                    rep.updated_at_ms
                ],
            )
            .map_err(db_error)?;
            repertoire_map.insert(rep.id, tx.last_insert_rowid());
            report.repertoires_applied += 1;
        }
    }

    for n in &payload.repertoire_nodes {
        let Some(&local_rid) = repertoire_map.get(&n.repertoire_id) else {
            continue;
        };
        if options.mode == BackupMode::Merge {
            tx.execute(
                "INSERT INTO repertoire_nodes (repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(repertoire_id, pos_key) DO UPDATE SET
                    comment = CASE WHEN excluded.comment != '' AND excluded.updated_at_ms >= repertoire_nodes.updated_at_ms THEN excluded.comment ELSE repertoire_nodes.comment END,
                    markings_json = CASE WHEN excluded.markings_json != '[]' AND excluded.updated_at_ms >= repertoire_nodes.updated_at_ms THEN excluded.markings_json ELSE repertoire_nodes.markings_json END,
                    updated_at_ms = MAX(repertoire_nodes.updated_at_ms, excluded.updated_at_ms)",
                params![local_rid, n.pos_key, n.fen, n.comment, n.markings_json, n.eco, n.opening_name, n.updated_at_ms],
            )
            .map_err(db_error)?;
        } else {
            tx.execute(
                "INSERT OR IGNORE INTO repertoire_nodes (repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![local_rid, n.pos_key, n.fen, n.comment, n.markings_json, n.eco, n.opening_name, n.updated_at_ms],
            )
            .map_err(db_error)?;
        }
    }

    for e in &payload.repertoire_edges {
        let Some(&local_rid) = repertoire_map.get(&e.repertoire_id) else {
            continue;
        };
        tx.execute(
            "INSERT OR IGNORE INTO repertoire_edges (
                repertoire_id, parent_pos_key, move_uci, move_san, child_pos_key,
                is_mainline, is_preferred, priority_order, comment, nag, created_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                local_rid,
                e.parent_pos_key,
                e.move_uci,
                e.move_san,
                e.child_pos_key,
                i64::from(e.is_mainline),
                i64::from(e.is_preferred),
                e.priority_order,
                e.comment,
                e.nag,
                e.created_at_ms,
            ],
        )
        .map_err(db_error)?;
    }

    for rf in &payload.repertoire_references {
        let (Some(&local_rid), Some(&local_gid)) = (
            repertoire_map.get(&rf.repertoire_id),
            game_map.get(&rf.game_id),
        ) else {
            continue;
        };
        tx.execute(
            "INSERT OR IGNORE INTO repertoire_reference_games (repertoire_id, pos_key, game_id, note, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![local_rid, rf.pos_key, local_gid, rf.note, rf.created_at_ms],
        )
        .map_err(db_error)?;
    }

    // 8. Cartões SRS FSRS-5 e logs de revisão (em Merge, preserva estado com mais revisões ou revisão mais recente!)
    for c in &payload.srs_cards {
        let local_rid = c
            .repertoire_id
            .and_then(|rid| repertoire_map.get(&rid).copied());
        let local_gid = c.source_game_id.and_then(|gid| game_map.get(&gid).copied());

        let existing: Option<(i64, i64, Option<i64>)> = if let Some(rid) = local_rid {
            tx.query_row(
                "SELECT id, reps, last_review_ms FROM srs_cards
                 WHERE source_kind = ?1 AND repertoire_id = ?2 AND pos_key = ?3 AND color = ?4",
                params![c.source_kind, rid, c.pos_key, c.color],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_error)?
        } else {
            tx.query_row(
                "SELECT id, reps, last_review_ms FROM srs_cards
                 WHERE source_kind = ?1 AND repertoire_id IS NULL AND pos_key = ?2 AND color = ?3",
                params![c.source_kind, c.pos_key, c.color],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_error)?
        };

        if let Some((local_cid, cur_reps, cur_last)) = existing {
            srs_card_map.insert(c.id, local_cid);
            if options.mode == BackupMode::Merge
                && (c.reps > cur_reps
                    || (c.reps == cur_reps
                        && c.last_review_ms.unwrap_or(0) > cur_last.unwrap_or(0)))
            {
                tx.execute(
                    "UPDATE srs_cards
                     SET state = ?1, stability = ?2, difficulty = ?3, elapsed_days = ?4,
                         scheduled_days = ?5, reps = ?6, lapses = ?7, last_review_ms = ?8,
                         due_ms = ?9, updated_at_ms = ?10
                     WHERE id = ?11",
                    params![
                        c.state,
                        c.stability,
                        c.difficulty,
                        c.elapsed_days,
                        c.scheduled_days,
                        c.reps,
                        c.lapses,
                        c.last_review_ms,
                        c.due_ms,
                        c.updated_at_ms,
                        local_cid,
                    ],
                )
                .map_err(db_error)?;
                report.srs_cards_applied += 1;
                report.conflicts_resolved += 1;
            }
        } else {
            tx.execute(
                "INSERT INTO srs_cards (
                    repertoire_id, pos_key, fen, color, expected_moves_json, explanation,
                    source_kind, source_game_id, source_ply, eco, opening_name, algo_version,
                    state, stability, difficulty, elapsed_days, scheduled_days, reps, lapses,
                    last_review_ms, due_ms, created_at_ms, updated_at_ms
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8, ?9, ?10, ?11, ?12,
                    ?13, ?14, ?15, ?16, ?17, ?18, ?19,
                    ?20, ?21, ?22, ?23
                 )",
                params![
                    local_rid,
                    c.pos_key,
                    c.fen,
                    c.color,
                    c.expected_moves_json,
                    c.explanation,
                    c.source_kind,
                    local_gid,
                    c.source_ply,
                    c.eco,
                    c.opening_name,
                    c.algo_version,
                    c.state,
                    c.stability,
                    c.difficulty,
                    c.elapsed_days,
                    c.scheduled_days,
                    c.reps,
                    c.lapses,
                    c.last_review_ms,
                    c.due_ms,
                    c.created_at_ms,
                    c.updated_at_ms,
                ],
            )
            .map_err(db_error)?;
            srs_card_map.insert(c.id, tx.last_insert_rowid());
            report.srs_cards_applied += 1;
        }
    }

    for log in &payload.srs_review_logs {
        let Some(&local_cid) = srs_card_map.get(&log.card_id) else {
            continue;
        };
        let dup: Option<i64> = tx
            .query_row(
                "SELECT id FROM srs_review_logs WHERE card_id = ?1 AND reviewed_at_ms = ?2 AND played_move_uci = ?3 LIMIT 1",
                params![local_cid, log.reviewed_at_ms, log.played_move_uci],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if dup.is_some() {
            continue;
        }
        tx.execute(
            "INSERT INTO srs_review_logs (
                card_id, rating, played_move_uci, correct, response_time_ms,
                state_before, stability_before, difficulty_before, stability_after,
                difficulty_after, scheduled_days, algo_version, reviewed_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                local_cid,
                log.rating,
                log.played_move_uci,
                i64::from(log.correct),
                log.response_time_ms,
                log.state_before,
                log.stability_before,
                log.difficulty_before,
                log.stability_after,
                log.difficulty_after,
                log.scheduled_days,
                log.algo_version,
                log.reviewed_at_ms,
            ],
        )
        .map_err(db_error)?;
        report.srs_logs_added += 1;
    }

    // 9. Exercícios da Academy e tentativas (mesclando progresso FSRS-5 mais avançado!)
    for ex in &payload.academy_exercises {
        let local_gid = ex
            .source_game_id
            .and_then(|gid| game_map.get(&gid).copied());
        let existing: Option<(i64, i64, Option<i64>)> = tx
            .query_row(
                "SELECT id, srs_reps, srs_last_review_ms FROM academy_exercises WHERE external_key = ?1",
                params![ex.external_key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_error)?;
        if let Some((local_eid, cur_reps, cur_last)) = existing {
            exercise_map.insert(ex.id, local_eid);
            if options.mode == BackupMode::Merge
                && (ex.srs_reps > cur_reps
                    || (ex.srs_reps == cur_reps
                        && ex.srs_last_review_ms.unwrap_or(0) > cur_last.unwrap_or(0)))
            {
                tx.execute(
                    "UPDATE academy_exercises
                     SET srs_state = ?1, srs_stability = ?2, srs_difficulty = ?3,
                         srs_reps = ?4, srs_lapses = ?5, srs_due_at_ms = ?6,
                         srs_last_review_ms = ?7, srs_scheduled_days = ?8
                     WHERE id = ?9",
                    params![
                        ex.srs_state,
                        ex.srs_stability,
                        ex.srs_difficulty,
                        ex.srs_reps,
                        ex.srs_lapses,
                        ex.srs_due_at_ms,
                        ex.srs_last_review_ms,
                        ex.srs_scheduled_days,
                        local_eid,
                    ],
                )
                .map_err(db_error)?;
                report.exercises_applied += 1;
                report.conflicts_resolved += 1;
            }
        } else {
            tx.execute(
                "INSERT INTO academy_exercises (
                    external_key, source_kind, source_attribution, source_license, source_url,
                    source_game_id, source_ply, title, prompt_fen, setup_fen, setup_move_uci,
                    setup_move_san, pos_key, player_color, solution_uci_json, solution_san_json,
                    equivalent_first_moves_json, category, phase, themes_json, error_pattern,
                    endgame_type, opening_eco, opening_tags, difficulty_rating, popularity,
                    pedagogical_score, priority_score, objective, explanation, hint_text,
                    created_at_ms, srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
                    srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, srs_algo_version
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15, ?16,
                    ?17, ?18, ?19, ?20, ?21,
                    ?22, ?23, ?24, ?25, ?26,
                    ?27, ?28, ?29, ?30, ?31,
                    ?32, ?33, ?34, ?35, ?36, ?37,
                    ?38, ?39, ?40, ?41
                 )",
                params![
                    ex.external_key,
                    ex.source_kind,
                    ex.source_attribution,
                    ex.source_license,
                    ex.source_url,
                    local_gid,
                    ex.source_ply,
                    ex.title,
                    ex.prompt_fen,
                    ex.setup_fen,
                    ex.setup_move_uci,
                    ex.setup_move_san,
                    ex.pos_key,
                    ex.player_color,
                    ex.solution_uci_json,
                    ex.solution_san_json,
                    ex.equivalent_first_moves_json,
                    ex.category,
                    ex.phase,
                    ex.themes_json,
                    ex.error_pattern,
                    ex.endgame_type,
                    ex.opening_eco,
                    ex.opening_tags,
                    ex.difficulty_rating,
                    ex.popularity,
                    ex.pedagogical_score,
                    ex.priority_score,
                    ex.objective,
                    ex.explanation,
                    ex.hint_text,
                    ex.created_at_ms,
                    ex.srs_state,
                    ex.srs_stability,
                    ex.srs_difficulty,
                    ex.srs_reps,
                    ex.srs_lapses,
                    ex.srs_due_at_ms,
                    ex.srs_last_review_ms,
                    ex.srs_scheduled_days,
                    ex.srs_algo_version,
                ],
            )
            .map_err(db_error)?;
            exercise_map.insert(ex.id, tx.last_insert_rowid());
            report.exercises_applied += 1;
        }
    }

    for att in &payload.academy_attempts {
        let Some(&local_eid) = exercise_map.get(&att.exercise_id) else {
            continue;
        };
        let dup: Option<i64> = tx
            .query_row(
                "SELECT id FROM academy_attempts WHERE exercise_id = ?1 AND attempted_at_ms = ?2 LIMIT 1",
                params![local_eid, att.attempted_at_ms],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if dup.is_some() {
            continue;
        }
        tx.execute(
            "INSERT INTO academy_attempts (
                exercise_id, mode, solved, attempts_count, hints_used, elapsed_ms,
                played_moves_json, used_equivalent_alt, fsrs_rating, stability_before,
                stability_after, difficulty_before, difficulty_after,
                retrievability_before, scheduled_days, attempted_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                local_eid,
                att.mode,
                i64::from(att.solved),
                att.attempts_count,
                att.hints_used,
                att.elapsed_ms,
                att.played_moves_json,
                i64::from(att.used_equivalent_alt),
                att.fsrs_rating,
                att.stability_before,
                att.stability_after,
                att.difficulty_before,
                att.difficulty_after,
                att.retrievability_before,
                att.scheduled_days,
                att.attempted_at_ms,
            ],
        )
        .map_err(db_error)?;
        report.attempts_added += 1;
    }

    // 10. Treinador Adaptativo (perfil, planos e sessões concluídas)
    if let Some(ref cp) = payload.coach_profile {
        let cur_upd: Option<i64> = tx
            .query_row(
                "SELECT updated_at_ms FROM coach_profiles WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        let should_write = match cur_upd {
            None => true,
            Some(_) if options.mode == BackupMode::Restore => true,
            Some(ts) if options.mode == BackupMode::Merge => cp.updated_at_ms > ts,
            Some(_) => false,
        };
        if should_write {
            tx.execute(
                "INSERT INTO coach_profiles (
                    id, daily_minutes, training_days_json, primary_modality, chess_goal,
                    next_tournament_name, next_tournament_date, study_preferences_json,
                    weekly_exercise_goal, weekly_review_games_goal, weekly_srs_goal, updated_at_ms
                 ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(id) DO UPDATE SET
                    daily_minutes = excluded.daily_minutes,
                    training_days_json = excluded.training_days_json,
                    primary_modality = excluded.primary_modality,
                    chess_goal = excluded.chess_goal,
                    next_tournament_name = excluded.next_tournament_name,
                    next_tournament_date = excluded.next_tournament_date,
                    study_preferences_json = excluded.study_preferences_json,
                    weekly_exercise_goal = excluded.weekly_exercise_goal,
                    weekly_review_games_goal = excluded.weekly_review_games_goal,
                    weekly_srs_goal = excluded.weekly_srs_goal,
                    updated_at_ms = excluded.updated_at_ms",
                params![
                    cp.daily_minutes,
                    cp.training_days_json,
                    cp.primary_modality,
                    cp.chess_goal,
                    cp.next_tournament_name,
                    cp.next_tournament_date,
                    cp.study_preferences_json,
                    cp.weekly_exercise_goal,
                    cp.weekly_review_games_goal,
                    cp.weekly_srs_goal,
                    cp.updated_at_ms,
                ],
            )
            .map_err(db_error)?;
            report.coach_items_applied += 1;
        }
    }

    for pl in &payload.coach_plans {
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM coach_plans WHERE generated_at_ms = ?1 AND trigger_reason = ?2 LIMIT 1",
                params![pl.generated_at_ms, pl.trigger_reason],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(local_pid) = existing {
            plan_map.insert(pl.id, local_pid);
        } else {
            tx.execute(
                "INSERT INTO coach_plans (
                    plan_version, generated_at_ms, trigger_reason, daily_minutes,
                    training_days_count, primary_modality, days_to_tournament,
                    allocation_json, daily_routine_json, weekly_routine_json,
                    monthly_milestones_json, rationale_json, signals_snapshot_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    pl.plan_version,
                    pl.generated_at_ms,
                    pl.trigger_reason,
                    pl.daily_minutes,
                    pl.training_days_count,
                    pl.primary_modality,
                    pl.days_to_tournament,
                    pl.allocation_json,
                    pl.daily_routine_json,
                    pl.weekly_routine_json,
                    pl.monthly_milestones_json,
                    pl.rationale_json,
                    pl.signals_snapshot_json,
                ],
            )
            .map_err(db_error)?;
            plan_map.insert(pl.id, tx.last_insert_rowid());
            report.coach_items_applied += 1;
        }
    }

    for sess in &payload.coach_sessions {
        let local_pid = sess.plan_id.and_then(|pid| plan_map.get(&pid).copied());
        let dup: Option<i64> = tx
            .query_row(
                "SELECT id FROM coach_session_logs WHERE logged_at_ms = ?1 AND title = ?2 LIMIT 1",
                params![sess.logged_at_ms, sess.title],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if dup.is_some() {
            continue;
        }
        tx.execute(
            "INSERT INTO coach_session_logs (
                plan_id, date_ymd, block_pillar, title, planned_minutes,
                completed_minutes, completed, notes, logged_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                local_pid,
                sess.date_ymd,
                sess.block_pillar,
                sess.title,
                sess.planned_minutes,
                sess.completed_minutes,
                i64::from(sess.completed),
                sess.notes,
                sess.logged_at_ms,
            ],
        )
        .map_err(db_error)?;
        report.coach_items_applied += 1;
    }

    // 10b. Interactive Books (transporte de progresso, notas pessoais, tentativas e FSRS-5 entre Windows e Android)
    for bp in &payload.book_progress {
        tx.execute(
            "INSERT INTO book_progress (
                book_id, read_units_json, completed_unit_ids_json, read_pct,
                activities_completed_pct, demonstrated_mastery_pct, retention_pct,
                accuracy_pct, avg_solve_ms, total_study_time_sec, attempts_count,
                hints_used_count, mastered_concepts_json, deficient_concepts_json,
                mastery_status, last_mode, last_unit_id, last_position_id, last_ply,
                last_physical_pdf_page, last_printed_page, last_activity_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)
             ON CONFLICT(book_id) DO UPDATE SET
                read_units_json = CASE WHEN excluded.last_activity_at_ms >= book_progress.last_activity_at_ms THEN excluded.read_units_json ELSE book_progress.read_units_json END,
                completed_unit_ids_json = CASE WHEN excluded.demonstrated_mastery_pct >= book_progress.demonstrated_mastery_pct THEN excluded.completed_unit_ids_json ELSE book_progress.completed_unit_ids_json END,
                read_pct = MAX(book_progress.read_pct, excluded.read_pct),
                activities_completed_pct = MAX(book_progress.activities_completed_pct, excluded.activities_completed_pct),
                demonstrated_mastery_pct = MAX(book_progress.demonstrated_mastery_pct, excluded.demonstrated_mastery_pct),
                retention_pct = MAX(book_progress.retention_pct, excluded.retention_pct),
                accuracy_pct = MAX(book_progress.accuracy_pct, excluded.accuracy_pct),
                total_study_time_sec = MAX(book_progress.total_study_time_sec, excluded.total_study_time_sec),
                attempts_count = MAX(book_progress.attempts_count, excluded.attempts_count),
                hints_used_count = MAX(book_progress.hints_used_count, excluded.hints_used_count),
                mastery_status = CASE WHEN excluded.demonstrated_mastery_pct >= book_progress.demonstrated_mastery_pct THEN excluded.mastery_status ELSE book_progress.mastery_status END,
                last_mode = CASE WHEN excluded.last_activity_at_ms >= book_progress.last_activity_at_ms THEN excluded.last_mode ELSE book_progress.last_mode END,
                last_unit_id = CASE WHEN excluded.last_activity_at_ms >= book_progress.last_activity_at_ms AND excluded.last_unit_id != '' THEN excluded.last_unit_id ELSE book_progress.last_unit_id END,
                last_position_id = CASE WHEN excluded.last_activity_at_ms >= book_progress.last_activity_at_ms AND excluded.last_position_id != '' THEN excluded.last_position_id ELSE book_progress.last_position_id END,
                last_ply = CASE WHEN excluded.last_activity_at_ms >= book_progress.last_activity_at_ms THEN excluded.last_ply ELSE book_progress.last_ply END,
                last_physical_pdf_page = CASE WHEN excluded.last_activity_at_ms >= book_progress.last_activity_at_ms THEN excluded.last_physical_pdf_page ELSE book_progress.last_physical_pdf_page END,
                last_printed_page = CASE WHEN excluded.last_activity_at_ms >= book_progress.last_activity_at_ms AND excluded.last_printed_page != '' THEN excluded.last_printed_page ELSE book_progress.last_printed_page END,
                last_activity_at_ms = MAX(book_progress.last_activity_at_ms, excluded.last_activity_at_ms)",
            params![
                bp.book_id,
                bp.read_units_json,
                bp.completed_unit_ids_json,
                bp.read_pct,
                bp.activities_completed_pct,
                bp.demonstrated_mastery_pct,
                bp.retention_pct,
                bp.accuracy_pct,
                bp.avg_solve_ms,
                bp.total_study_time_sec,
                bp.attempts_count,
                bp.hints_used_count,
                bp.mastered_concepts_json,
                bp.deficient_concepts_json,
                bp.mastery_status,
                bp.last_mode,
                bp.last_unit_id,
                bp.last_position_id,
                bp.last_ply,
                bp.last_physical_pdf_page,
                bp.last_printed_page,
                bp.last_activity_at_ms
            ],
        )
        .map_err(db_error)?;
    }

    for ba in &payload.book_annotations {
        tx.execute(
            "INSERT INTO book_annotations (
                id, book_id, unit_id, position_id, ply, annotation_layer,
                author_label, body, personal_variation_uci, personal_variation_san,
                physical_pdf_page, printed_page, created_at_ms, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                body = excluded.body,
                personal_variation_uci = excluded.personal_variation_uci,
                personal_variation_san = excluded.personal_variation_san,
                updated_at_ms = MAX(book_annotations.updated_at_ms, excluded.updated_at_ms)",
            params![
                ba.id,
                ba.book_id,
                ba.unit_id,
                ba.position_id,
                ba.ply,
                ba.annotation_layer,
                ba.author_label,
                ba.body,
                ba.personal_variation_uci,
                ba.personal_variation_san,
                ba.physical_pdf_page,
                ba.printed_page,
                ba.created_at_ms,
                ba.updated_at_ms
            ],
        )
        .map_err(db_error)?;
    }

    for batt in &payload.book_attempts {
        let dup: Option<i64> = tx
            .query_row(
                "SELECT id FROM book_attempts WHERE book_id = ?1 AND exercise_id = ?2 AND attempted_at_ms = ?3 LIMIT 1",
                params![batt.book_id, batt.exercise_id, batt.attempted_at_ms],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if dup.is_none() {
            tx.execute(
                "INSERT INTO book_attempts (
                    book_id, unit_id, exercise_id, study_mode, activity_type,
                    submitted_move_uci, submitted_line_san, submitted_choice,
                    submitted_reasoning, passed, score_pct, hints_used, elapsed_ms,
                    is_unseen_transfer, feedback_verdict, attempted_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    batt.book_id,
                    batt.unit_id,
                    batt.exercise_id,
                    batt.study_mode,
                    batt.activity_type,
                    batt.submitted_move_uci,
                    batt.submitted_line_san,
                    batt.submitted_choice,
                    batt.submitted_reasoning,
                    i64::from(batt.passed),
                    batt.score_pct,
                    batt.hints_used,
                    batt.elapsed_ms,
                    i64::from(batt.is_unseen_transfer),
                    batt.feedback_verdict,
                    batt.attempted_at_ms
                ],
            )
            .map_err(db_error)?;
            report.attempts_added += 1;
        }
    }

    for brev in &payload.book_reviews {
        tx.execute(
            "INSERT INTO book_review_schedule (
                id, book_id, unit_id, exercise_id, concept_tag, source_reason,
                srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
                srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, srs_algo_version, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
             ON CONFLICT(book_id, exercise_id) DO UPDATE SET
                srs_state = CASE WHEN excluded.srs_stability >= book_review_schedule.srs_stability THEN excluded.srs_state ELSE book_review_schedule.srs_state END,
                srs_stability = MAX(book_review_schedule.srs_stability, excluded.srs_stability),
                srs_reps = MAX(book_review_schedule.srs_reps, excluded.srs_reps),
                srs_due_at_ms = MAX(book_review_schedule.srs_due_at_ms, excluded.srs_due_at_ms),
                updated_at_ms = MAX(book_review_schedule.updated_at_ms, excluded.updated_at_ms)",
            params![
                brev.id,
                brev.book_id,
                brev.unit_id,
                brev.exercise_id,
                brev.concept_tag,
                brev.source_reason,
                brev.srs_state,
                brev.srs_stability,
                brev.srs_difficulty,
                brev.srs_reps,
                brev.srs_lapses,
                brev.srs_due_at_ms,
                brev.srs_last_review_ms,
                brev.srs_scheduled_days,
                brev.srs_algo_version,
                brev.updated_at_ms
            ],
        )
        .map_err(db_error)?;
    }

    // 11. Estudo atual da mesa (`analysis_workspace`)
    if let Some(ref ws) = payload.workspace {
        let has_local: bool = tx
            .query_row("SELECT 1 FROM analysis_workspace WHERE id = 1", [], |_| {
                Ok(())
            })
            .optional()
            .map_err(db_error)?
            .is_some();
        if !has_local || options.mode == BackupMode::Restore {
            tx.execute(
                "INSERT INTO analysis_workspace (id, pgn, cursor, flipped, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                    pgn = excluded.pgn, cursor = excluded.cursor,
                    flipped = excluded.flipped, updated_at = excluded.updated_at",
                params![ws.pgn, ws.cursor, i64::from(ws.flipped), ws.updated_at],
            )
            .map_err(db_error)?;
        }
    }

    // 12. Preferências portáveis (NUNCA modifica `engine_path` da máquina local!)
    if options.apply_preferences || options.mode == BackupMode::Restore {
        if let Some(ref prefs) = payload.portable_preferences {
            let safe_theme = if prefs.theme == "light" {
                "light"
            } else {
                "dark"
            };
            let max_threads = if cfg!(target_os = "android") { 4 } else { 16 };
            let max_hash = if cfg!(target_os = "android") {
                64
            } else {
                1024
            };
            tx.execute(
                "UPDATE application_settings
                 SET theme = ?1,
                     sync_on_startup = ?2,
                     analysis_threads = ?3,
                     analysis_hash_mb = ?4,
                     background_analysis_threads = ?5,
                     show_advanced_technical = ?6,
                     enable_gamification = ?7,
                     reduce_animations = ?8,
                     sound_effects = ?9,
                     informal_blunder_label = ?10
                 WHERE id = 1",
                params![
                    safe_theme,
                    i64::from(prefs.sync_on_startup),
                    prefs.analysis_threads.clamp(1, max_threads),
                    prefs.analysis_hash_mb.clamp(16, max_hash),
                    prefs.background_analysis_threads.clamp(1, 8),
                    i64::from(prefs.show_advanced_technical),
                    i64::from(prefs.enable_gamification),
                    i64::from(prefs.reduce_animations),
                    i64::from(prefs.sound_effects),
                    i64::from(prefs.informal_blunder_label),
                ],
            )
            .map_err(db_error)?;
            report.preferences_applied = true;
        }
    }

    if fail_before_commit_for_test {
        // Simula interrupção inesperada antes do commit -> rollback automático do SQLite preserva tudo!
        return Err(
            "Interrupção simulada antes da gravação final: transação revertida com segurança."
                .into(),
        );
    }

    tx.commit().map_err(db_error)?;

    // Remove o snapshot temporário pré-restauração apenas após commit bem-sucedido!
    if safety_snapshot_created && safety_path.exists() {
        let _ = fs::remove_file(&safety_path);
    }

    Ok(report)
}

fn clear_portable_tables(tx: &rusqlite::Transaction<'_>) -> AppResult<()> {
    // Ordem respeitando FKs (`ON DELETE CASCADE` também limpa dependentes).
    // Note que `application_settings.engine_path` e `position_eval_cache` não são destruídos.
    for table in [
        "book_review_schedule",
        "book_attempts",
        "book_annotations",
        "book_progress",
        "coach_session_logs",
        "coach_plans",
        "coach_profiles",
        "academy_attempts",
        "academy_exercises",
        "srs_review_logs",
        "srs_cards",
        "repertoire_reference_games",
        "repertoire_edges",
        "repertoire_nodes",
        "repertoires",
        "move_diagnostic_tags",
        "game_intelligence_index",
        "game_move_analyses",
        "game_analyses",
        "game_sources",
        "deleted_game_sources",
        "games",
        "player_accounts",
        "player_profiles",
        "analysis_workspace",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])
            .map_err(db_error)?;
    }
    // Limpa também a tabela virtual FTS5 (não coberta por ON DELETE CASCADE) para impedir órfãos pós-restore.
    let _ = tx.execute("DELETE FROM games_fts", []);
    Ok(())
}
