"""Extração seletiva de páginas, classificação, correção de rotação OpenCV, diagramas e OCR localizado."""

from __future__ import annotations

import math
import re
from pathlib import Path
from typing import Any

import cv2
import numpy as np
import pypdfium2 as pdfium
from pypdf import PdfReader

from .chess_rules import START_FEN, normalize_and_replay_moves, validate_fen_record

_OCR_INSTANCE: Any | None = None
_OCR_UNAVAILABLE = False


def _get_ocr_engine() -> Any | None:
    global _OCR_INSTANCE, _OCR_UNAVAILABLE
    if _OCR_UNAVAILABLE:
        return None
    if _OCR_INSTANCE is None:
        try:
            from rapidocr_onnxruntime import RapidOCR

            _OCR_INSTANCE = RapidOCR()
        except (ImportError, OSError, RuntimeError, ValueError):
            _OCR_UNAVAILABLE = True
            return None
    return _OCR_INSTANCE


def run_localized_ocr(crop_bgr: np.ndarray) -> str:
    """Executa OCR localizado apenas em recorte pequeno (legenda/cabeçalho/página escaneada)."""
    if crop_bgr.size == 0:
        return ""
    engine = _get_ocr_engine()
    if engine is None:
        return ""
    try:
        result, _ = engine(crop_bgr)
        if not result:
            return ""
        lines = [str(item[1]).strip() for item in result if len(item) >= 2 and item[1]]
        return " ".join(lines).strip()
    except (OSError, RuntimeError, ValueError, TypeError):
        return ""


FEN_FULL_RE = re.compile(
    r"\b([rnbqkpRNBQKP1-8]{1,8}(?:/[rnbqkpRNBQKP1-8]{1,8}){7}"
    r"(?:\s+[wb](?:\s+(?:K?Q?k?q?|-)\s+(?:[a-h][36]|-)(?:\s+\d+\s+\d+)?)?)?)\b"
)

PGN_BLOCK_RE = re.compile(
    r"((?:\[\w+\s+\"[^\"]*\"\]\s*)+[\s\S]*?(?:1-0|0-1|1/2-1/2|\*))",
    re.MULTILINE,
)

INLINE_GAME_RE = re.compile(
    r"(\b1\.\s*(?:[KQRBNDTCR]?[a-h]?[1-8]?x?[a-h][1-8]|O-O(?:-O)?|[PCBTDRNKT]{1,2}-[KQRNBTDCR]{1,2}[1-8])"
    r"[\s\S]{12,1200}?(?:1-0|0-1|1/2-1/2|\n\s*\n|$))"
)

DIAGRAM_LABEL_RE = re.compile(
    r"\b(?:Diagrama|Diagram|Diag\.|Figura|Fig\.|Posição|Position)\s*[:#.]?\s*([0-9A-Za-z.-]+)",
    re.IGNORECASE,
)

PRINTED_PAGE_FOOTER_RE = re.compile(r"^\s*(?:pág\.?\s*|p\.?\s*)?([ivxlcdmIVXLCDM]+|\d{1,4})\s*$")


def extract_printed_page_label(reader: PdfReader, page_idx0: int, page_text: str) -> str | None:
    """Obtém o rótulo da página impressa sem inventá-lo quando ausente."""
    try:
        labels = getattr(reader, "page_labels", None)
        if labels and 0 <= page_idx0 < len(labels):
            lbl = str(labels[page_idx0]).strip()
            # pypdf retorna str(idx+1) por padrão quando /PageLabels não existe; checa /PageLabels real
            root = reader.trailer.get("/Root", {})
            if hasattr(root, "get_object"):
                root = root.get_object()
            if "/PageLabels" in root and lbl:
                return lbl
    except (KeyError, TypeError, AttributeError, ValueError, IndexError):
        lbl = ""

    lines = [ln.strip() for ln in page_text.splitlines() if ln.strip()]
    if lines:
        for candidate in (lines[0], lines[-1]):
            if len(candidate) <= 12:
                m = PRINTED_PAGE_FOOTER_RE.match(candidate)
                if m:
                    return m.group(1)
    return None


