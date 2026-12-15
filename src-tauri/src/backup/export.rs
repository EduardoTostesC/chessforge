use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rusqlite::{backup::Backup, Connection, OptionalExtension};
use std::{
    fs,
    io::Write,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::{
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    crypto::{encrypt_payload, sha256_hex, BACKUP_CIPHER_ID, BACKUP_KDF_ID},
    schema::{
        BackupAcademyAttempt, BackupAcademyExercise, BackupAccount, BackupBookAnnotationItem,
        BackupBookAttemptItem, BackupBookProgressItem, BackupBookReviewItem, BackupCoachPlan,
        BackupCoachProfile, BackupCoachSessionLog, BackupDiagnosticTag, BackupEnvelope,
        BackupExportReport, BackupGame, BackupGameAnalysis, BackupGameSource,
        BackupIntelligenceIndex, BackupManifest, BackupMoveAnalysis, BackupPayload, BackupProfile,
        BackupRecordCounts, BackupRepertoire, BackupRepertoireEdge, BackupRepertoireNode,
        BackupRepertoireReference, BackupSrsCard, BackupSrsReviewLog, BackupTombstone,
        BackupWorkspace, PortablePreferences, BACKUP_FORMAT_VERSION, CURRENT_SCHEMA_VERSION,
        MIN_COMPATIBLE_SCHEMA,
    },
};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Cria um snapshot consistente do banco SQLite em modo WAL utilizando a API oficial
/// `rusqlite::backup::Backup` (jamais copiando bytes crus de `.sqlite3`/`.sqlite3-wal`).
pub fn snapshot_sqlite_to_memory(db_path: &Path) -> AppResult<Connection> {
    let src = connect(db_path)?;
    let mut dst = Connection::open_in_memory().map_err(db_error)?;
    {
        let backup = Backup::new(&src, &mut dst).map_err(db_error)?;
        backup
            .run_to_completion(256, Duration::from_millis(5), None)
            .map_err(db_error)?;
    }
    Ok(dst)
}

/// Cria um snapshot consistente em arquivo (usado como cópia de segurança pré-restauração)
/// via API oficial `rusqlite::backup::Backup`, escrevendo primeiro em arquivo temporário e
/// renomeando atomicamente.
pub fn snapshot_sqlite_to_file(db_path: &Path, target_path: &Path) -> AppResult<()> {
    let src = connect(db_path)?;
    let tmp_path = target_path.with_extension("bak.tmp");
    if tmp_path.exists() {
        let _ = fs::remove_file(&tmp_path);
    }
    {
        let mut dst = Connection::open(&tmp_path).map_err(db_error)?;
        let backup = Backup::new(&src, &mut dst).map_err(db_error)?;
        backup
            .run_to_completion(256, Duration::from_millis(5), None)
            .map_err(db_error)?;
    }
    if target_path.exists() {
        let _ = fs::remove_file(target_path);
    }
    fs::rename(&tmp_path, target_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Não foi possível gravar o snapshot de segurança: {e}")
    })
}

/// Exporta todos os dados portáveis do banco local para uma string JSON `.cfbackup`
/// (opcionalmente criptografada com Argon2id + XChaCha20-Poly1305).
pub fn export_backup_json(
    db_path: &Path,
    passphrase: Option<&str>,
) -> AppResult<(String, BackupExportReport)> {
    let snap = snapshot_sqlite_to_memory(db_path)?;
    let schema_version: i32 = snap
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap_or(CURRENT_SCHEMA_VERSION);

    let payload = read_payload_from_snapshot(&snap)?;
    let counts = compute_counts(&payload);
    let payload_bytes = serde_json::to_vec(&payload)
        .map_err(|e| format!("Falha ao serializar dados do backup: {e}"))?;
    let payload_sha256 = sha256_hex(&payload_bytes);
    let excluded_fields = vec![
        "enginePath".to_owned(),
        "credentials".to_owned(),
        "authTokens".to_owned(),
        "syncCooldowns".to_owned(),
        "analysisQueueJobs".to_owned(),
    ];

    let source_platform = std::env::consts::OS.to_owned();
    let created_at_ms = now_ms();
    let pass_clean = passphrase.map(str::trim).filter(|s| !s.is_empty());

    let mut manifest = BackupManifest {
        format_version: BACKUP_FORMAT_VERSION.to_owned(),
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        schema_version,
        min_compatible_schema: MIN_COMPATIBLE_SCHEMA,
        source_platform,
        created_at_ms,
        encrypted: pass_clean.is_some(),
        kdf: None,
        cipher: None,
        salt_b64: None,
        nonce_b64: None,
        payload_sha256: payload_sha256.clone(),
        payload_bytes: payload_bytes.len(),
        record_counts: counts.clone(),
        excluded_fields: excluded_fields.clone(),
    };

    let envelope = if let Some(pwd) = pass_clean {
        let aad = manifest.canonical_aad();
        let (salt_b64, nonce_b64, ciphertext_b64) = encrypt_payload(&payload_bytes, pwd, &aad)?;
        manifest.kdf = Some(BACKUP_KDF_ID.to_owned());
        manifest.cipher = Some(BACKUP_CIPHER_ID.to_owned());
        manifest.salt_b64 = Some(salt_b64);
        manifest.nonce_b64 = Some(nonce_b64);
        BackupEnvelope {
            manifest,
            payload: None,
            ciphertext_b64: Some(ciphertext_b64),
        }
    } else {
        BackupEnvelope {
            manifest,
            payload: Some(payload),
            ciphertext_b64: None,
        }
    };

    let json = serde_json::to_string_pretty(&envelope)
        .map_err(|e| format!("Falha ao montar envelope do backup: {e}"))?;

    let report = BackupExportReport {
        format_version: BACKUP_FORMAT_VERSION.to_owned(),
        schema_version,
        encrypted: pass_clean.is_some(),
        payload_sha256,
        file_bytes: json.len(),
        output_path: None,
        record_counts: counts,
        excluded_fields,
    };
    Ok((json, report))
}

