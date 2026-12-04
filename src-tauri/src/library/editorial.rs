use std::path::Path;

use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::{
    analysis::cache::now_ms,
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    catalog_seed::{verify_and_replay_game_pgn, CHESSFORGE_EDITORIAL_AUTHOR, PRIORITY_PLAYERS},
    schema::{EditorialBatchImportReport, EditorialManifestInput, EditorialPackageView},
};

/// Separa um arquivo ou texto contendo múltiplos PGNs em blocos individuais, preservando
/// cabeçalhos `[Tag "Valor"]` e lances para validação independente por `cozy-chess`.
pub fn split_pgn_batch(raw: &str) -> Vec<String> {
    let mut games = Vec::new();
    let mut current = String::new();
    let mut seen_moves_in_current = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if seen_moves_in_current && !current.trim().is_empty() {
                games.push(current.trim().to_owned());
                current.clear();
                seen_moves_in_current = false;
            }
            current.push_str(trimmed);
            current.push('\n');
        } else if !trimmed.is_empty() {
            seen_moves_in_current = true;
            current.push_str(trimmed);
            current.push(' ');
        } else if !current.is_empty() {
            current.push('\n');
        }
    }
    if !current.trim().is_empty() && seen_moves_in_current {
        games.push(current.trim().to_owned());
    }
    games
}

fn extract_pgn_tag(pgn: &str, tag: &str) -> String {
    let prefix = format!("[{tag} \"");
    for line in pgn.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix(&prefix) {
            if let Some(val) = rest.strip_suffix("\"]") {
                return val.trim().to_owned();
            }
        }
    }
    String::new()
}

fn match_priority_player_slug(name: &str) -> Option<&'static str> {
    let low = name.to_ascii_lowercase();
    for p in &PRIORITY_PLAYERS {
        let parts: Vec<&str> = p.full_name.split_whitespace().collect();
        if let Some(surname) = parts.last() {
            let s_low = surname.to_ascii_lowercase();
            let ascii_s = s_low.replace('á', "a").replace('ú', "u");
            if low.contains(&s_low) || low.contains(&ascii_s) {
                return Some(p.slug);
            }
        }
    }
    None
}

/// Auditoria obrigatória de segurança editorial e direitos autorais antes de aceitar ou
/// publicar qualquer pacote na distribuição pública:
/// 1. Bloqueia qualquer inclusão acidental de PDF privado (`private_local_only`, `.pdf`, `contains_private_pdf`).
/// 2. Bloqueia conteúdo sem autorização (`restricted_no_redistribution`, `contains_protected_book_text`).
/// 3. Exige manifesto completo (`origin`, `author`, `license`, `version`).
/// 4. Bloqueia falsa atribuição de comentários gerados pelo sistema a jogadores históricos.
pub fn audit_editorial_manifest(input: &EditorialManifestInput) -> Result<(), String> {
    if input.package_id.trim().is_empty()
        || input.title.trim().is_empty()
        || input.version.trim().is_empty()
    {
        return Err("Manifesto editorial incompleto: informe packageId, title e version.".into());
    }
    if input.origin.trim().is_empty()
        || input.author.trim().is_empty()
        || input.license.trim().is_empty()
    {
        return Err(
            "Manifesto editorial bloqueado: procedência obrigatória ausente (origin, author e license são indispensáveis)."
                .into(),
        );
    }

    // BLOQUEIO 1: PDF privado / restrição de redistribuição
    let perm = input.distribution_permission.trim();
    if input.contains_private_pdf
        || perm == "private_local_only"
        || perm == "restricted_no_redistribution"
        || input
            .origin
            .to_ascii_lowercase()
            .contains("private_library_pdfs")
        || input.origin.to_ascii_lowercase().ends_with(".pdf")
    {
        return Err(
            "BLOQUEIO EDITORIAL: PDFs privados ou arquivos marcados como 'private_local_only' / 'restricted_no_redistribution' jamais podem ser incluídos na distribuição pública."
                .into(),
        );
    }
    if !matches!(
        perm,
        "public_open" | "public_with_attribution" | "reference_metadata_only"
    ) {
        return Err(format!("Permissão de distribuição inválida: '{perm}'."));
    }

    // BLOQUEIO 2: texto/comentário protegido de livro comercial
    if input.contains_protected_book_text {
        return Err(
            "BLOQUEIO EDITORIAL: conteúdo protegido de obra comercial (capítulos, comentários, diagramas ou traduções sem autorização) não pode ser publicado."
                .into(),
        );
    }

    // BLOQUEIO 3: nunca atribuir comentários do sistema a jogadores históricos
    let comm_author = input.commentary_author.trim();
    if !comm_author.is_empty() {
        let low = comm_author.to_ascii_lowercase();
        for p in &PRIORITY_PLAYERS {
            if low == p.full_name.to_ascii_lowercase() {
                return Err(format!(
                    "BLOQUEIO EDITORIAL: não atribua comentários gerados pelo sistema ao jogador histórico '{}'. Use autoria editorial própria (ex.: '{}').",
                    p.full_name, CHESSFORGE_EDITORIAL_AUTHOR
                ));
            }
        }
    }

    Ok(())
}

