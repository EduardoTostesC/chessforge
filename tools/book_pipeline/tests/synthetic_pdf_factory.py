"""Fábrica de documentos PDF 100% sintéticos/autorais e de domínio público para testes."""

from __future__ import annotations

import io
from pathlib import Path

from PIL import Image, ImageDraw
from pypdf import PdfReader, PdfWriter
from pypdf.generic import DecodedStreamObject, DictionaryObject, NameObject


def _escape_pdf_text(text: str) -> str:
    # Mantém ASCII/Latin-1 seguro para Type1 Helvetica em streams PDF sintéticos
    latin = text.encode("latin-1", errors="replace").decode("latin-1")
    return latin.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


def add_text_page(writer: PdfWriter, lines: list[str], width: int = 595, height: int = 842) -> None:
    page = writer.add_blank_page(width=width, height=height)
    font_dict = DictionaryObject(
        {
            NameObject("/Type"): NameObject("/Font"),
            NameObject("/Subtype"): NameObject("/Type1"),
            NameObject("/BaseFont"): NameObject("/Helvetica"),
            NameObject("/Encoding"): NameObject("/WinAnsiEncoding"),
        }
    )
    font_ref = writer._add_object(font_dict)
    resources = DictionaryObject(
        {NameObject("/Font"): DictionaryObject({NameObject("/F1"): font_ref})}
    )
    page[NameObject("/Resources")] = resources

    ops = ["BT", "/F1 11 Tf"]
    y = height - 56
    for ln in lines:
        escaped = _escape_pdf_text(ln)
        ops.append(f"1 0 0 1 48 {y} Tm ({escaped}) Tj")
        y -= 18
        if y < 40:
            break
    ops.append("ET")
    stream = DecodedStreamObject()
    stream.set_data("\n".join(ops).encode("latin-1"))
    page[NameObject("/Contents")] = writer._add_object(stream)