/// Grava o pacote `.cfbackup` atomicamente no caminho informado (com verificação de espaço/escrita
/// via arquivo temporário + flush + `sync_all` + rename, impedindo arquivos truncados em falta de espaço).
pub fn write_atomic_bytes(
    target_path: &Path,
    bytes: &[u8],
    simulated_max_bytes: Option<usize>,
) -> AppResult<()> {
    if let Some(cap) = simulated_max_bytes {
        if bytes.len() > cap {
            return Err(format!(
                "Espaço insuficiente no destino: necessário {} bytes, disponível {} bytes.",
                bytes.len(),
                cap
            ));
        }
    }
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Não foi possível criar a pasta de destino: {e}"))?;
    }
    let tmp_path = target_path.with_extension("cfbackup.tmp");
    let write_res = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Falha ao gravar arquivo de backup (verifique espaço livre e permissões): {err}"
        ));
    }
    if target_path.exists() {
        let _ = fs::remove_file(target_path);
    }
    fs::rename(&tmp_path, target_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Falha ao finalizar gravação atômica do backup: {e}")
    })
}

pub fn export_backup_to_file(
    db_path: &Path,
    output_path: &Path,
    passphrase: Option<&str>,
) -> AppResult<BackupExportReport> {
    let (json, mut report) = export_backup_json(db_path, passphrase)?;
    write_atomic_bytes(output_path, json.as_bytes(), None)?;
    report.output_path = Some(output_path.to_string_lossy().into_owned());
    Ok(report)
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |_| Ok(()),
    )
    .optional()
    .ok()
    .flatten()
    .is_some()
}

pub(crate) fn compute_counts(p: &BackupPayload) -> BackupRecordCounts {
    BackupRecordCounts {
        profiles: p.profiles.len(),
        accounts: p.accounts.len(),
        games: p.games.len(),
        game_sources: p.game_sources.len(),
        tombstones: p.tombstones.len(),
        analyses: p.analyses.len(),
        move_analyses: p.move_analyses.len(),
        intelligence_tags: p.diagnostic_tags.len(),
        repertoires: p.repertoires.len(),
        repertoire_nodes: p.repertoire_nodes.len(),
        repertoire_edges: p.repertoire_edges.len(),
        srs_cards: p.srs_cards.len(),
        srs_review_logs: p.srs_review_logs.len(),
        academy_exercises: p.academy_exercises.len(),
        academy_attempts: p.academy_attempts.len(),
        coach_plans: p.coach_plans.len(),
        coach_sessions: p.coach_sessions.len(),
        book_progress_items: p.book_progress.len(),
        book_annotations: p.book_annotations.len(),
        book_attempts: p.book_attempts.len(),
        book_reviews: p.book_reviews.len(),
    }
}

