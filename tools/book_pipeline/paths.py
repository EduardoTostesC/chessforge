"""Gerenciamento de caminhos, diretórios privados e persistência atômica JSON."""

from __future__ import annotations

import json
import os
import re
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

DEFAULT_PRIVATE_BOOKS_DIR = Path(r"C:\ChessForge-Private\Books")
REPO_ROOT = Path(__file__).resolve().parents[2]
SCHEMAS_DIR = REPO_ROOT / "schemas" / "books"


def utc_now_iso() -> str:
    return datetime.now(UTC).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def resolve_books_dir(explicit_dir: str | Path | None = None) -> Path:
    if explicit_dir:
        return Path(explicit_dir).expanduser().resolve()
    env_dir = os.environ.get("CHESSFORGE_PRIVATE_BOOKS_DIR", "").strip()
    if env_dir:
        return Path(env_dir).expanduser().resolve()
    return DEFAULT_PRIVATE_BOOKS_DIR


class PipelineWorkspace:
    """Estrutura de persistência fora do Git dentro da pasta privada de livros."""

    def __init__(self, books_dir: str | Path | None = None) -> None:
        self.books_dir: Path = resolve_books_dir(books_dir)
        self.pipeline_root: Path = self.books_dir / "_pipeline"
        self.manifests_dir: Path = self.pipeline_root / "manifests"
        self.checkpoints_dir: Path = self.pipeline_root / "checkpoints"
        self.intermediate_dir: Path = self.pipeline_root / "intermediate"
        self.review_dir: Path = self.pipeline_root / "review_queue"
        self.reports_dir: Path = self.pipeline_root / "reports"
        self.exports_dir: Path = self.pipeline_root / "exports"

    def ensure_dirs(self) -> None:
        self.books_dir.mkdir(parents=True, exist_ok=True)
        for folder in (
            self.pipeline_root,
            self.manifests_dir,
            self.checkpoints_dir,
            self.intermediate_dir,
            self.review_dir,
            self.reports_dir,
            self.exports_dir,
        ):
            folder.mkdir(parents=True, exist_ok=True)

    @property
    def inventory_manifest_path(self) -> Path:
        return self.manifests_dir / "inventory_manifest.json"

    @property
    def active_selection_path(self) -> Path:
        return self.manifests_dir / "active_selection.json"

    @property
    def coverage_manifest_path(self) -> Path:
        return self.manifests_dir / "coverage_manifest.json"

    def checkpoint_path(self, doc_id: str) -> Path:
        return self.checkpoints_dir / f"{sanitize_slug(doc_id)}.checkpoint.json"

    def doc_intermediate_dir(self, doc_id: str) -> Path:
        folder = self.intermediate_dir / sanitize_slug(doc_id)
        folder.mkdir(parents=True, exist_ok=True)
        return folder

    def page_result_path(self, doc_id: str, physical_page: int) -> Path:
        return self.doc_intermediate_dir(doc_id) / f"page_{physical_page:04d}.json"

    def positions_path(self, doc_id: str) -> Path:
        return self.doc_intermediate_dir(doc_id) / "positions.json"

    def games_path(self, doc_id: str) -> Path:
        return self.doc_intermediate_dir(doc_id) / "games.json"

    def references_path(self, doc_id: str) -> Path:
        return self.doc_intermediate_dir(doc_id) / "study_references.json"

    def semantic_landmarks_path(self, doc_id: str) -> Path:
        return self.doc_intermediate_dir(doc_id) / "semantic_landmarks.json"

    def review_queue_path(self, doc_id: str) -> Path:
        return self.review_dir / f"{sanitize_slug(doc_id)}_review_queue.json"

    def coverage_report_json_path(self, doc_id: str) -> Path:
        return self.reports_dir / f"{sanitize_slug(doc_id)}_coverage.json"

    def coverage_report_md_path(self, doc_id: str) -> Path:
        return self.reports_dir / f"{sanitize_slug(doc_id)}_coverage.md"


def sanitize_slug(raw: str) -> str:
    lowered = raw.strip().lower()
    cleaned = re.sub(r"[^a-z0-9._-]+", "-", lowered).strip("-")
    return cleaned or "doc"


def atomic_write_json(target: Path, payload: Any) -> None:
    target.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = target.with_suffix(target.suffix + ".tmp")
    text = json.dumps(payload, indent=2, ensure_ascii=False)
    tmp_path.write_text(text + "\n", encoding="utf-8")
    os.replace(tmp_path, target)


def read_json_if_exists(target: Path) -> Any | None:
    if not target.is_file():
        return None
    return json.loads(target.read_text(encoding="utf-8"))


def load_schema(schema_filename: str) -> dict[str, Any]:
    path = SCHEMAS_DIR / schema_filename
    return json.loads(path.read_text(encoding="utf-8"))