def make_chessboard_pil_image(
    size_px: int = 600,
    board_px: int = 320,
    skew_deg: float = 0.0,
    two_boards: bool = False,
) -> Image.Image:
    """Gera página imagem branca com 1 ou 2 tabuleiros 8x8 de alto contraste."""
    height_px = int(size_px * 1.35)
    canvas = Image.new("RGB", (size_px, height_px), color=(255, 255, 255))
    draw = ImageDraw.Draw(canvas)

    def paint_board(ox: int, oy: int, bsize: int) -> None:
        cell = bsize // 8
        for r in range(8):
            for c in range(8):
                fill = (238, 238, 210) if (r + c) % 2 == 0 else (95, 115, 82)
                x0, y0 = ox + c * cell, oy + r * cell
                draw.rectangle([x0, y0, x0 + cell, y0 + cell], fill=fill, outline=(30, 30, 30))
        draw.rectangle([ox, oy, ox + cell * 8, oy + cell * 8], outline=(0, 0, 0), width=3)

    if two_boards:
        paint_board(140, 80, 260)
        paint_board(140, 420, 260)
    else:
        paint_board((size_px - board_px) // 2, 140, board_px)

    if abs(skew_deg) > 0.01:
        # Adiciona linhas guia horizontais longas inclinadas junto ao tabuleiro para teste de deskew
        for y_line in (90, 510, 560, 610):
            draw.line([(60, y_line), (size_px - 60, y_line)], fill=(20, 20, 20), width=3)
        canvas = canvas.rotate(skew_deg, expand=False, fillcolor=(255, 255, 255))

    return canvas


def create_synthetic_study_pdf(target: Path, total_pages: int = 12) -> Path:
    """Cria um livro PDF sintético de 12 páginas combinando texto, PGN, FEN, descritiva e diagramas 8x8."""
    writer = PdfWriter()
    writer.add_metadata(
        {
            "/Title": "Caderno Sintetico de Teste ChessForge",
            "/Author": "Equipe Editorial ChessForge",
            "/Subject": "Testes automatizados do Book Content Processor",
        }
    )

    # Página 1: Capa
    add_text_page(
        writer,
        [
            "CADERNO SINTETICO DE TESTE CHESSFORGE",
            "Obra Autoral de Validacao Tecnica",
            "1",
        ],
    )

    # Página 2: Sumário
    add_text_page(
        writer,
        [
            "Sumario",
            "Capitulo 1 - Partida da Opera (Morphy 1858) ... 3",
            "Capitulo 2 - Estudo de Saavedra (1895) ... 4",
            "Capitulo 3 - Notacao Descritiva Historica ... 5",
            "Capitulo 4 - Diagramas Visuais e Ambiguidade ... 6",
            "2",
        ],
    )

    # Página 3: Partida completa PGN de domínio público (Morphy 1858)
    add_text_page(
        writer,
        [
            "Capitulo 1: Paul Morphy vs Duque de Brunswick e Conde Isouard (Paris, 1858)",
            '[Event "Partida na Opera de Paris"]',
            '[Site "Paris"]',
            '[Date "1858.11.02"]',
            '[White "Paul Morphy"]',
            '[Black "Duque de Brunswick / Conde Isouard"]',
            '[Result "1-0"]',
            "1. e4 e5 2. Nf3 d6 3. d4 Bg4 (3... exd4 4. Nxd4) 4. dxe5 Bxf3 5. Qxf3 dxe5",
            "6. Bc4 Nf6 7. Qb3 Qe7 8. Nc3 c6 9. Bg5 b5 10. Nxb5 cxb5 11. Bxb5+ Nbd7",
            "12. O-O-O Rd8 13. Rxd7 Rxd7 14. Rd1 Qe6 15. Bxd7+ Nxd7 16. Qb8+ Nxb8 17. Rd8# 1-0",
            "3",
        ],
    )

    # Página 4: Exercício com FEN completa de 6 campos (Saavedra 1895 — Domínio Público)
    add_text_page(
        writer,
        [
            "Exercicio 1 - Estudo Classico de Saavedra (1895)",
            "Diagrama 1: Encontre o plano vencedor das Brancas.",
            "FEN: 8/8/1KP5/3r4/8/8/8/k7 w - - 0 1",
            "Resolva sem dicas calculando a subpromocao.",
            "4",
        ],
    )

    # Página 5: Notação descritiva histórica inglesa + FEN parcial sem lado a jogar (ambígua)
    add_text_page(
        writer,
        [
            "Capitulo 3 - Notacao Descritiva e Posicao Incompleta",
            "1. P-K4 P-K4 2. Kt-KB3 Kt-QB3 3. B-B4 B-B4 1/2-1/2",
            "Diagrama 2 (sem turno informado na fonte):",
            "8/8/4k3/8/4P3/4K3/8/8",
            "5",
        ],
    )

    # Páginas 6 a 9: Páginas visuais com tabuleiros 8x8 renderizados (incluindo página inclinada em +3.5°)
    img_pages: list[Image.Image] = [
        make_chessboard_pil_image(skew_deg=3.5, two_boards=True),
        make_chessboard_pil_image(skew_deg=0.0, two_boards=True),
        make_chessboard_pil_image(skew_deg=0.0, two_boards=True),
        make_chessboard_pil_image(skew_deg=0.0, two_boards=False),
    ]
    for img in img_pages:
        buf = io.BytesIO()
        img.save(buf, format="PDF", resolution=100.0)
        buf.seek(0)
        img_reader = PdfReader(buf)
        writer.add_page(img_reader.pages[0])

    # Páginas restantes (10..total_pages): prosa conceitual autoral
    while len(writer.pages) < total_pages:
        pnum = len(writer.pages) + 1
        add_text_page(
            writer,
            [
                f"Secao Conceitual {pnum}",
                "A centralizacao do rei no final depende da ausencia de ameacas de mate.",
                str(pnum),
            ],
        )

    target.parent.mkdir(parents=True, exist_ok=True)
    with target.open("wb") as handle:
        writer.write(handle)
    return target


def create_encrypted_drm_pdf(target: Path) -> Path:
    writer = PdfWriter()
    add_text_page(writer, ["Documento Criptografado de Teste Anti-DRM"])
    writer.encrypt("senha-teste-drm")
    target.parent.mkdir(parents=True, exist_ok=True)
    with target.open("wb") as handle:
        writer.write(handle)
    return target