fn read_payload_from_snapshot(conn: &Connection) -> AppResult<BackupPayload> {
    let mut payload = BackupPayload::default();

    // 1. Preferências portáveis (EXCLUI explicitamente `engine_path`!)
    if table_exists(conn, "application_settings") {
        payload.portable_preferences = conn
            .query_row(
                "SELECT theme, sync_on_startup, analysis_threads, analysis_hash_mb, background_analysis_threads,
                        show_advanced_technical, enable_gamification, reduce_animations, sound_effects, informal_blunder_label
                 FROM application_settings WHERE id = 1",
                [],
                |r| {
                    Ok(PortablePreferences {
                        theme: r.get(0)?,
                        sync_on_startup: r.get::<_, i64>(1)? != 0,
                        analysis_threads: r.get(2)?,
                        analysis_hash_mb: r.get(3)?,
                        background_analysis_threads: r.get(4)?,
                        show_advanced_technical: r.get::<_, i64>(5).unwrap_or(0) != 0,
                        enable_gamification: r.get::<_, i64>(6).unwrap_or(1) != 0,
                        reduce_animations: r.get::<_, i64>(7).unwrap_or(0) != 0,
                        sound_effects: r.get::<_, i64>(8).unwrap_or(1) != 0,
                        informal_blunder_label: r.get::<_, i64>(9).unwrap_or(0) != 0,
                    })
                },
            )
            .optional()
            .map_err(db_error)?;
    }

    // 2. Estudo atual da mesa (`analysis_workspace`)
    if table_exists(conn, "analysis_workspace") {
        payload.workspace = conn
            .query_row(
                "SELECT pgn, cursor, flipped, updated_at FROM analysis_workspace WHERE id = 1",
                [],
                |r| {
                    Ok(BackupWorkspace {
                        pgn: r.get(0)?,
                        cursor: r.get(1)?,
                        flipped: r.get::<_, i64>(2)? != 0,
                        updated_at: r.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(db_error)?;
    }

    // 3. Perfis locais e contas públicas vinculadas
    if table_exists(conn, "player_profiles") {
        let mut st = conn
            .prepare("SELECT id, display_name, is_primary, created_at, updated_at FROM player_profiles ORDER BY id ASC")
            .map_err(db_error)?;
        payload.profiles = st
            .query_map([], |r| {
                Ok(BackupProfile {
                    id: r.get(0)?,
                    display_name: r.get(1)?,
                    is_primary: r.get::<_, i64>(2)? != 0,
                    created_at: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "player_accounts") {
        let mut st = conn
            .prepare(
                "SELECT id, profile_id, platform, username, display_username, auto_sync,
                        last_synced_at_ms, last_reconciled_at_ms, created_at
                 FROM player_accounts ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.accounts = st
            .query_map([], |r| {
                Ok(BackupAccount {
                    id: r.get(0)?,
                    profile_id: r.get(1)?,
                    platform: r.get(2)?,
                    username: r.get(3)?,
                    display_username: r.get(4)?,
                    auto_sync: r.get::<_, i64>(5)? != 0,
                    last_synced_at_ms: r.get(6)?,
                    last_reconciled_at_ms: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    // 4. Partidas, origens e tombstones
    if table_exists(conn, "games") {
        let mut st = conn
            .prepare(
                "SELECT id, fingerprint, white, black, event, site, played_on, round, result,
                        search_text, search_folded, initial_fen, ply_count, pgn, imported_at,
                        eco, white_elo, black_elo, time_control, ownership, profile_id, player_color,
                        played_at_ms, ended_at_ms, raw_modality, normalized_modality, modality_method,
                        time_control_raw, time_control_normalized, initial_time_sec, increment_sec,
                        time_control_origin, termination, opening_name, rated, source_url,
                        has_clocks, clocks_json, analysis_status
                 FROM games ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.games = st
            .query_map([], |r| {
                let fp: Vec<u8> = r.get(1)?;
                Ok(BackupGame {
                    id: r.get(0)?,
                    fingerprint_b64: B64.encode(fp),
                    white: r.get(2)?,
                    black: r.get(3)?,
                    event: r.get(4)?,
                    site: r.get(5)?,
                    played_on: r.get(6)?,
                    round: r.get(7)?,
                    result: r.get(8)?,
                    search_text: r.get(9)?,
                    search_folded: r.get(10)?,
                    initial_fen: r.get(11)?,
                    ply_count: r.get(12)?,
                    pgn: r.get(13)?,
                    imported_at: r.get(14)?,
                    eco: r.get(15)?,
                    white_elo: r.get(16)?,
                    black_elo: r.get(17)?,
                    time_control: r.get(18)?,
                    ownership: r.get(19)?,
                    profile_id: r.get(20)?,
                    player_color: r.get(21)?,
                    played_at_ms: r.get(22)?,
                    ended_at_ms: r.get(23)?,
                    raw_modality: r.get(24)?,
                    normalized_modality: r.get(25)?,
                    modality_method: r.get(26)?,
                    time_control_raw: r.get(27)?,
                    time_control_normalized: r.get(28)?,
                    initial_time_sec: r.get(29)?,
                    increment_sec: r.get(30)?,
                    time_control_origin: r.get(31)?,
                    termination: r.get(32)?,
                    opening_name: r.get(33)?,
                    rated: r.get(34)?,
                    source_url: r.get(35)?,
                    has_clocks: r.get::<_, i64>(36)? != 0,
                    clocks_json: r.get(37)?,
                    analysis_status: r.get(38)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "game_sources") {
        let mut st = conn
            .prepare(
                "SELECT platform, external_id, game_id, account_id, played_at_ms, white_rating,
                        black_rating, modality, time_control, rated, eco, source_url, started_at_ms,
                        ended_at_ms, player_color, normalized_modality, modality_method,
                        time_control_normalized, initial_time_sec, increment_sec, termination,
                        opening_name, has_clocks, clocks_json
                 FROM game_sources",
            )
            .map_err(db_error)?;
        payload.game_sources = st
            .query_map([], |r| {
                Ok(BackupGameSource {
                    platform: r.get(0)?,
                    external_id: r.get(1)?,
                    game_id: r.get(2)?,
                    account_id: r.get(3)?,
                    played_at_ms: r.get(4)?,
                    white_rating: r.get(5)?,
                    black_rating: r.get(6)?,
                    modality: r.get(7)?,
                    time_control: r.get(8)?,
                    rated: r.get(9)?,
                    eco: r.get(10)?,
                    source_url: r.get(11)?,
                    started_at_ms: r.get(12)?,
                    ended_at_ms: r.get(13)?,
                    player_color: r.get(14)?,
                    normalized_modality: r.get(15)?,
                    modality_method: r.get(16)?,
                    time_control_normalized: r.get(17)?,
                    initial_time_sec: r.get(18)?,
                    increment_sec: r.get(19)?,
                    termination: r.get(20)?,
                    opening_name: r.get(21)?,
                    has_clocks: r.get::<_, i64>(22)? != 0,
                    clocks_json: r.get(23)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "deleted_game_sources") {
        let mut st = conn
            .prepare(
                "SELECT platform, external_id, deleted_at, white, black, played_on, source_url, pgn
                 FROM deleted_game_sources",
            )
            .map_err(db_error)?;
        payload.tombstones = st
            .query_map([], |r| {
                Ok(BackupTombstone {
                    platform: r.get(0)?,
                    external_id: r.get(1)?,
                    deleted_at: r.get(2)?,
                    white: r.get(3)?,
                    black: r.get(4)?,
                    played_on: r.get(5)?,
                    source_url: r.get(6)?,
                    pgn: r.get(7)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    // 5. Análises lance a lance e Player Intelligence
    if table_exists(conn, "game_analyses") {
        let mut st = conn
            .prepare(
                "SELECT id, game_id, engine_name, nnue_network, algo_version, profile_name,
                        options_json, budget_json, status, total_plies, evaluated_plies,
                        coverage_pct, low_confidence_plies, white_accuracy, black_accuracy,
                        white_acpl, black_acpl, white_acpl_samples, black_acpl_samples,
                        white_counts_json, black_counts_json, critical_plies_json, elapsed_ms,
                        total_nodes, cache_hits, error_message, created_at_ms, updated_at_ms
                 FROM game_analyses ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.analyses = st
            .query_map([], |r| {
                Ok(BackupGameAnalysis {
                    id: r.get(0)?,
                    game_id: r.get(1)?,
                    engine_name: r.get(2)?,
                    nnue_network: r.get(3)?,
                    algo_version: r.get(4)?,
                    profile_name: r.get(5)?,
                    options_json: r.get(6)?,
                    budget_json: r.get(7)?,
                    status: r.get(8)?,
                    total_plies: r.get(9)?,
                    evaluated_plies: r.get(10)?,
                    coverage_pct: r.get(11)?,
                    low_confidence_plies: r.get(12)?,
                    white_accuracy: r.get(13)?,
                    black_accuracy: r.get(14)?,
                    white_acpl: r.get(15)?,
                    black_acpl: r.get(16)?,
                    white_acpl_samples: r.get(17)?,
                    black_acpl_samples: r.get(18)?,
                    white_counts_json: r.get(19)?,
                    black_counts_json: r.get(20)?,
                    critical_plies_json: r.get(21)?,
                    elapsed_ms: r.get(22)?,
                    total_nodes: r.get(23)?,
                    cache_hits: r.get(24)?,
                    error_message: r.get(25)?,
                    created_at_ms: r.get(26)?,
                    updated_at_ms: r.get(27)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "game_move_analyses") {
        let mut st = conn
            .prepare(
                "SELECT analysis_id, ply, side, move_uci, move_san, fen_before, fen_after,
                        eval_before_json, eval_after_json, depth_before, depth_after,
                        win_pct_before, win_pct_after, win_pct_loss, wdl_expected_before,
                        wdl_expected_after, cpl, accuracy, classification, best_move_uci,
                        alternatives_json, reason, is_critical, low_confidence, budget_comparable,
                        clock_sec, time_spent_sec
                 FROM game_move_analyses ORDER BY analysis_id ASC, ply ASC",
            )
            .map_err(db_error)?;
        payload.move_analyses = st
            .query_map([], |r| {
                Ok(BackupMoveAnalysis {
                    analysis_id: r.get(0)?,
                    ply: r.get(1)?,
                    side: r.get(2)?,
                    move_uci: r.get(3)?,
                    move_san: r.get(4)?,
                    fen_before: r.get(5)?,
                    fen_after: r.get(6)?,
                    eval_before_json: r.get(7)?,
                    eval_after_json: r.get(8)?,
                    depth_before: r.get(9)?,
                    depth_after: r.get(10)?,
                    win_pct_before: r.get(11)?,
                    win_pct_after: r.get(12)?,
                    win_pct_loss: r.get(13)?,
                    wdl_expected_before: r.get(14)?,
                    wdl_expected_after: r.get(15)?,
                    cpl: r.get(16)?,
                    accuracy: r.get(17)?,
                    classification: r.get(18)?,
                    best_move_uci: r.get(19)?,
                    alternatives_json: r.get(20)?,
                    reason: r.get(21)?,
                    is_critical: r.get::<_, i64>(22)? != 0,
                    low_confidence: r.get::<_, i64>(23)? != 0,
                    budget_comparable: r.get::<_, i64>(24)? != 0,
                    clock_sec: r.get(25)?,
                    time_spent_sec: r.get(26)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "game_intelligence_index") {
        let mut st = conn
            .prepare(
                "SELECT analysis_id, game_id, intel_version, white_reached_winning,
                        black_reached_winning, white_reached_inferior, black_reached_inferior,
                        opportunities_json, indexed_at_ms
                 FROM game_intelligence_index",
            )
            .map_err(db_error)?;
        payload.intelligence_index = st
            .query_map([], |r| {
                Ok(BackupIntelligenceIndex {
                    analysis_id: r.get(0)?,
                    game_id: r.get(1)?,
                    intel_version: r.get(2)?,
                    white_reached_winning: r.get::<_, i64>(3)? != 0,
                    black_reached_winning: r.get::<_, i64>(4)? != 0,
                    white_reached_inferior: r.get::<_, i64>(5)? != 0,
                    black_reached_inferior: r.get::<_, i64>(6)? != 0,
                    opportunities_json: r.get(7)?,
                    indexed_at_ms: r.get(8)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "move_diagnostic_tags") {
        let mut st = conn
            .prepare(
                "SELECT analysis_id, game_id, ply, side, phase, pattern, confidence,
                        win_pct_loss, cpl, evidence, under_time_pressure, intel_version
                 FROM move_diagnostic_tags",
            )
            .map_err(db_error)?;
        payload.diagnostic_tags = st
            .query_map([], |r| {
                Ok(BackupDiagnosticTag {
                    analysis_id: r.get(0)?,
                    game_id: r.get(1)?,
                    ply: r.get(2)?,
                    side: r.get(3)?,
                    phase: r.get(4)?,
                    pattern: r.get(5)?,
                    confidence: r.get(6)?,
                    win_pct_loss: r.get(7)?,
                    cpl: r.get(8)?,
                    evidence: r.get(9)?,
                    under_time_pressure: r.get::<_, i64>(10)? != 0,
                    intel_version: r.get(11)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    // 6. Repertórios, nós, arestas, referências e SRS FSRS-5
    if table_exists(conn, "repertoires") {
        let mut st = conn
            .prepare("SELECT id, name, color, modality_scope, description, root_fen, created_at_ms, updated_at_ms FROM repertoires ORDER BY id ASC")
            .map_err(db_error)?;
        payload.repertoires = st
            .query_map([], |r| {
                Ok(BackupRepertoire {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    modality_scope: r.get(3)?,
                    description: r.get(4)?,
                    root_fen: r.get(5)?,
                    created_at_ms: r.get(6)?,
                    updated_at_ms: r.get(7)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "repertoire_nodes") {
        let mut st = conn
            .prepare("SELECT repertoire_id, pos_key, fen, comment, markings_json, eco, opening_name, updated_at_ms FROM repertoire_nodes")
            .map_err(db_error)?;
        payload.repertoire_nodes = st
            .query_map([], |r| {
                Ok(BackupRepertoireNode {
                    repertoire_id: r.get(0)?,
                    pos_key: r.get(1)?,
                    fen: r.get(2)?,
                    comment: r.get(3)?,
                    markings_json: r.get(4)?,
                    eco: r.get(5)?,
                    opening_name: r.get(6)?,
                    updated_at_ms: r.get(7)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "repertoire_edges") {
        let mut st = conn
            .prepare(
                "SELECT repertoire_id, parent_pos_key, move_uci, move_san, child_pos_key,
                        is_mainline, is_preferred, priority_order, comment, nag, created_at_ms
                 FROM repertoire_edges ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.repertoire_edges = st
            .query_map([], |r| {
                Ok(BackupRepertoireEdge {
                    repertoire_id: r.get(0)?,
                    parent_pos_key: r.get(1)?,
                    move_uci: r.get(2)?,
                    move_san: r.get(3)?,
                    child_pos_key: r.get(4)?,
                    is_mainline: r.get::<_, i64>(5)? != 0,
                    is_preferred: r.get::<_, i64>(6)? != 0,
                    priority_order: r.get(7)?,
                    comment: r.get(8)?,
                    nag: r.get(9)?,
                    created_at_ms: r.get(10)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "repertoire_reference_games") {
        let mut st = conn
            .prepare("SELECT repertoire_id, pos_key, game_id, note, created_at_ms FROM repertoire_reference_games")
            .map_err(db_error)?;
        payload.repertoire_references = st
            .query_map([], |r| {
                Ok(BackupRepertoireReference {
                    repertoire_id: r.get(0)?,
                    pos_key: r.get(1)?,
                    game_id: r.get(2)?,
                    note: r.get(3)?,
                    created_at_ms: r.get(4)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "srs_cards") {
        let mut st = conn
            .prepare(
                "SELECT id, repertoire_id, pos_key, fen, color, expected_moves_json, explanation,
                        source_kind, source_game_id, source_ply, eco, opening_name, algo_version,
                        state, stability, difficulty, elapsed_days, scheduled_days, reps, lapses,
                        last_review_ms, due_ms, created_at_ms, updated_at_ms
                 FROM srs_cards ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.srs_cards = st
            .query_map([], |r| {
                Ok(BackupSrsCard {
                    id: r.get(0)?,
                    repertoire_id: r.get(1)?,
                    pos_key: r.get(2)?,
                    fen: r.get(3)?,
                    color: r.get(4)?,
                    expected_moves_json: r.get(5)?,
                    explanation: r.get(6)?,
                    source_kind: r.get(7)?,
                    source_game_id: r.get(8)?,
                    source_ply: r.get(9)?,
                    eco: r.get(10)?,
                    opening_name: r.get(11)?,
                    algo_version: r.get(12)?,
                    state: r.get(13)?,
                    stability: r.get(14)?,
                    difficulty: r.get(15)?,
                    elapsed_days: r.get(16)?,
                    scheduled_days: r.get(17)?,
                    reps: r.get(18)?,
                    lapses: r.get(19)?,
                    last_review_ms: r.get(20)?,
                    due_ms: r.get(21)?,
                    created_at_ms: r.get(22)?,
                    updated_at_ms: r.get(23)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "srs_review_logs") {
        let mut st = conn
            .prepare(
                "SELECT card_id, rating, played_move_uci, correct, response_time_ms,
                        state_before, stability_before, difficulty_before, stability_after,
                        difficulty_after, scheduled_days, algo_version, reviewed_at_ms
                 FROM srs_review_logs ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.srs_review_logs = st
            .query_map([], |r| {
                Ok(BackupSrsReviewLog {
                    card_id: r.get(0)?,
                    rating: r.get(1)?,
                    played_move_uci: r.get(2)?,
                    correct: r.get::<_, i64>(3)? != 0,
                    response_time_ms: r.get(4)?,
                    state_before: r.get(5)?,
                    stability_before: r.get(6)?,
                    difficulty_before: r.get(7)?,
                    stability_after: r.get(8)?,
                    difficulty_after: r.get(9)?,
                    scheduled_days: r.get(10)?,
                    algo_version: r.get(11)?,
                    reviewed_at_ms: r.get(12)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    // 7. Academy (exercícios e histórico de tentativas)
    if table_exists(conn, "academy_exercises") {
        let mut st = conn
            .prepare(
                "SELECT id, external_key, source_kind, source_attribution, source_license, source_url,
                        source_game_id, source_ply, title, prompt_fen, setup_fen, setup_move_uci,
                        setup_move_san, pos_key, player_color, solution_uci_json, solution_san_json,
                        equivalent_first_moves_json, category, phase, themes_json, error_pattern,
                        endgame_type, opening_eco, opening_tags, difficulty_rating, popularity,
                        pedagogical_score, priority_score, objective, explanation, hint_text,
                        created_at_ms, srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
                        srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, srs_algo_version
                 FROM academy_exercises ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.academy_exercises = st
            .query_map([], |r| {
                Ok(BackupAcademyExercise {
                    id: r.get(0)?,
                    external_key: r.get(1)?,
                    source_kind: r.get(2)?,
                    source_attribution: r.get(3)?,
                    source_license: r.get(4)?,
                    source_url: r.get(5)?,
                    source_game_id: r.get(6)?,
                    source_ply: r.get(7)?,
                    title: r.get(8)?,
                    prompt_fen: r.get(9)?,
                    setup_fen: r.get(10)?,
                    setup_move_uci: r.get(11)?,
                    setup_move_san: r.get(12)?,
                    pos_key: r.get(13)?,
                    player_color: r.get(14)?,
                    solution_uci_json: r.get(15)?,
                    solution_san_json: r.get(16)?,
                    equivalent_first_moves_json: r.get(17)?,
                    category: r.get(18)?,
                    phase: r.get(19)?,
                    themes_json: r.get(20)?,
                    error_pattern: r.get(21)?,
                    endgame_type: r.get(22)?,
                    opening_eco: r.get(23)?,
                    opening_tags: r.get(24)?,
                    difficulty_rating: r.get(25)?,
                    popularity: r.get(26)?,
                    pedagogical_score: r.get(27)?,
                    priority_score: r.get(28)?,
                    objective: r.get(29)?,
                    explanation: r.get(30)?,
                    hint_text: r.get(31)?,
                    created_at_ms: r.get(32)?,
                    srs_state: r.get(33)?,
                    srs_stability: r.get(34)?,
                    srs_difficulty: r.get(35)?,
                    srs_reps: r.get(36)?,
                    srs_lapses: r.get(37)?,
                    srs_due_at_ms: r.get(38)?,
                    srs_last_review_ms: r.get(39)?,
                    srs_scheduled_days: r.get(40)?,
                    srs_algo_version: r.get(41)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "academy_attempts") {
        let mut st = conn
            .prepare(
                "SELECT exercise_id, mode, solved, attempts_count, hints_used, elapsed_ms,
                        played_moves_json, used_equivalent_alt, fsrs_rating, stability_before,
                        stability_after, difficulty_before, difficulty_after,
                        retrievability_before, scheduled_days, attempted_at_ms
                 FROM academy_attempts ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.academy_attempts = st
            .query_map([], |r| {
                Ok(BackupAcademyAttempt {
                    exercise_id: r.get(0)?,
                    mode: r.get(1)?,
                    solved: r.get::<_, i64>(2)? != 0,
                    attempts_count: r.get(3)?,
                    hints_used: r.get(4)?,
                    elapsed_ms: r.get(5)?,
                    played_moves_json: r.get(6)?,
                    used_equivalent_alt: r.get::<_, i64>(7)? != 0,
                    fsrs_rating: r.get(8)?,
                    stability_before: r.get(9)?,
                    stability_after: r.get(10)?,
                    difficulty_before: r.get(11)?,
                    difficulty_after: r.get(12)?,
                    retrievability_before: r.get(13)?,
                    scheduled_days: r.get(14)?,
                    attempted_at_ms: r.get(15)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    // 8. Treinador Adaptativo (perfil, planos e aderência)
    if table_exists(conn, "coach_profiles") {
        payload.coach_profile = conn
            .query_row(
                "SELECT daily_minutes, training_days_json, primary_modality, chess_goal,
                        next_tournament_name, next_tournament_date, study_preferences_json,
                        weekly_exercise_goal, weekly_review_games_goal, weekly_srs_goal, updated_at_ms
                 FROM coach_profiles WHERE id = 1",
                [],
                |r| {
                    Ok(BackupCoachProfile {
                        daily_minutes: r.get(0)?,
                        training_days_json: r.get(1)?,
                        primary_modality: r.get(2)?,
                        chess_goal: r.get(3)?,
                        next_tournament_name: r.get(4)?,
                        next_tournament_date: r.get(5)?,
                        study_preferences_json: r.get(6)?,
                        weekly_exercise_goal: r.get(7)?,
                        weekly_review_games_goal: r.get(8)?,
                        weekly_srs_goal: r.get(9)?,
                        updated_at_ms: r.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(db_error)?;
    }

    if table_exists(conn, "coach_plans") {
        let mut st = conn
            .prepare(
                "SELECT id, plan_version, generated_at_ms, trigger_reason, daily_minutes,
                        training_days_count, primary_modality, days_to_tournament,
                        allocation_json, daily_routine_json, weekly_routine_json,
                        monthly_milestones_json, rationale_json, signals_snapshot_json
                 FROM coach_plans ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.coach_plans = st
            .query_map([], |r| {
                Ok(BackupCoachPlan {
                    id: r.get(0)?,
                    plan_version: r.get(1)?,
                    generated_at_ms: r.get(2)?,
                    trigger_reason: r.get(3)?,
                    daily_minutes: r.get(4)?,
                    training_days_count: r.get(5)?,
                    primary_modality: r.get(6)?,
                    days_to_tournament: r.get(7)?,
                    allocation_json: r.get(8)?,
                    daily_routine_json: r.get(9)?,
                    weekly_routine_json: r.get(10)?,
                    monthly_milestones_json: r.get(11)?,
                    rationale_json: r.get(12)?,
                    signals_snapshot_json: r.get(13)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "coach_session_logs") {
        let mut st = conn
            .prepare(
                "SELECT plan_id, date_ymd, block_pillar, title, planned_minutes,
                        completed_minutes, completed, notes, logged_at_ms
                 FROM coach_session_logs ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.coach_sessions = st
            .query_map([], |r| {
                Ok(BackupCoachSessionLog {
                    plan_id: r.get(0)?,
                    date_ymd: r.get(1)?,
                    block_pillar: r.get(2)?,
                    title: r.get(3)?,
                    planned_minutes: r.get(4)?,
                    completed_minutes: r.get(5)?,
                    completed: r.get::<_, i64>(6)? != 0,
                    notes: r.get(7)?,
                    logged_at_ms: r.get(8)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    // 9. Interactive Books (progresso, notas/variantes pessoais, tentativas e revisões FSRS-5)
    if table_exists(conn, "book_progress") {
        let mut st = conn
            .prepare(
                "SELECT book_id, read_units_json, completed_unit_ids_json, read_pct,
                        activities_completed_pct, demonstrated_mastery_pct, retention_pct,
                        accuracy_pct, avg_solve_ms, total_study_time_sec, attempts_count,
                        hints_used_count, mastered_concepts_json, deficient_concepts_json,
                        mastery_status, last_mode, last_unit_id, last_position_id, last_ply,
                        last_physical_pdf_page, last_printed_page, last_activity_at_ms
                 FROM book_progress ORDER BY book_id ASC",
            )
            .map_err(db_error)?;
        payload.book_progress = st
            .query_map([], |r| {
                Ok(BackupBookProgressItem {
                    book_id: r.get(0)?,
                    read_units_json: r.get(1)?,
                    completed_unit_ids_json: r.get(2)?,
                    read_pct: r.get(3)?,
                    activities_completed_pct: r.get(4)?,
                    demonstrated_mastery_pct: r.get(5)?,
                    retention_pct: r.get(6)?,
                    accuracy_pct: r.get(7)?,
                    avg_solve_ms: r.get(8)?,
                    total_study_time_sec: r.get(9)?,
                    attempts_count: r.get(10)?,
                    hints_used_count: r.get(11)?,
                    mastered_concepts_json: r.get(12)?,
                    deficient_concepts_json: r.get(13)?,
                    mastery_status: r.get(14)?,
                    last_mode: r.get(15)?,
                    last_unit_id: r.get(16)?,
                    last_position_id: r.get(17)?,
                    last_ply: r.get(18)?,
                    last_physical_pdf_page: r.get(19)?,
                    last_printed_page: r.get(20)?,
                    last_activity_at_ms: r.get(21)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "book_annotations") {
        let mut st = conn
            .prepare(
                "SELECT id, book_id, unit_id, position_id, ply, annotation_layer,
                        author_label, body, personal_variation_uci, personal_variation_san,
                        physical_pdf_page, printed_page, created_at_ms, updated_at_ms
                 FROM book_annotations
                 WHERE annotation_layer IN ('personal_note', 'personal_variation', 'page_reference')
                 ORDER BY created_at_ms ASC",
            )
            .map_err(db_error)?;
        payload.book_annotations = st
            .query_map([], |r| {
                Ok(BackupBookAnnotationItem {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    unit_id: r.get(2)?,
                    position_id: r.get(3)?,
                    ply: r.get(4)?,
                    annotation_layer: r.get(5)?,
                    author_label: r.get(6)?,
                    body: r.get(7)?,
                    personal_variation_uci: r.get(8)?,
                    personal_variation_san: r.get(9)?,
                    physical_pdf_page: r.get(10)?,
                    printed_page: r.get(11)?,
                    created_at_ms: r.get(12)?,
                    updated_at_ms: r.get(13)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "book_attempts") {
        let mut st = conn
            .prepare(
                "SELECT book_id, unit_id, exercise_id, study_mode, activity_type,
                        submitted_move_uci, submitted_line_san, submitted_choice,
                        submitted_reasoning, passed, score_pct, hints_used, elapsed_ms,
                        is_unseen_transfer, feedback_verdict, attempted_at_ms
                 FROM book_attempts ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.book_attempts = st
            .query_map([], |r| {
                Ok(BackupBookAttemptItem {
                    book_id: r.get(0)?,
                    unit_id: r.get(1)?,
                    exercise_id: r.get(2)?,
                    study_mode: r.get(3)?,
                    activity_type: r.get(4)?,
                    submitted_move_uci: r.get(5)?,
                    submitted_line_san: r.get(6)?,
                    submitted_choice: r.get(7)?,
                    submitted_reasoning: r.get(8)?,
                    passed: r.get::<_, i64>(9)? != 0,
                    score_pct: r.get(10)?,
                    hints_used: r.get(11)?,
                    elapsed_ms: r.get(12)?,
                    is_unseen_transfer: r.get::<_, i64>(13)? != 0,
                    feedback_verdict: r.get(14)?,
                    attempted_at_ms: r.get(15)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    if table_exists(conn, "book_review_schedule") {
        let mut st = conn
            .prepare(
                "SELECT id, book_id, unit_id, exercise_id, concept_tag, source_reason,
                        srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
                        srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, srs_algo_version, updated_at_ms
                 FROM book_review_schedule ORDER BY id ASC",
            )
            .map_err(db_error)?;
        payload.book_reviews = st
            .query_map([], |r| {
                Ok(BackupBookReviewItem {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    unit_id: r.get(2)?,
                    exercise_id: r.get(3)?,
                    concept_tag: r.get(4)?,
                    source_reason: r.get(5)?,
                    srs_state: r.get(6)?,
                    srs_stability: r.get(7)?,
                    srs_difficulty: r.get(8)?,
                    srs_reps: r.get(9)?,
                    srs_lapses: r.get(10)?,
                    srs_due_at_ms: r.get(11)?,
                    srs_last_review_ms: r.get(12)?,
                    srs_scheduled_days: r.get(13)?,
                    srs_algo_version: r.get(14)?,
                    updated_at_ms: r.get(15)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
    }

    Ok(payload)
}
