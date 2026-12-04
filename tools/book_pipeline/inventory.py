"""Inventário técnico de PDFs: SHA-256 streaming, anti-DRM, duplicatas e metadados."""

from __future__ import annotations

import hashlib
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import jsonschema
from pypdf import PdfReader
from pypdf.errors import PyPdfError

from .paths import (
    PipelineWorkspace,
    atomic_write_json,
    load_schema,
    sanitize_slug,
    utc_now_iso,
)

STREAM_CHUNK_BYTES = 64 * 1024


def compute_file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while True:
            chunk = handle.read(STREAM_CHUNK_BYTES)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def has_raw_encrypt_marker(path: Path) -> bool:
    """Detecta dicionário /Encrypt nos primeiros e últimos 64 KiB sem carregar o PDF inteiro."""
    size = path.stat().st_size
    with path.open("rb") as handle:
        head = handle.read(min(size, STREAM_CHUNK_BYTES))
        tail = b""
        if size > STREAM_CHUNK_BYTES:
            handle.seek(max(0, size - STREAM_CHUNK_BYTES))
            tail = handle.read(STREAM_CHUNK_BYTES)
    sample = head + b"\n" + tail
    return b"/Encrypt" in sample


def check_pdf_header(path: Path) -> bool:
    with path.open("rb") as handle:
        prefix = handle.read(1024)
    return b"%PDF-" in prefix


def make_doc_id(stem: str, sha256_hex: str) -> str:
    slug = sanitize_slug(stem)[:42]
    return f"{slug}-{sha256_hex[:8]}"


def _clean_meta_str(val: Any) -> str:
    if val is None:
        return ""
    return str(val).strip()[:300]


def inspect_single_pdf(path: Path, books_root: Path) -> dict[str, Any]:
    stat = path.stat()
    sha256 = compute_file_sha256(path)
    doc_id = make_doc_id(path.stem, sha256)
    modified_utc = (
        datetime.fromtimestamp(stat.st_mtime, tz=UTC)
        .replace(microsecond=0)
        .isoformat()
        .replace("+00:00", "Z")
    )
    rel_path = str(path.relative_to(books_root)).replace("\\", "/")

    empty_meta = {
        "title": "",
        "author": "",
        "subject": "",
        "creator": "",
        "producer": "",
        "hasPageLabels": False,
        "hasOutlines": False,
    }

    if stat.st_size == 0:
        return {
            "docId": doc_id,
            "fileName": path.name,
            "relativePath": rel_path,
            "sizeBytes": 0,
            "modifiedAtUtc": modified_utc,
            "sha256": sha256,
            "integrityStatus": "empty_pdf",
            "isEncryptedDrm": False,
            "duplicateOfDocId": None,
            "pageCount": 0,
            "pdfMetadata": empty_meta,
            "defaultPermission": "private_local_only",
            "integrityNotes": ["Arquivo vazio (0 bytes)."],
        }

    if not check_pdf_header(path):
        return {
            "docId": doc_id,
            "fileName": path.name,
            "relativePath": rel_path,
            "sizeBytes": stat.st_size,
            "modifiedAtUtc": modified_utc,
            "sha256": sha256,
            "integrityStatus": "corrupted_pdf",
            "isEncryptedDrm": False,
            "duplicateOfDocId": None,
            "pageCount": 0,
            "pdfMetadata": empty_meta,
            "defaultPermission": "private_local_only",
            "integrityNotes": ["Cabeçalho %PDF- ausente ou inválido."],
        }

    raw_encrypt = has_raw_encrypt_marker(path)
    try:
        reader = PdfReader(str(path), strict=False)
        is_encrypted = bool(reader.is_encrypted or raw_encrypt)
        if is_encrypted:
            return {
                "docId": doc_id,
                "fileName": path.name,
                "relativePath": rel_path,
                "sizeBytes": stat.st_size,
                "modifiedAtUtc": modified_utc,
                "sha256": sha256,
                "integrityStatus": "encrypted_drm_blocked",
                "isEncryptedDrm": True,
                "duplicateOfDocId": None,
                "pageCount": 0,
                "pdfMetadata": empty_meta,
                "defaultPermission": "private_local_only",
                "integrityNotes": [
                    "PDF protegido por criptografia/DRM (/Encrypt). Bloqueado conforme política anti-DRM."
                ],
            }

        page_count = len(reader.pages)
        meta = reader.metadata
        root_obj = reader.trailer.get("/Root", {})
        has_page_labels = False
        has_outlines = False
        try:
            if hasattr(root_obj, "get_object"):
                root_obj = root_obj.get_object()
            has_page_labels = "/PageLabels" in root_obj
            has_outlines = "/Outlines" in root_obj
        except (PyPdfError, KeyError, TypeError, AttributeError, ValueError):
            has_page_labels = False
            has_outlines = False

        pdf_meta = {
            "title": _clean_meta_str(getattr(meta, "title", "") if meta else ""),
            "author": _clean_meta_str(getattr(meta, "author", "") if meta else ""),
            "subject": _clean_meta_str(getattr(meta, "subject", "") if meta else ""),
            "creator": _clean_meta_str(getattr(meta, "creator", "") if meta else ""),
            "producer": _clean_meta_str(getattr(meta, "producer", "") if meta else ""),
            "hasPageLabels": has_page_labels,
            "hasOutlines": has_outlines,
        }
        status = "valid_pdf" if page_count > 0 else "empty_pdf"
        notes: list[str] = []
        if page_count == 0:
            notes.append("Documento PDF sem páginas legíveis.")
        return {
            "docId": doc_id,
            "fileName": path.name,
            "relativePath": rel_path,
            "sizeBytes": stat.st_size,
            "modifiedAtUtc": modified_utc,
            "sha256": sha256,
            "integrityStatus": status,
            "isEncryptedDrm": False,
            "duplicateOfDocId": None,
            "pageCount": page_count,
            "pdfMetadata": pdf_meta,
            "defaultPermission": "private_local_only",
            "integrityNotes": notes,
        }
    except (PyPdfError, OSError, ValueError, KeyError, TypeError, OverflowError) as exc:
        if raw_encrypt:
            return {
                "docId": doc_id,
                "fileName": path.name,
                "relativePath": rel_path,
                "sizeBytes": stat.st_size,
                "modifiedAtUtc": modified_utc,
                "sha256": sha256,
                "integrityStatus": "encrypted_drm_blocked",
                "isEncryptedDrm": True,
                "duplicateOfDocId": None,
                "pageCount": 0,
                "pdfMetadata": empty_meta,
                "defaultPermission": "private_local_only",
                "integrityNotes": ["PDF criptografado (/Encrypt) recusado pela política anti-DRM."],
            }
        return {
            "docId": doc_id,
            "fileName": path.name,
            "relativePath": rel_path,
            "sizeBytes": stat.st_size,
            "modifiedAtUtc": modified_utc,
            "sha256": sha256,
            "integrityStatus": "corrupted_pdf",
            "isEncryptedDrm": False,
            "duplicateOfDocId": None,
            "pageCount": 0,
            "pdfMetadata": empty_meta,
            "defaultPermission": "private_local_only",
            "integrityNotes": [f"Falha estrutural ao abrir PDF: {type(exc).__name__}: {exc}"],
        }