/// Importa, valida (via `cozy-chess`), classifica e empacota um lote PGN autorizado + manifesto
/// de procedência e licença — preparado para ingestão escalável dos arquivos futuros rumo às ~825 partidas.
pub fn import_editorial_pgn_batch(
    db_path: &Path,
    input: EditorialManifestInput,
) -> AppResult<EditorialBatchImportReport> {
    let conn = connect(db_path)?;
    let now = now_ms();

    let mut hasher = Sha256::new();
    hasher.update(input.package_id.as_bytes());
    hasher.update(b"|");
    hasher.update(input.license.as_bytes());
    hasher.update(b"|");
    hasher.update(input.pgn_batch.as_bytes());
    let sha: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    let manifest_json = serde_json::to_string_pretty(&serde_json::json!({
        "packageId": input.package_id,
        "title": input.title,
        "version": input.version,
        "origin": input.origin,
        "author": input.author,
        "edition": input.edition,
        "license": input.license,
        "jurisdictionNote": input.jurisdiction_note,
        "distributionPermission": input.distribution_permission,
        "targetCollectionId": input.target_collection_id,
        "contentSha256": sha,
        "auditedAtMs": now
    }))
    .unwrap_or_else(|_| "{}".into());

    // Se falhar na auditoria de segurança/copyright, registra como 'blocked' e retorna erro claro!
    if let Err(blocker) = audit_editorial_manifest(&input) {
        let safe_perm = match input.distribution_permission.trim() {
            "public_open"
            | "public_with_attribution"
            | "reference_metadata_only"
            | "private_local_only"
            | "restricted_no_redistribution" => input.distribution_permission.trim(),
            _ => "restricted_no_redistribution",
        };
        let _ = conn.execute(
            "INSERT INTO library_editorial_packages (
                package_id, title, version, origin, author, edition, license, jurisdiction_note,
                distribution_permission, manifest_json, content_sha256, items_count, status,
                blocker_reason, created_at_ms, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, 'blocked', ?12, ?13, ?13)
             ON CONFLICT(package_id) DO UPDATE SET
                status = 'blocked',
                blocker_reason = excluded.blocker_reason,
                updated_at_ms = excluded.updated_at_ms",
            params![
                input.package_id.trim(),
                input.title.trim(),
                input.version.trim(),
                input.origin.trim(),
                input.author.trim(),
                input.edition.trim(),
                input.license.trim(),
                input.jurisdiction_note.trim(),
                safe_perm,
                manifest_json,
                sha,
                blocker,
                now
            ],
        );
        return Err(blocker);
    }

    // Garante que a coleção alvo exista (cria coleção editorial se não for uma das 12 existentes)
    let col_id = input.target_collection_id.trim();
    let col_exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM library_collections WHERE id = ?1",
            params![col_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if col_exists == 0 {
        let slug = col_id
            .trim_start_matches("col-")
            .to_ascii_lowercase()
            .replace(' ', "-");
        conn.execute(
            "INSERT INTO library_collections (
                id, slug, title, kind, description, target_games_goal, player_slug,
                themes_json, origin, author, edition, license, imported_at_ms,
                distribution_permission, jurisdiction_note, manifest_sha256
             ) VALUES (?1, ?2, ?3, 'editorial_package', ?4, 0, NULL, '[\"editorial\"]', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                col_id,
                slug,
                input.title.trim(),
                format!("Coleção importada via pipeline editorial ({})", input.package_id),
                input.origin.trim(),
                input.author.trim(),
                input.edition.trim(),
                input.license.trim(),
                now,
                input.distribution_permission.trim(),
                input.jurisdiction_note.trim(),
                sha
            ],
        )
        .map_err(db_error)?;
    }

    let raw_games = split_pgn_batch(&input.pgn_batch);
    let mut validated = 0usize;
    let mut imported = 0usize;
    let mut rejected = 0usize;
    let mut messages = Vec::new();
    let commentary_author = if input.commentary_author.trim().is_empty() {
        CHESSFORGE_EDITORIAL_AUTHOR
    } else {
        input.commentary_author.trim()
    };

    for (idx, pgn_item) in raw_games.iter().enumerate() {
        match verify_and_replay_game_pgn(pgn_item) {
            Ok((init_fen, ucis, _sans, _fens)) => {
                if ucis.is_empty() {
                    rejected += 1;
                    messages.push(format!(
                        "Partida #{}: ignorada (sem lances válidos).",
                        idx + 1
                    ));
                    continue;
                }
                validated += 1;
                let white = {
                    let v = extract_pgn_tag(pgn_item, "White");
                    if v.is_empty() {
                        "Brancas".into()
                    } else {
                        v
                    }
                };
                let black = {
                    let v = extract_pgn_tag(pgn_item, "Black");
                    if v.is_empty() {
                        "Pretas".into()
                    } else {
                        v
                    }
                };
                let event = {
                    let v = extract_pgn_tag(pgn_item, "Event");
                    if v.is_empty() {
                        input.title.clone()
                    } else {
                        v
                    }
                };
                let site = extract_pgn_tag(pgn_item, "Site");
                let date_str = extract_pgn_tag(pgn_item, "Date");
                let round = extract_pgn_tag(pgn_item, "Round");
                let result = {
                    let v = extract_pgn_tag(pgn_item, "Result");
                    if v.is_empty() {
                        "*".into()
                    } else {
                        v
                    }
                };
                let eco = extract_pgn_tag(pgn_item, "ECO");
                let opening_name = extract_pgn_tag(pgn_item, "Opening");

                let mut gid_hasher = Sha256::new();
                gid_hasher.update(white.as_bytes());
                gid_hasher.update(b"|");
                gid_hasher.update(black.as_bytes());
                gid_hasher.update(b"|");
                gid_hasher.update(date_str.as_bytes());
                gid_hasher.update(b"|");
                gid_hasher.update(ucis.join(" ").as_bytes());
                let gid_hex: String = gid_hasher
                    .finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                let game_id = format!("ed-{}", &gid_hex[..16]);

                let title = format!("{white} vs. {black} ({event})");
                let white_slug = match_priority_player_slug(&white);
                let black_slug = match_priority_player_slug(&black);
                let moves_json = serde_json::to_string(&ucis).unwrap_or_else(|_| "[]".into());

                let inserted = conn
                    .execute(
                        "INSERT OR IGNORE INTO library_games (
                            id, collection_id, title, white, black, white_slug, black_slug, tournament_slug,
                            event, site, date_str, round, result, eco, opening_name,
                            pgn, initial_fen, moves_uci_json, ply_count,
                            historical_context, commentary_author, plans_json, critical_moments_json,
                            variations_json, themes_json,
                            origin, author, edition, license, imported_at_ms, distribution_permission,
                            jurisdiction_note, editorial_status
                         ) VALUES (
                            ?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL,
                            ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                            ?15, ?16, ?17, ?18,
                            ?19, ?20, '[]', '[]',
                            '[]', '[\"editorial-importado\"]',
                            ?21, ?22, ?23, ?24, ?25, ?26,
                            ?27, 'validated'
                         )",
                        params![
                            game_id,
                            col_id,
                            title,
                            white,
                            black,
                            white_slug,
                            black_slug,
                            event,
                            site,
                            date_str,
                            round,
                            result,
                            eco,
                            opening_name,
                            pgn_item,
                            init_fen,
                            moves_json,
                            ucis.len() as i64,
                            format!(
                                "Importada via pacote editorial '{}' (origem: {}). Aguardando revisão editorial para publicação.",
                                input.package_id.trim(),
                                input.origin.trim()
                            ),
                            commentary_author,
                            input.origin.trim(),
                            input.author.trim(),
                            input.edition.trim(),
                            input.license.trim(),
                            now,
                            input.distribution_permission.trim(),
                            input.jurisdiction_note.trim()
                        ],
                    )
                    .map_err(db_error)?;
                if inserted > 0 {
                    imported += 1;
                } else {
                    messages.push(format!(
                        "Partida #{} ({title}): já existente (deduplicada).",
                        idx + 1
                    ));
                }
            }
            Err(err) => {
                rejected += 1;
                messages.push(format!(
                    "Partida #{} rejeitada por cozy-chess: {err}",
                    idx + 1
                ));
            }
        }
    }

    let status = if rejected == 0 && validated > 0 {
        "validated"
    } else {
        "draft"
    };

    conn.execute(
        "INSERT INTO library_editorial_packages (
            package_id, title, version, origin, author, edition, license, jurisdiction_note,
            distribution_permission, manifest_json, content_sha256, items_count, status,
            blocker_reason, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, '', ?14, ?14)
         ON CONFLICT(package_id) DO UPDATE SET
            title = excluded.title,
            version = excluded.version,
            manifest_json = excluded.manifest_json,
            content_sha256 = excluded.content_sha256,
            items_count = excluded.items_count,
            status = excluded.status,
            blocker_reason = '',
            updated_at_ms = excluded.updated_at_ms",
        params![
            input.package_id.trim(),
            input.title.trim(),
            input.version.trim(),
            input.origin.trim(),
            input.author.trim(),
            input.edition.trim(),
            input.license.trim(),
            input.jurisdiction_note.trim(),
            input.distribution_permission.trim(),
            manifest_json,
            sha,
            imported as i64,
            status,
            now
        ],
    )
    .map_err(db_error)?;

    let pkg = load_editorial_package(&conn, input.package_id.trim())?
        .ok_or_else(|| "Falha ao recarregar pacote editorial.".to_owned())?;

    Ok(EditorialBatchImportReport {
        package: pkg,
        games_parsed: raw_games.len(),
        games_validated: validated,
        games_imported: imported,
        games_rejected: rejected,
        validation_messages: messages,
    })
}