def estimate_and_correct_rotation(image_bgr: np.ndarray) -> tuple[np.ndarray, float]:
    """Estima inclinação residual (deskew) via HoughLinesP e corrige entre 0.5° e 15°."""
    gray = cv2.cvtColor(image_bgr, cv2.COLOR_BGR2GRAY)
    edges = cv2.Canny(gray, 60, 160, apertureSize=3)
    lines = cv2.HoughLinesP(
        edges,
        1.0,
        np.pi / 180.0,
        threshold=80,
        minLineLength=max(40, image_bgr.shape[1] // 8),
        maxLineGap=10,
    )
    if lines is None or len(lines) == 0:
        return image_bgr, 0.0

    angles: list[float] = []
    for entry in lines.reshape(-1, 4):
        x1, y1, x2, y2 = int(entry[0]), int(entry[1]), int(entry[2]), int(entry[3])
        dx = x2 - x1
        dy = y2 - y1
        if dx == 0 and dy == 0:
            continue
        deg = math.degrees(math.atan2(dy, dx))
        # Normaliza perto de 0° (linhas horizontais) ou ±90° (linhas verticais)
        if -20.0 <= deg <= 20.0:
            angles.append(deg)
        elif 70.0 <= abs(deg) <= 110.0:
            vert_dev = deg - 90.0 if deg > 0 else deg + 90.0
            if -20.0 <= vert_dev <= 20.0:
                angles.append(vert_dev)

    if len(angles) < 4:
        return image_bgr, 0.0

    median_deg = float(np.median(angles))
    if abs(median_deg) < 0.5 or abs(median_deg) > 15.0:
        return image_bgr, 0.0

    h, w = image_bgr.shape[:2]
    center = (w / 2.0, h / 2.0)
    rot_mat = cv2.getRotationMatrix2D(center, median_deg, 1.0)
    corrected = cv2.warpAffine(
        image_bgr,
        rot_mat,
        (w, h),
        flags=cv2.INTER_LINEAR,
        borderMode=cv2.BORDER_REPLICATE,
    )
    return corrected, round(float(median_deg), 2)


def _score_8x8_checkerboard(gray_roi: np.ndarray) -> float:
    """Mede regularidade de grade 8x8 alternada (casas claras/escuras e linhas internas)."""
    resized = cv2.resize(gray_roi, (160, 160), interpolation=cv2.INTER_AREA)
    cell = 20
    means = np.zeros((8, 8), dtype=np.float32)
    for r in range(8):
        for c in range(8):
            # Usa miolo central da casa para reduzir interferência da borda
            patch = resized[r * cell + 4 : (r + 1) * cell - 4, c * cell + 4 : (c + 1) * cell - 4]
            means[r, c] = float(np.mean(patch))

    parity_a: list[float] = []
    parity_b: list[float] = []
    for r in range(8):
        for c in range(8):
            if (r + c) % 2 == 0:
                parity_a.append(float(means[r, c]))
            else:
                parity_b.append(float(means[r, c]))

    contrast = abs(float(np.mean(parity_a)) - float(np.mean(parity_b))) / 255.0

    # Verifica também picos periódicos de gradiente nas divisórias 1..7
    gx = np.mean(np.abs(cv2.Sobel(resized, cv2.CV_32F, 1, 0, ksize=3)), axis=0)
    gy = np.mean(np.abs(cv2.Sobel(resized, cv2.CV_32F, 0, 1, ksize=3)), axis=1)
    grid_boundaries = [k * cell for k in range(1, 8)]
    peak_energy = 0.0
    for b in grid_boundaries:
        peak_energy += float(np.max(gx[max(0, b - 2) : b + 3])) + float(
            np.max(gy[max(0, b - 2) : b + 3])
        )
    mean_energy = float(np.mean(gx) + np.mean(gy)) + 1e-5
    periodicity = min(1.0, (peak_energy / (7.0 * mean_energy)) / 3.5)

    return round(min(1.0, 0.55 * min(1.0, contrast * 3.2) + 0.45 * periodicity), 3)


def detect_visual_diagrams_cv(
    image_bgr: np.ndarray, page_text: str, run_ocr_on_captions: bool = True
) -> list[dict[str, Any]]:
    """Localiza regiões quadradas com padrão de tabuleiro 8x8 na página renderizada."""
    h, w = image_bgr.shape[:2]
    min_side = max(72, int(min(h, w) * 0.14))
    max_side = int(min(h, w) * 0.92)

    gray = cv2.cvtColor(image_bgr, cv2.COLOR_BGR2GRAY)
    blur = cv2.GaussianBlur(gray, (3, 3), 0)
    thresh = cv2.adaptiveThreshold(
        blur, 255, cv2.ADAPTIVE_THRESH_GAUSSIAN_C, cv2.THRESH_BINARY_INV, 15, 4
    )
    contours, _ = cv2.findContours(thresh, cv2.RETR_LIST, cv2.CHAIN_APPROX_SIMPLE)

    candidates: list[tuple[float, int, int, int, int]] = []
    for cnt in contours:
        x, y, cw, ch = cv2.boundingRect(cnt)
        if cw < min_side or ch < min_side or cw > max_side or ch > max_side:
            continue
        aspect = cw / float(ch)
        if not (0.88 <= aspect <= 1.13):
            continue
        roi = gray[y : y + ch, x : x + cw]
        score = _score_8x8_checkerboard(roi)
        if score >= 0.42:
            candidates.append((score, x, y, cw, ch))

    # Non-maximum suppression simples por IoU
    candidates.sort(key=lambda item: (item[0], item[3] * item[4]), reverse=True)
    kept: list[dict[str, Any]] = []
    for score, x, y, cw, ch in candidates:
        overlaps = False
        for prev in kept:
            px, py, pw, ph = prev["_px"]
            ix1, iy1 = max(x, px), max(y, py)
            ix2, iy2 = min(x + cw, px + pw), min(y + ch, py + ph)
            inter = max(0, ix2 - ix1) * max(0, iy2 - iy1)
            union = cw * ch + pw * ph - inter
            if union > 0 and (inter / union) > 0.35:
                overlaps = True
                break
        if overlaps:
            continue

        caption_text = ""
        if run_ocr_on_captions and not page_text.strip():
            cap_y0 = max(0, y - int(ch * 0.16))
            cap_y1 = min(h, y + ch + int(ch * 0.20))
            cap_x0 = max(0, x - int(cw * 0.08))
            cap_x1 = min(w, x + cw + int(cw * 0.08))
            header_crop = image_bgr[cap_y0:y, cap_x0:cap_x1]
            footer_crop = image_bgr[y + ch : cap_y1, cap_x0:cap_x1]
            ocr_parts = [run_localized_ocr(header_crop), run_localized_ocr(footer_crop)]
            caption_text = " ".join(p for p in ocr_parts if p).strip()

        kept.append(
            {
                "bboxNorm": [
                    round(x / w, 4),
                    round(y / h, 4),
                    round((x + cw) / w, 4),
                    round((y + ch) / h, 4),
                ],
                "gridConfidence": score,
                "captionOcr": caption_text,
                "_px": (x, y, cw, ch),
            }
        )

    for item in kept:
        item.pop("_px", None)
    return kept


def infer_side_to_move_from_context(context_text: str) -> str:
    lowered = context_text.lower()
    white_patterns = (
        "brancas jogam",
        "jogam as brancas",
        "vez das brancas",
        "white to play",
        "white to move",
        "1.",
    )
    black_patterns = (
        "pretas jogam",
        "negras jogam",
        "jogam as pretas",
        "jogam as negras",
        "vez das pretas",
        "black to play",
        "black to move",
        "1...",
    )
    has_w = any(pat in lowered for pat in white_patterns if pat != "1.")
    has_b = any(pat in lowered for pat in black_patterns if pat != "1...")
    if has_w and not has_b:
        return "w"
    if has_b and not has_w:
        return "b"
    return "unknown"


def classify_page(
    *,
    physical_page: int,
    text: str,
    visual_diagrams_count: int,
    fen_matches_count: int,
    games_count: int,
    move_tokens_estimate: int,
) -> str:
    lowered = text.lower()
    total_diags = max(visual_diagrams_count, fen_matches_count)
    if physical_page <= 2 and len(text.strip()) < 350 and total_diags == 0:
        return "cover_or_frontmatter"
    if any(k in lowered for k in ("sumário", "índice", "table of contents", "contents")) and (
        text.count("...") >= 3 or len(re.findall(r"\b\d{1,3}\s*$", text, re.MULTILINE)) >= 4
    ):
        return "toc_or_index"
    if any(k in lowered for k in ("exercício", "exercise", "encontre o melhor", "resolva")) and (
        total_diags >= 1 or move_tokens_estimate >= 2
    ):
        return "exercise_sheet"
    if total_diags >= 2:
        return "diagram_heavy"
    if games_count >= 1 or move_tokens_estimate >= 10:
        return "annotated_game" if total_diags == 0 else "mixed_study"
    if total_diags == 1:
        return "mixed_study"
    return "conceptual_prose"


def extract_single_page(
    pdf_path: Path,
    reader: PdfReader,
    pdfium_doc: pdfium.PdfDocument,
    *,
    doc_record: dict[str, Any],
    physical_page: int,
    render_dpi: int = 150,
) -> dict[str, Any]:
    """Extrai, classifica e reconstrói elementos enxadrísticos de uma única página física."""
    idx0 = physical_page - 1
    pdfium_page = pdfium_doc[idx0]
    text_page = pdfium_page.get_textpage()
    raw_text = text_page.get_text_range() or ""
    text_page.close()

    # Renderiza página via PDFium para detecção visual de diagramas, rotação e OCR localizado
    scale = max(72, render_dpi) / 72.0
    bitmap = pdfium_page.render(scale=scale)
    pil_img = bitmap.to_pil()
    rgb_arr = np.array(pil_img)
    bgr_arr = cv2.cvtColor(rgb_arr, cv2.COLOR_RGB2BGR)
    pdfium_page.close()

    corrected_bgr, rotation_deg = estimate_and_correct_rotation(bgr_arr)

    ocr_used = False
    effective_text = raw_text
    if len(raw_text.strip()) < 20:
        ocr_text = run_localized_ocr(corrected_bgr)
        if ocr_text:
            effective_text = ocr_text
            ocr_used = True

    printed_page = extract_printed_page_label(reader, idx0, effective_text)
    visual_diagrams = detect_visual_diagrams_cv(
        corrected_bgr, effective_text, run_ocr_on_captions=True
    )

    # Identificação de título de seção aproximado (primeira linha curta em destaque)
    lines = [ln.strip() for ln in effective_text.splitlines() if ln.strip()]
    section_title = lines[0][:120] if lines else f"Página {physical_page}"

    # 1) Extração de FENs explícitas no texto/legendas
    fen_matches: list[str] = []
    for match in FEN_FULL_RE.finditer(effective_text):
        cand = match.group(1).strip()
        if cand.count("/") == 7 and cand not in fen_matches:
            fen_matches.append(cand)

    # 2) Identificação de partidas PGN ou sequências de lances (algébrica / descritiva)
    games_extracted: list[dict[str, Any]] = []
    variants_total = 0

    for pgn_m in PGN_BLOCK_RE.finditer(effective_text):
        block = pgn_m.group(1)
        headers = dict(re.findall(r'\[(\w+)\s+"([^"]*)"\]', block))
        setup_fen = headers.get("FEN", START_FEN) if headers.get("SetUp") == "1" else START_FEN
        body = re.sub(r'\[\w+\s+"[^"]*"\]', " ", block)
        replayed = normalize_and_replay_moves(body, start_fen=setup_fen)
        variants_total += int(replayed["variantsDetected"])
        if replayed["pliesCount"] >= 2 or replayed["isAmbiguous"]:
            games_extracted.append(
                {
                    "gameCode": f"{doc_record['docId']}-p{physical_page}-g{len(games_extracted)+1}",
                    "physicalPage": physical_page,
                    "printedPage": printed_page,
                    "headers": headers,
                    "replay": replayed,
                }
            )

    if not games_extracted:
        for inline_m in INLINE_GAME_RE.finditer(effective_text):
            seq_text = inline_m.group(1)
            replayed = normalize_and_replay_moves(seq_text, start_fen=START_FEN)
            variants_total += int(replayed["variantsDetected"])
            if replayed["pliesCount"] >= 2 or replayed["isAmbiguous"]:
                games_extracted.append(
                    {
                        "gameCode": f"{doc_record['docId']}-p{physical_page}-seq{len(games_extracted)+1}",
                        "physicalPage": physical_page,
                        "printedPage": printed_page,
                        "headers": {},
                        "replay": replayed,
                    }
                )

    # 3) Construção de registros de posição validados conforme schemas/books/extracted-position.schema.json
    positions: list[dict[str, Any]] = []
    diag_labels = [m.group(1) for m in DIAGRAM_LABEL_RE.finditer(effective_text)]

    def base_permissions() -> dict[str, Any]:
        perm = doc_record.get("defaultPermission", "private_local_only")
        is_public = perm in ("public_domain_verified", "authorized_pack", "original_chessforge")
        mapped_level = "public_with_attribution" if is_public else "private_local_only"
        return {
            "permissionLevel": mapped_level,
            "licenseLabel": (
                "Domínio público / Autorizado"
                if is_public
                else "Uso pessoal local (PDF privado — vedada redistribuição)"
            ),
            "allowPublicExport": is_public,
            "allowAuthorQuote": is_public,
            "copyrightNote": (
                "Extraído localmente para leitura acompanhada; não exportar texto protegido."
                if not is_public
                else "Fonte autorizada para empacotamento."
            ),
        }

    # 3a) Posições provenientes de FENs explícitas no documento
    for idx_fen, raw_fen in enumerate(fen_matches):
        parts = raw_fen.split()
        explicit_turn = len(parts) >= 2
        explicit_castling = len(parts) >= 4
        explicit_ep = len(parts) >= 4
        explicit_clocks = len(parts) == 6

        # Se apenas placement de 1 campo, tenta verificar se há menção textual clara de turno
        inferred_turn = infer_side_to_move_from_context(effective_text)
        if len(parts) == 1 and inferred_turn in ("w", "b"):
            val = validate_fen_record(
                f"{parts[0]} {inferred_turn}",
                explicit_turn=True,
                explicit_castling=False,
                explicit_ep=False,
                explicit_clocks=False,
            )
            val["missingFenFields"].insert(0, "side_to_move_from_caption")
        else:
            val = validate_fen_record(
                raw_fen,
                explicit_turn=explicit_turn,
                explicit_castling=explicit_castling,
                explicit_ep=explicit_ep,
                explicit_clocks=explicit_clocks,
            )

        diag_id = (
            f"diag-{diag_labels[idx_fen]}"
            if idx_fen < len(diag_labels)
            else f"p{physical_page}-fen-{idx_fen+1}"
        )
        bbox = (
            visual_diagrams[idx_fen]["bboxNorm"] if idx_fen < len(visual_diagrams) else None
        )
        positions.append(
            {
                "positionId": f"{doc_record['docId']}-p{physical_page}-pos{len(positions)+1}",
                "documentRef": {
                    "docId": doc_record["docId"],
                    "fileName": doc_record["fileName"],
                    "documentSha256": doc_record["sha256"],
                    "sectionTitle": section_title,
                },
                "physicalPage": physical_page,
                "printedPage": printed_page,
                "sourceDiagram": {
                    "diagramId": diag_id,
                    "extractionMethod": "ocr_assisted" if ocr_used else "fen_text",
                    "bboxNorm": bbox,
                    "rotationAppliedDeg": rotation_deg,
                    "captionRaw": effective_text[:240].strip(),
                },
                "fen": val["fen"],
                "sideToMove": val["sideToMove"],
                "confidence": {
                    "score": val["confidenceScore"],
                    "level": val["confidenceLevel"],
                },
                "validationStatus": val["validationStatus"],
                "knownHistory": {
                    "movesUci": [],
                    "movesSan": [],
                    "explicitCastling": explicit_castling,
                    "explicitEnPassant": explicit_ep,
                    "explicitClocks": explicit_clocks,
                    "missingFenFields": val["missingFenFields"],
                },
                "permissions": base_permissions(),
                "stockfishAnalysis": None,
                "reviewReasons": val["reviewReasons"],
            }
        )

    # 3b) Posições reconstruídas de partidas/sequências normalizadas
    for g_idx, game in enumerate(games_extracted):
        rep = game["replay"]
        reasons: list[str] = []
        if rep["isAmbiguous"]:
            reasons.append(rep["ambiguousReason"] or "Sequência ambígua requer revisão.")
        if rep["errorReason"]:
            reasons.append(f"Interrompido em token inválido: {rep['errorReason']}")
        if rep["usedDescriptive"]:
            reasons.append(
                "Convertido de notação descritiva histórica; requer confirmação humana."
            )

        is_clean = not rep["isAmbiguous"] and not rep["errorReason"] and not rep["usedDescriptive"]
        final_fen = rep["finalFen"] if rep["pliesCount"] > 0 and not rep["isAmbiguous"] else None
        side_after = final_fen.split()[1] if final_fen else "unknown"

        positions.append(
            {
                "positionId": f"{doc_record['docId']}-p{physical_page}-pos{len(positions)+1}",
                "documentRef": {
                    "docId": doc_record["docId"],
                    "fileName": doc_record["fileName"],
                    "documentSha256": doc_record["sha256"],
                    "sectionTitle": section_title,
                },
                "physicalPage": physical_page,
                "printedPage": printed_page,
                "sourceDiagram": {
                    "diagramId": game["gameCode"],
                    "extractionMethod": "notation_replay"
                    if rep["usedDescriptive"]
                    else "pgn_replay",
                    "bboxNorm": None,
                    "rotationAppliedDeg": rotation_deg,
                    "captionRaw": str(game["headers"].get("Event", ""))[:200],
                },
                "fen": final_fen,
                "sideToMove": side_after,
                "confidence": {
                    "score": 0.96 if is_clean else 0.62,
                    "level": "verified" if is_clean else "medium",
                },
                "validationStatus": "verified_legal" if is_clean else "needs_human_review",
                "knownHistory": {
                    "movesUci": rep["movesUci"],
                    "movesSan": rep["movesSan"],
                    "explicitCastling": True,
                    "explicitEnPassant": True,
                    "explicitClocks": True,
                    "missingFenFields": [],
                },
                "permissions": base_permissions(),
                "stockfishAnalysis": None,
                "reviewReasons": reasons,
            }
        )

    # 3c) Diagramas visuais detectados por visão computacional sem FEN textual correspondente:
    # NUNCA inventa peças; registra caixa delimitadora e encaminha à fila de revisão!
    if len(visual_diagrams) > len(fen_matches):
        for extra_idx in range(len(fen_matches), len(visual_diagrams)):
            vdiag = visual_diagrams[extra_idx]
            cap_raw = vdiag.get("captionOcr") or section_title
            inferred_side = infer_side_to_move_from_context(cap_raw + "\n" + effective_text)
            diag_id = (
                f"diag-{diag_labels[extra_idx]}"
                if extra_idx < len(diag_labels)
                else f"p{physical_page}-cv-{extra_idx+1}"
            )
            positions.append(
                {
                    "positionId": f"{doc_record['docId']}-p{physical_page}-pos{len(positions)+1}",
                    "documentRef": {
                        "docId": doc_record["docId"],
                        "fileName": doc_record["fileName"],
                        "documentSha256": doc_record["sha256"],
                        "sectionTitle": section_title,
                    },
                    "physicalPage": physical_page,
                    "printedPage": printed_page,
                    "sourceDiagram": {
                        "diagramId": diag_id,
                        "extractionMethod": "vision_board_cv",
                        "bboxNorm": vdiag["bboxNorm"],
                        "rotationAppliedDeg": rotation_deg,
                        "captionRaw": cap_raw[:240],
                    },
                    "fen": None,
                    "sideToMove": inferred_side,
                    "confidence": {
                        "score": float(vdiag["gridConfidence"]),
                        "level": "low_ambiguous",
                    },
                    "validationStatus": "needs_human_review",
                    "knownHistory": {
                        "movesUci": [],
                        "movesSan": [],
                        "explicitCastling": False,
                        "explicitEnPassant": False,
                        "explicitClocks": False,
                        "missingFenFields": [
                            "piece_identities_require_verification",
                            "castling_rights",
                            "en_passant_target",
                            "move_counters",
                            "repetition_history",
                        ],
                    },
                    "permissions": base_permissions(),
                    "stockfishAnalysis": None,
                    "reviewReasons": [
                        "Diagrama gráfico 8x8 detectado por OpenCV sem FEN/PGN determinístico associado; encaminhado para confirmação humana sem inventar peças."
                    ],
                }
            )

    move_token_est = sum(g["replay"]["pliesCount"] for g in games_extracted)
    classification = classify_page(
        physical_page=physical_page,
        text=effective_text,
        visual_diagrams_count=len(visual_diagrams),
        fen_matches_count=len(fen_matches),
        games_count=len(games_extracted),
        move_tokens_estimate=move_token_est,
    )

    return {
        "docId": doc_record["docId"],
        "physicalPage": physical_page,
        "printedPage": printed_page,
        "pageClass": classification,
        "sectionTitle": section_title,
        "charCount": len(effective_text),
        "ocrUsed": ocr_used,
        "rotationAppliedDeg": rotation_deg,
        "visualDiagramsCount": len(visual_diagrams),
        "fenMatchesCount": len(fen_matches),
        "variantsDetected": variants_total,
        "games": games_extracted,
        "positions": positions,
    }