def run_inventory(workspace: PipelineWorkspace) -> dict[str, Any]:
    """Executa inventário técnico completo sem carregar o texto integral dos livros."""
    workspace.ensure_dirs()
    pdf_files = sorted(
        [
            p
            for p in workspace.books_dir.rglob("*")
            if p.is_file()
            and p.suffix.lower() == ".pdf"
            and "_pipeline" not in p.parts
        ],
        key=lambda item: str(item).lower(),
    )

    seen_sha_to_doc: dict[str, str] = {}
    documents: list[dict[str, Any]] = []
    duplicate_count = 0
    valid_count = 0
    encrypted_count = 0
    corrupted_count = 0

    for pdf_path in pdf_files:
        record = inspect_single_pdf(pdf_path, workspace.books_dir)
        sha = record["sha256"]
        if sha in seen_sha_to_doc:
            record["duplicateOfDocId"] = seen_sha_to_doc[sha]
            record["integrityNotes"].append(
                f"Duplicata binária exata (SHA-256 idêntico) de {seen_sha_to_doc[sha]}."
            )
            duplicate_count += 1
        else:
            seen_sha_to_doc[sha] = record["docId"]

        if record["integrityStatus"] == "valid_pdf":
            valid_count += 1
        elif record["integrityStatus"] == "encrypted_drm_blocked":
            encrypted_count += 1
        else:
            corrupted_count += 1

        documents.append(record)

    manifest: dict[str, Any] = {
        "schemaVersion": "cf-book-inventory-v1",
        "generatedAtUtc": utc_now_iso(),
        "booksRootDir": str(workspace.books_dir),
        "totalFilesScanned": len(documents),
        "validPdfCount": valid_count,
        "duplicateFilesCount": duplicate_count,
        "encryptedBlockedCount": encrypted_count,
        "corruptedCount": corrupted_count,
        "documents": documents,
    }

    jsonschema.validate(instance=manifest, schema=load_schema("book-inventory.schema.json"))
    atomic_write_json(workspace.inventory_manifest_path, manifest)

    # Também grava resumo compacto Markdown na pasta privada
    lines = [
        "# Relatório Técnico de Inventário Privado",
        "",
        f"- **Gerado em:** `{manifest['generatedAtUtc']}`",
        f"- **Diretório privado:** `{manifest['booksRootDir']}`",
        f"- **PDFs escaneados:** `{manifest['totalFilesScanned']}`",
        f"- **Válidos:** `{valid_count}` | **Duplicatas SHA-256:** `{duplicate_count}` | **Bloqueados DRM:** `{encrypted_count}` | **Corrompidos/Vazios:** `{corrupted_count}`",
        "",
    ]
    if documents:
        lines.extend(
            [
                "| Doc ID | Arquivo | Páginas | Tamanho (KiB) | Status | Duplicata de |",
                "| --- | --- | ---: | ---: | --- | --- |",
            ]
        )
        for doc in documents:
            kib = doc["sizeBytes"] / 1024.0
            dup = doc["duplicateOfDocId"] or "—"
            lines.append(
                f"| `{doc['docId']}` | `{doc['fileName']}` | {doc['pageCount']} | {kib:.1f} | `{doc['integrityStatus']}` | {dup} |"
            )
    else:
        lines.append("_Nenhum arquivo `.pdf` encontrado na pasta privada no momento da varredura._")

    (workspace.reports_dir / "inventory_summary.md").write_text(
        "\n".join(lines) + "\n", encoding="utf-8"
    )
    return manifest