fn load_editorial_package(
    conn: &rusqlite::Connection,
    package_id: &str,
) -> AppResult<Option<EditorialPackageView>> {
    conn.query_row(
        "SELECT package_id, title, version, origin, author, edition, license, jurisdiction_note,
                distribution_permission, content_sha256, items_count, status, blocker_reason,
                manifest_json, created_at_ms
         FROM library_editorial_packages
         WHERE package_id = ?1",
        params![package_id],
        |r| {
            Ok(EditorialPackageView {
                package_id: r.get(0)?,
                title: r.get(1)?,
                version: r.get(2)?,
                origin: r.get(3)?,
                author: r.get(4)?,
                edition: r.get(5)?,
                license: r.get(6)?,
                jurisdiction_note: r.get(7)?,
                distribution_permission: r.get(8)?,
                content_sha256: r.get(9)?,
                items_count: r.get(10)?,
                status: r.get(11)?,
                blocker_reason: r.get(12)?,
                manifest_json: r.get(13)?,
                created_at_ms: r.get(14)?,
            })
        },
    )
    .optional()
    .map_err(db_error)
}

pub fn list_editorial_packages(db_path: &Path) -> AppResult<Vec<EditorialPackageView>> {
    let conn = connect(db_path)?;
    let mut stmt = conn
        .prepare("SELECT package_id FROM library_editorial_packages ORDER BY updated_at_ms DESC")
        .map_err(db_error)?;
    let ids: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(v) = load_editorial_package(&conn, &id)? {
            out.push(v);
        }
    }
    Ok(out)
}

