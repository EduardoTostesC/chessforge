"""Testes unitários do motor de regras FIDE, normalizador EN/PT/Descritiva e validador FEN."""

from __future__ import annotations

import pytest

from tools.book_pipeline.chess_rules import (
    AmbiguousMoveError,
    ChessBoard,
    normalize_and_replay_moves,
    validate_fen_record,
)


def test_fide_special_moves_and_illegal_fen_detection() -> None:
    # Posição de en passant e roque
    board = ChessBoard.from_fen("r3k2r/ppp2ppp/8/3pP3/8/8/PPP2PPP/R3K2R w KQkq d6 0 10")
    mv_ep, _ = board.parse_move_token("exd6")
    assert mv_ep.is_en_passant
    assert board.move_to_san(mv_ep) == "exd6"
    board.play(mv_ep)
    assert board.squares[5 * 8 + 3] == "P"
    assert board.squares[4 * 8 + 3] is None

    # Roque maior das pretas
    mv_castle, _ = board.parse_move_token("O-O-O")
    assert mv_castle.is_castling
    board.play(mv_castle)
    assert "k" not in board.castling and "q" not in board.castling

    # FEN ilegal: peão na 8ª fileira
    res_bad_pawn = validate_fen_record("4k3/8/8/8/8/8/8/4K2P w - - 0 1")
    assert res_bad_pawn["validationStatus"] == "rejected_illegal"
    assert res_bad_pawn["fen"] is None

    # FEN ilegal: lado sem a vez já em xeque
    res_bad_check = validate_fen_record("4k3/4R3/8/8/8/8/8/4K3 w - - 0 1")
    assert res_bad_check["validationStatus"] == "rejected_illegal"


def test_algebraic_pt_figurine_and_descriptive_en_pt_normalization() -> None:
    # Algébrica em português + figurinhas Unicode
    pt_seq = "1. e4 e5 2. Cf3 Cc6 3. ♗b5 a6 4. Ba4 Cf6 5. 0-0 Be7"
    rep_pt = normalize_and_replay_moves(pt_seq)
    assert rep_pt["errorReason"] is None
    assert rep_pt["isAmbiguous"] is False
    assert rep_pt["movesSan"] == ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Be7"]

    # Descritiva histórica em inglês
    en_desc = "1. P-K4 P-K4 2. Kt-KB3 Kt-QB3 3. B-B4 B-B4"
    rep_en = normalize_and_replay_moves(en_desc)
    assert rep_en["usedDescriptive"] is True
    assert rep_en["isAmbiguous"] is False
    assert rep_en["movesUci"] == ["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "f8c5"]

    # Descritiva histórica em português
    pt_desc = "1. P-4R P-4R 2. C-3BR C-3BD 3. B-4BD B-4BD"
    rep_pt_desc = normalize_and_replay_moves(pt_desc)
    assert rep_pt_desc["usedDescriptive"] is True
    assert rep_pt_desc["movesUci"] == ["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "f8c5"]


def test_ambiguous_move_and_missing_side_to_move_are_never_invented() -> None:
    # Duas torres brancas (a1 e f1) podem jogar R-Q1 (d1): deve acusar ambiguidade!
    board = ChessBoard.from_fen("4k3/8/8/8/8/8/6K1/R4R2 w - - 0 1")
    with pytest.raises(AmbiguousMoveError):
        board.parse_move_token("R-Q1")

    # FEN impressa apenas com placement (sem turno informado): nunca inventa 'w'!
    partial = validate_fen_record("8/8/4k3/8/4P3/4K3/8/8")
    assert partial["fen"] is None
    assert partial["sideToMove"] == "unknown"
    assert partial["validationStatus"] == "needs_human_review"
    assert "side_to_move" in partial["missingFenFields"]
