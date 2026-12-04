use std::{
    fs,
    path::{Path, PathBuf},
};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::{
    analysis::cache::now_ms,
    engine::validate_fen,
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    catalog_seed::verify_and_replay_game_pgn,
    schema::{
        AddPrivatePdfLinkRequest, ImportPrivatePdfRequest, PrivatePdfBookmark, PrivatePdfLinkView,
        PrivatePdfView, UpdatePrivatePdfStateRequest,
    },
};

const MAX_PRIVATE_PDF_BYTES: usize = 64 * 1024 * 1024; // 64 MiB

fn private_pdf_dir(db_path: &Path) -> PathBuf {
    db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("private_library_pdfs")
}

/// Detecta assinatura PDF válida e verifica presença de marcador `/Encrypt` (DRM / senha).
/// O ChessForge NUNCA contorna DRM ou restrições de acesso.
pub fn inspect_pdf_bytes_and_drm(bytes: &[u8]) -> AppResult<(bool, Option<i64>)> {
    if bytes.len() < 8 || !bytes.starts_with(b"%PDF-") {
        return Err("O arquivo fornecido não possui cabeçalho PDF válido (%PDF-).".into());
    }
    if bytes.len() > MAX_PRIVATE_PDF_BYTES {
        return Err("O PDF privado excede o limite local de 64 MiB.".into());
    }
    // Verifica presença do dicionário /Encrypt (indicativo de criptografia/DRM/restrição de acesso)
    let has_encrypt = bytes.windows(8).any(|w| w == b"/Encrypt");
    if has_encrypt {
        return Ok((true, None));
    }

    // Estimativa simples de páginas contando entradas "/Type /Page" (excluindo "/Pages")
    let mut pages = 0i64;
    for i in 0..bytes.len().saturating_sub(11) {
        if &bytes[i..i + 5] == b"/Type" {
            let slice = &bytes[i + 5..(i + 18).min(bytes.len())];
            let s = String::from_utf8_lossy(slice);
            let trimmed = s.trim_start();
            if trimmed.starts_with("/Page") && !trimmed.starts_with("/Pages") {
                pages += 1;
            }
        }
    }
    let page_count = if pages > 0 { Some(pages) } else { Some(1) };
    Ok((false, page_count))
}

fn load_pdf_links(conn: &rusqlite::Connection, pdf_id: &str) -> AppResult<Vec<PrivatePdfLinkView>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, pdf_id, page_number, link_kind, title, content, validated, created_at_ms
             FROM library_private_pdf_links
             WHERE pdf_id = ?1
             ORDER BY page_number ASC, id ASC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![pdf_id], |r| {
            Ok(PrivatePdfLinkView {
                id: r.get(0)?,
                pdf_id: r.get(1)?,
                page_number: r.get(2)?,
                link_kind: r.get(3)?,
                title: r.get(4)?,
                content: r.get(5)?,
                validated: r.get::<_, i64>(6)? != 0,
                created_at_ms: r.get(7)?,
            })
        })
        .map_err(db_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_error)?);
    }
    Ok(out)
}