pub fn publish_editorial_package(
    db_path: &Path,
    package_id: &str,
) -> AppResult<EditorialPackageView> {
    let conn = connect(db_path)?;
    let pkg = load_editorial_package(&conn, package_id)?
        .ok_or_else(|| format!("Pacote editorial '{package_id}' não encontrado."))?;
    if pkg.status == "blocked"
        || pkg.distribution_permission == "private_local_only"
        || pkg.distribution_permission == "restricted_no_redistribution"
    {
        return Err(
            "BLOQUEIO EDITORIAL: pacote privado, bloqueado ou sem permissão de redistribuição não pode ser publicado."
                .into(),
        );
    }
    if pkg.status == "draft" {
        return Err(
            "Pacote ainda em rascunho: valide todas as partidas com cozy-chess antes de publicar."
                .into(),
        );
    }
    let now = now_ms();
    conn.execute(
        "UPDATE library_editorial_packages SET status = 'published', updated_at_ms = ?1 WHERE package_id = ?2",
        params![now, package_id],
    )
    .map_err(db_error)?;
    // Promove as partidas associadas a este pacote para published
    conn.execute(
        "UPDATE library_games SET editorial_status = 'published'
         WHERE editorial_status = 'validated' AND origin = ?1 AND license = ?2",
        params![pkg.origin, pkg.license],
    )
    .map_err(db_error)?;
    load_editorial_package(&conn, package_id)?
        .ok_or_else(|| "Falha ao recarregar pacote publicado.".into())
}