fn load_private_pdf_by_id(
    conn: &rusqlite::Connection,
    pdf_id: &str,
) -> AppResult<Option<PrivatePdfView>> {
    let row = conn
        .query_row(
            "SELECT id, title, author_label, edition, file_name, local_storage_path, sha256,
                    size_bytes, page_count, is_private, distribution_permission,
                    current_page, bookmarks_json, personal_notes, imported_at_ms
             FROM library_private_pdfs
             WHERE id = ?1",
            params![pdf_id],
            |r| {
                let bm_json: String = r.get(12)?;
                Ok(PrivatePdfView {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    author_label: r.get(2)?,
                    edition: r.get(3)?,
                    file_name: r.get(4)?,
                    local_storage_path: r.get(5)?,
                    sha256: r.get(6)?,
                    size_bytes: r.get(7)?,
                    page_count: r.get(8)?,
                    is_private: r.get::<_, i64>(9)? != 0,
                    distribution_permission: r.get(10)?,
                    current_page: r.get(11)?,
                    bookmarks: serde_json::from_str::<Vec<PrivatePdfBookmark>>(&bm_json)
                        .unwrap_or_default(),
                    personal_notes: r.get(13)?,
                    links: Vec::new(),
                    imported_at_ms: r.get(14)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;

    match row {
        Some(mut view) => {
            view.links = load_pdf_links(conn, &view.id)?;
            Ok(Some(view))
        }
        None => Ok(None),
    }
}

/// Importa um PDF fornecido pelo próprio usuário para o espaço privado estritamente local.
/// Não envia dados a servidores externos, bloqueia PDFs com DRM/criptografia e fixa
/// `is_private = 1` + `distribution_permission = 'private_local_only'`.
pub fn import_private_pdf(
    db_path: &Path,
    req: ImportPrivatePdfRequest,
) -> AppResult<PrivatePdfView> {
    let title = req.title.trim();
    if title.is_empty() {
        return Err("Informe um título para o PDF na sua Biblioteca Privada.".into());
    }
    let file_name = req.file_name.trim();
    if file_name.is_empty() {
        return Err("Nome de arquivo PDF inválido.".into());
    }

    let bytes = if let Some(b64) = req
        .content_base64
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        BASE64
            .decode(b64.trim())
            .map_err(|_| "Conteúdo Base64 do PDF inválido.".to_owned())?
    } else if let Some(src) = req.source_path.as_deref().filter(|s| !s.trim().is_empty()) {
        fs::read(src).map_err(|e| format!("Não foi possível ler o PDF local '{src}': {e}"))?
    } else {
        return Err("Forneça um arquivo PDF local (sourcePath ou contentBase64).".into());
    };

    let (has_drm, page_count) = inspect_pdf_bytes_and_drm(&bytes)?;
    if has_drm {
        return Err(
            "PDF protegido por senha ou DRM (/Encrypt detectado). O ChessForge não contorna DRM nem restrições de acesso."
                .into(),
        );
    }

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let pdf_id = format!("pdf-{}", &digest[..16]);

    let storage_dir = private_pdf_dir(db_path);
    fs::create_dir_all(&storage_dir)
        .map_err(|e| format!("Falha ao preparar pasta privada local de PDFs: {e}"))?;
    let dest_path = storage_dir.join(format!("{digest}.pdf"));
    fs::write(&dest_path, &bytes)
        .map_err(|e| format!("Falha ao gravar cópia local privada do PDF: {e}"))?;

    let conn = connect(db_path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO library_private_pdfs (
            id, title, author_label, edition, file_name, local_storage_path, sha256,
            size_bytes, page_count, has_drm_or_encryption, is_private, distribution_permission,
            current_page, bookmarks_json, personal_notes, imported_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, 1, 'private_local_only', 1, '[]', '', ?10, ?10)
         ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            author_label = excluded.author_label,
            edition = excluded.edition,
            updated_at_ms = excluded.updated_at_ms",
        params![
            pdf_id,
            title,
            req.author_label.trim(),
            req.edition.trim(),
            file_name,
            dest_path.to_string_lossy().as_ref(),
            digest,
            bytes.len() as i64,
            page_count,
            now
        ],
    )
    .map_err(db_error)?;

    load_private_pdf_by_id(&conn, &pdf_id)?
        .ok_or_else(|| "Falha ao recarregar PDF privado após importação.".into())
}

pub fn list_private_pdfs(db_path: &Path) -> AppResult<Vec<PrivatePdfView>> {
    let conn = connect(db_path)?;
    let mut stmt = conn
        .prepare("SELECT id FROM library_private_pdfs ORDER BY updated_at_ms DESC")
        .map_err(db_error)?;
    let ids: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(v) = load_private_pdf_by_id(&conn, &id)? {
            out.push(v);
        }
    }
    Ok(out)
}

pub fn read_private_pdf_base64(db_path: &Path, pdf_id: &str) -> AppResult<String> {
    let conn = connect(db_path)?;
    let path_str: Option<String> = conn
        .query_row(
            "SELECT local_storage_path FROM library_private_pdfs WHERE id = ?1",
            params![pdf_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let local_path = path_str.ok_or_else(|| format!("PDF privado '{pdf_id}' não encontrado."))?;
    let bytes = fs::read(&local_path)
        .map_err(|e| format!("Não foi possível abrir o arquivo local do PDF privado: {e}"))?;
    Ok(BASE64.encode(bytes))
}

pub fn update_private_pdf_state(
    db_path: &Path,
    req: UpdatePrivatePdfStateRequest,
) -> AppResult<PrivatePdfView> {
    let conn = connect(db_path)?;
    let now = now_ms();
    let bm_json = serde_json::to_string(&req.bookmarks).unwrap_or_else(|_| "[]".into());
    let updated = conn
        .execute(
            "UPDATE library_private_pdfs
             SET current_page = ?1, bookmarks_json = ?2, personal_notes = ?3, updated_at_ms = ?4
             WHERE id = ?5",
            params![
                req.current_page.max(1),
                bm_json,
                req.personal_notes.trim(),
                now,
                req.pdf_id
            ],
        )
        .map_err(db_error)?;
    if updated == 0 {
        return Err(format!("PDF privado '{}' não encontrado.", req.pdf_id));
    }
    load_private_pdf_by_id(&conn, &req.pdf_id)?
        .ok_or_else(|| "Falha ao recarregar PDF privado.".into())
}

pub fn add_private_pdf_link(
    db_path: &Path,
    req: AddPrivatePdfLinkRequest,
) -> AppResult<PrivatePdfView> {
    let kind = req.link_kind.trim().to_ascii_lowercase();
    if !matches!(kind.as_str(), "pgn" | "fen" | "exercise" | "note") {
        return Err("Tipo de associação inválido (use pgn, fen, exercise ou note).".into());
    }
    let content = req.content.trim();
    if content.is_empty() {
        return Err("Conteúdo da associação não pode estar vazio.".into());
    }

    // Validação enxadrística obrigatória para FEN / PGN / exercício associado ao PDF privado
    let validated = match kind.as_str() {
        "fen" => {
            validate_fen(content)?;
            true
        }
        "pgn" => {
            verify_and_replay_game_pgn(content)?;
            true
        }
        "exercise" => {
            // Aceita FEN ou PGN no exercício associado
            validate_fen(content).is_ok() || verify_and_replay_game_pgn(content).is_ok()
        }
        _ => true,
    };

    let conn = connect(db_path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO library_private_pdf_links (pdf_id, page_number, link_kind, title, content, validated, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            req.pdf_id,
            req.page_number.max(1),
            kind,
            req.title.trim(),
            content,
            i64::from(validated),
            now
        ],
    )
    .map_err(db_error)?;

    load_private_pdf_by_id(&conn, &req.pdf_id)?
        .ok_or_else(|| "PDF privado não encontrado após vincular item.".into())
}

pub fn delete_private_pdf(db_path: &Path, pdf_id: &str) -> AppResult<()> {
    let conn = connect(db_path)?;
    let path_str: Option<String> = conn
        .query_row(
            "SELECT local_storage_path FROM library_private_pdfs WHERE id = ?1",
            params![pdf_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    conn.execute(
        "DELETE FROM library_private_pdfs WHERE id = ?1",
        params![pdf_id],
    )
    .map_err(db_error)?;
    if let Some(p) = path_str {
        let _ = fs::remove_file(p);
    }
    Ok(())
}
