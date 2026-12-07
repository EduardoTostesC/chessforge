"""Motor puro de regras FIDE, normalizador de notação (EN/PT/Figurinhas/Descritiva) e validador PGN/FEN.

100% autoral para o ChessForge, sem dependência de bibliotecas GPL (substitui python-chess).
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from typing import Any

START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
FILES = "abcdefgh"
RANKS = "12345678"

FIGURINE_MAP = {
    "♔": "K",
    "♕": "Q",
    "♖": "R",
    "♗": "B",
    "♘": "N",
    "♙": "",
    "♚": "K",
    "♛": "Q",
    "♜": "R",
    "♝": "B",
    "♞": "N",
    "♟": "",
}

PT_PIECE_TO_EN = {"R": "K", "D": "Q", "T": "R", "B": "B", "C": "N"}

DESC_FILES_EN = {
    "QR": 0,
    "QN": 1,
    "QKT": 1,
    "QB": 2,
    "Q": 3,
    "K": 4,
    "KB": 5,
    "KN": 6,
    "KKT": 6,
    "KR": 7,
}

DESC_FILES_PT = {
    "TD": 0,
    "CD": 1,
    "BD": 2,
    "D": 3,
    "R": 4,
    "BR": 5,
    "CR": 6,
    "TR": 7,
}


@dataclass(frozen=True)
class Move:
    from_sq: int
    to_sq: int
    promotion: str | None = None  # 'q', 'r', 'b', 'n'
    is_castling: bool = False
    is_en_passant: bool = False

    def uci(self) -> str:
        promo = self.promotion or ""
        return f"{sq_to_name(self.from_sq)}{sq_to_name(self.to_sq)}{promo}"


def sq_index(file_idx: int, rank_idx: int) -> int:
    return rank_idx * 8 + file_idx


def sq_file(sq: int) -> int:
    return sq % 8


def sq_rank(sq: int) -> int:
    return sq // 8


def sq_to_name(sq: int) -> str:
    return f"{FILES[sq_file(sq)]}{RANKS[sq_rank(sq)]}"


def name_to_sq(name: str) -> int | None:
    if len(name) != 2 or name[0] not in FILES or name[1] not in RANKS:
        return None
    return sq_index(FILES.index(name[0]), RANKS.index(name[1]))


@dataclass
class ChessBoard:
    squares: list[str | None] = field(default_factory=lambda: [None] * 64)
    turn: str = "w"  # 'w' | 'b'
    castling: str = "KQkq"
    ep_sq: int | None = None
    halfmove_clock: int = 0
    fullmove_number: int = 1

    def clone(self) -> ChessBoard:
        return ChessBoard(
            squares=list(self.squares),
            turn=self.turn,
            castling=self.castling,
            ep_sq=self.ep_sq,
            halfmove_clock=self.halfmove_clock,
            fullmove_number=self.fullmove_number,
        )

    @classmethod
    def from_fen(cls, fen: str) -> ChessBoard:
        parts = fen.strip().split()
        if len(parts) not in (4, 6):
            raise ValueError(f"FEN deve conter 4 ou 6 campos, obtido {len(parts)}: '{fen}'")
        placement, turn, castling, ep_str = parts[:4]
        halfmove = int(parts[4]) if len(parts) == 6 else 0
        fullmove = int(parts[5]) if len(parts) == 6 else 1
        if halfmove < 0 or fullmove < 1:
            raise ValueError("Contadores de lances inválidos na FEN.")

        ranks = placement.split("/")
        if len(ranks) != 8:
            raise ValueError("Tabuleiro FEN deve possuir 8 fileiras separadas por '/'.")

        squares: list[str | None] = [None] * 64
        for r_top, rank_str in enumerate(ranks):
            rank_idx = 7 - r_top
            file_idx = 0
            for ch in rank_str:
                if ch.isdigit():
                    step = int(ch)
                    if step < 1 or step > 8:
                        raise ValueError(f"Dígito inválido '{ch}' na FEN.")
                    file_idx += step
                elif ch in "PNBRQKpnbrqk":
                    if file_idx >= 8:
                        raise ValueError("Mais de 8 casas em uma fileira da FEN.")
                    squares[sq_index(file_idx, rank_idx)] = ch
                    file_idx += 1
                else:
                    raise ValueError(f"Caractere inválido '{ch}' na FEN.")
            if file_idx != 8:
                raise ValueError(f"Fileira incompleta na FEN: '{rank_str}'.")

        if turn not in ("w", "b"):
            raise ValueError(f"Lado a jogar inválido na FEN: '{turn}'.")

        if castling != "-":
            if any(c not in "KQkq" for c in castling) or len(set(castling)) != len(castling):
                raise ValueError(f"Direitos de roque inválidos na FEN: '{castling}'.")
            castling = "".join(c for c in "KQkq" if c in castling) or "-"

        ep_sq: int | None = None
        if ep_str != "-":
            ep_sq = name_to_sq(ep_str)
            expected_ep_rank = 5 if turn == "w" else 2
            if ep_sq is None or sq_rank(ep_sq) != expected_ep_rank:
                raise ValueError(f"Casa en passant inválida '{ep_str}' para turno '{turn}'.")

        board = cls(
            squares=squares,
            turn=turn,
            castling=castling,
            ep_sq=ep_sq,
            halfmove_clock=halfmove,
            fullmove_number=fullmove,
        )
        board.verify_structural_legality()
        return board

    def verify_structural_legality(self) -> None:
        white_kings = [i for i, p in enumerate(self.squares) if p == "K"]
        black_kings = [i for i, p in enumerate(self.squares) if p == "k"]
        if len(white_kings) != 1 or len(black_kings) != 1:
            raise ValueError(
                f"Posição ilegal: esperado 1 rei de cada cor (K={len(white_kings)}, k={len(black_kings)})."
            )
        for sq in range(64):
            piece = self.squares[sq]
            if piece in ("P", "p") and sq_rank(sq) in (0, 7):
                raise ValueError("Posição ilegal: peão na 1ª ou 8ª fileira.")

        # Consistência mínima dos direitos de roque com rei/torres nas casas iniciais
        if "K" in self.castling and (self.squares[4] != "K" or self.squares[7] != "R"):
            raise ValueError("Direito de roque 'K' incompatível com casas e1/h1.")
        if "Q" in self.castling and (self.squares[4] != "K" or self.squares[0] != "R"):
            raise ValueError("Direito de roque 'Q' incompatível com casas e1/a1.")
        if "k" in self.castling and (self.squares[60] != "k" or self.squares[63] != "r"):
            raise ValueError("Direito de roque 'k' incompatível com casas e8/h8.")
        if "q" in self.castling and (self.squares[60] != "k" or self.squares[56] != "r"):
            raise ValueError("Direito de roque 'q' incompatível com casas e8/a8.")

        # O lado que NÃO tem a vez não pode já estar em xeque
        inactive = "b" if self.turn == "w" else "w"
        inactive_king = white_kings[0] if inactive == "w" else black_kings[0]
        if self.is_square_attacked(inactive_king, by_color=self.turn):
            raise ValueError("Posição ilegal: o rei do lado que acabou de jogar está em xeque.")

    def to_fen(self) -> str:
        rank_strs: list[str] = []
        for rank_idx in range(7, -1, -1):
            empty = 0
            buf: list[str] = []
            for file_idx in range(8):
                piece = self.squares[sq_index(file_idx, rank_idx)]
                if piece is None:
                    empty += 1
                else:
                    if empty:
                        buf.append(str(empty))
                        empty = 0
                    buf.append(piece)
            if empty:
                buf.append(str(empty))
            rank_strs.append("".join(buf))
        placement = "/".join(rank_strs)
        ep_field = sq_to_name(self.ep_sq) if self.ep_sq is not None else "-"
        castling_field = self.castling if self.castling else "-"
        return (
            f"{placement} {self.turn} {castling_field} {ep_field} "
            f"{self.halfmove_clock} {self.fullmove_number}"
        )

    def king_square(self, color: str) -> int:
        target = "K" if color == "w" else "k"
        for idx, piece in enumerate(self.squares):
            if piece == target:
                return idx
        raise ValueError(f"Rei '{target}' ausente.")

    def is_square_attacked(self, sq: int, by_color: str) -> bool:
        f0, r0 = sq_file(sq), sq_rank(sq)
        is_white = by_color == "w"

        # Ataques de peão
        pawn_char = "P" if is_white else "p"
        pawn_src_rank = r0 - 1 if is_white else r0 + 1
        if 0 <= pawn_src_rank < 8:
            for df in (-1, 1):
                pf = f0 + df
                if 0 <= pf < 8 and self.squares[sq_index(pf, pawn_src_rank)] == pawn_char:
                    return True

        # Ataques de cavalo
        knight_char = "N" if is_white else "n"
        for df, dr in (
            (-2, -1),
            (-2, 1),
            (-1, -2),
            (-1, 2),
            (1, -2),
            (1, 2),
            (2, -1),
            (2, 1),
        ):
            nf, nr = f0 + df, r0 + dr
            if 0 <= nf < 8 and 0 <= nr < 8 and self.squares[sq_index(nf, nr)] == knight_char:
                return True

        # Ataques de rei adjacente
        king_char = "K" if is_white else "k"
        for df in (-1, 0, 1):
            for dr in (-1, 0, 1):
                if df == 0 and dr == 0:
                    continue
                kf, kr = f0 + df, r0 + dr
                if 0 <= kf < 8 and 0 <= kr < 8 and self.squares[sq_index(kf, kr)] == king_char:
                    return True

        # Deslizantes ortogonais (torre/dama)
        orth_chars = ("R", "Q") if is_white else ("r", "q")
        for df, dr in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            cf, cr = f0 + df, r0 + dr
            while 0 <= cf < 8 and 0 <= cr < 8:
                piece = self.squares[sq_index(cf, cr)]
                if piece is not None:
                    if piece in orth_chars:
                        return True
                    break
                cf += df
                cr += dr

        # Deslizantes diagonais (bispo/dama)
        diag_chars = ("B", "Q") if is_white else ("b", "q")
        for df, dr in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
            cf, cr = f0 + df, r0 + dr
            while 0 <= cf < 8 and 0 <= cr < 8:
                piece = self.squares[sq_index(cf, cr)]
                if piece is not None:
                    if piece in diag_chars:
                        return True
                    break
                cf += df
                cr += dr

        return False

    def in_check(self, color: str | None = None) -> bool:
        side = color or self.turn
        enemy = "b" if side == "w" else "w"
        return self.is_square_attacked(self.king_square(side), by_color=enemy)

    def _is_own_piece(self, piece: str | None, color: str) -> bool:
        if piece is None:
            return False
        return piece.isupper() if color == "w" else piece.islower()

    def _is_enemy_piece(self, piece: str | None, color: str) -> bool:
        if piece is None:
            return False
        return piece.islower() if color == "w" else piece.isupper()

    def generate_pseudo_legal_moves(self) -> list[Move]:
        moves: list[Move] = []
        side = self.turn
        is_white = side == "w"
        enemy = "b" if is_white else "w"

        for sq, piece in enumerate(self.squares):
            if not self._is_own_piece(piece, side):
                continue
            assert piece is not None
            f0, r0 = sq_file(sq), sq_rank(sq)
            upper = piece.upper()

            if upper == "P":
                step_r = 1 if is_white else -1
                start_r = 1 if is_white else 6
                promo_r = 7 if is_white else 0
                nr = r0 + step_r
                if 0 <= nr < 8:
                    fwd_sq = sq_index(f0, nr)
                    if self.squares[fwd_sq] is None:
                        if nr == promo_r:
                            for p_ch in ("q", "r", "b", "n"):
                                moves.append(Move(sq, fwd_sq, promotion=p_ch))
                        else:
                            moves.append(Move(sq, fwd_sq))
                            if r0 == start_r:
                                dbl_sq = sq_index(f0, r0 + 2 * step_r)
                                if self.squares[dbl_sq] is None:
                                    moves.append(Move(sq, dbl_sq))
                    for df in (-1, 1):
                        cf = f0 + df
                        if 0 <= cf < 8:
                            cap_sq = sq_index(cf, nr)
                            if self._is_enemy_piece(self.squares[cap_sq], side):
                                if nr == promo_r:
                                    for p_ch in ("q", "r", "b", "n"):
                                        moves.append(Move(sq, cap_sq, promotion=p_ch))
                                else:
                                    moves.append(Move(sq, cap_sq))
                            elif self.ep_sq is not None and cap_sq == self.ep_sq:
                                moves.append(Move(sq, cap_sq, is_en_passant=True))

            elif upper == "N":
                for df, dr in (
                    (-2, -1),
                    (-2, 1),
                    (-1, -2),
                    (-1, 2),
                    (1, -2),
                    (1, 2),
                    (2, -1),
                    (2, 1),
                ):
                    nf, nr = f0 + df, r0 + dr
                    if 0 <= nf < 8 and 0 <= nr < 8:
                        dst = sq_index(nf, nr)
                        if not self._is_own_piece(self.squares[dst], side):
                            moves.append(Move(sq, dst))

            elif upper in ("B", "R", "Q"):
                dirs: list[tuple[int, int]] = []
                if upper in ("B", "Q"):
                    dirs.extend([(1, 1), (1, -1), (-1, 1), (-1, -1)])
                if upper in ("R", "Q"):
                    dirs.extend([(1, 0), (-1, 0), (0, 1), (0, -1)])
                for df, dr in dirs:
                    cf, cr = f0 + df, r0 + dr
                    while 0 <= cf < 8 and 0 <= cr < 8:
                        dst = sq_index(cf, cr)
                        occ = self.squares[dst]
                        if occ is None:
                            moves.append(Move(sq, dst))
                        else:
                            if self._is_enemy_piece(occ, side):
                                moves.append(Move(sq, dst))
                            break
                        cf += df
                        cr += dr

            elif upper == "K":
                for df in (-1, 0, 1):
                    for dr in (-1, 0, 1):
                        if df == 0 and dr == 0:
                            continue
                        kf, kr = f0 + df, r0 + dr
                        if 0 <= kf < 8 and 0 <= kr < 8:
                            dst = sq_index(kf, kr)
                            if not self._is_own_piece(self.squares[dst], side):
                                moves.append(Move(sq, dst))
                # Roque
                if is_white and sq == 4 and not self.is_square_attacked(4, enemy):
                    if (
                        "K" in self.castling
                        and self.squares[5] is None
                        and self.squares[6] is None
                        and self.squares[7] == "R"
                        and not self.is_square_attacked(5, enemy)
                        and not self.is_square_attacked(6, enemy)
                    ):
                        moves.append(Move(4, 6, is_castling=True))
                    if (
                        "Q" in self.castling
                        and self.squares[3] is None
                        and self.squares[2] is None
                        and self.squares[1] is None
                        and self.squares[0] == "R"
                        and not self.is_square_attacked(3, enemy)
                        and not self.is_square_attacked(2, enemy)
                    ):
                        moves.append(Move(4, 2, is_castling=True))
                elif not is_white and sq == 60 and not self.is_square_attacked(60, enemy):
                    if (
                        "k" in self.castling
                        and self.squares[61] is None
                        and self.squares[62] is None
                        and self.squares[63] == "r"
                        and not self.is_square_attacked(61, enemy)
                        and not self.is_square_attacked(62, enemy)
                    ):
                        moves.append(Move(60, 62, is_castling=True))
                    if (
                        "q" in self.castling
                        and self.squares[59] is None
                        and self.squares[58] is None
                        and self.squares[57] is None
                        and self.squares[56] == "r"
                        and not self.is_square_attacked(59, enemy)
                        and not self.is_square_attacked(58, enemy)
                    ):
                        moves.append(Move(60, 58, is_castling=True))

        return moves

    def generate_legal_moves(self) -> list[Move]:
        legal: list[Move] = []
        mover = self.turn
        for mv in self.generate_pseudo_legal_moves():
            nxt = self.clone()
            nxt._apply_unchecked(mv)
            if not nxt.in_check(mover):
                legal.append(mv)
        return legal

    def _apply_unchecked(self, mv: Move) -> None:
        mover = self.turn
        is_white = mover == "w"
        piece = self.squares[mv.from_sq]
        assert piece is not None
        captured = self.squares[mv.to_sq]

        self.squares[mv.from_sq] = None
        if mv.is_en_passant:
            cap_pawn_sq = mv.to_sq - 8 if is_white else mv.to_sq + 8
            captured = self.squares[cap_pawn_sq]
            self.squares[cap_pawn_sq] = None

        if mv.promotion:
            placed = mv.promotion.upper() if is_white else mv.promotion.lower()
        else:
            placed = piece
        self.squares[mv.to_sq] = placed

        if mv.is_castling:
            if mv.to_sq == 6:
                self.squares[5], self.squares[7] = "R", None
            elif mv.to_sq == 2:
                self.squares[3], self.squares[0] = "R", None
            elif mv.to_sq == 62:
                self.squares[61], self.squares[63] = "r", None
            elif mv.to_sq == 58:
                self.squares[59], self.squares[56] = "r", None

        # Atualiza direitos de roque
        rights = set(self.castling) if self.castling != "-" else set()
        if piece == "K":
            rights.discard("K")
            rights.discard("Q")
        elif piece == "k":
            rights.discard("k")
            rights.discard("q")
        for corner_sq, flag in ((0, "Q"), (7, "K"), (56, "q"), (63, "k")):
            if mv.from_sq == corner_sq or mv.to_sq == corner_sq:
                rights.discard(flag)
        self.castling = "".join(c for c in "KQkq" if c in rights) or "-"

        # Atualiza en passant (mantendo na FEN quando duplo avanço ocorre)
        if piece.upper() == "P" and abs(sq_rank(mv.to_sq) - sq_rank(mv.from_sq)) == 2:
            self.ep_sq = (mv.from_sq + mv.to_sq) // 2
        else:
            self.ep_sq = None

        if piece.upper() == "P" or captured is not None:
            self.halfmove_clock = 0
        else:
            self.halfmove_clock += 1

        if not is_white:
            self.fullmove_number += 1
        self.turn = "b" if is_white else "w"

    def play(self, mv: Move) -> None:
        legal = self.generate_legal_moves()
        if mv not in legal:
            raise ValueError(f"Lance ilegal '{mv.uci()}' na posição '{self.to_fen()}'.")
        self._apply_unchecked(mv)

    def move_to_san(self, mv: Move) -> str:
        legal = self.generate_legal_moves()
        if mv not in legal:
            raise ValueError(f"Lance ilegal para SAN: {mv.uci()}")

        nxt = self.clone()
        nxt._apply_unchecked(mv)
        suffix = ""
        if nxt.in_check(nxt.turn):
            suffix = "#" if len(nxt.generate_legal_moves()) == 0 else "+"

        if mv.is_castling:
            base = "O-O" if sq_file(mv.to_sq) == 6 else "O-O-O"
            return base + suffix

        piece = self.squares[mv.from_sq]
        assert piece is not None
        upper = piece.upper()
        is_capture = self.squares[mv.to_sq] is not None or mv.is_en_passant
        dst_name = sq_to_name(mv.to_sq)

        if upper == "P":
            prefix = f"{FILES[sq_file(mv.from_sq)]}x" if is_capture else ""
            promo = f"={mv.promotion.upper()}" if mv.promotion else ""
            return f"{prefix}{dst_name}{promo}{suffix}"

        peers = [
            other
            for other in legal
            if other != mv
            and other.to_sq == mv.to_sq
            and (self.squares[other.from_sq] or "").upper() == upper
        ]
        disambig = ""
        if peers:
            same_file = any(sq_file(p.from_sq) == sq_file(mv.from_sq) for p in peers)
            same_rank = any(sq_rank(p.from_sq) == sq_rank(mv.from_sq) for p in peers)
            if not same_file:
                disambig = FILES[sq_file(mv.from_sq)]
            elif not same_rank:
                disambig = RANKS[sq_rank(mv.from_sq)]
            else:
                disambig = sq_to_name(mv.from_sq)

        cap_str = "x" if is_capture else ""
        return f"{upper}{disambig}{cap_str}{dst_name}{suffix}"

    def parse_uci(self, token: str) -> Move:
        cleaned = token.strip().lower()
        if len(cleaned) not in (4, 5):
            raise ValueError(f"Token UCI inválido: '{token}'")
        src = name_to_sq(cleaned[:2])
        dst = name_to_sq(cleaned[2:4])
        promo = cleaned[4] if len(cleaned) == 5 else None
        if src is None or dst is None:
            raise ValueError(f"Coordenadas UCI inválidas: '{token}'")
        for mv in self.generate_legal_moves():
            if mv.from_sq == src and mv.to_sq == dst and mv.promotion == promo:
                return mv
        raise ValueError(f"Lance UCI ilegal na posição atual: '{token}'")

    def parse_move_token(self, raw_token: str) -> tuple[Move, bool]:
        """Interpreta SAN (EN/PT/Figurinhas), UCI ou Descritiva (EN/PT).

        Retorna ``(move, was_descriptive)``. Levanta ``AmbiguousMoveError`` se ambíguo.
        """
        tok = clean_move_token(raw_token)
        if not tok:
            raise ValueError("Token de lance vazio.")

        legal = self.generate_legal_moves()

        # 1) Roque algébrico ou descritivo
        upper_tok = tok.upper()
        if upper_tok in ("O-O", "0-0", "CASTLES", "ROQUE"):
            for mv in legal:
                if mv.is_castling and sq_file(mv.to_sq) == 6:
                    return mv, upper_tok in ("CASTLES", "ROQUE")
            raise ValueError(f"Roque menor ilegal na posição atual: '{raw_token}'")
        if upper_tok in ("O-O-O", "0-0-0", "O-O-O"):
            for mv in legal:
                if mv.is_castling and sq_file(mv.to_sq) == 2:
                    return mv, False
            raise ValueError(f"Roque maior ilegal na posição atual: '{raw_token}'")

        # 2) Comparação direta com SAN canônico (sem +/#)
        stripped = tok.rstrip("+#?!")
        for mv in legal:
            san = self.move_to_san(mv).rstrip("+#")
            if stripped == san:
                return mv, False

        # 3) SAN em português (C, B, T, D, R) ou com origem completa (ex.: Ngf3, R1e2)
        alg_match = re.match(
            r"^([KQRBNDTCR])?([a-h])?([1-8])?(x|:)?([a-h][1-8])(?:=?([QRNBDTC]))?$",
            stripped,
        )
        if alg_match:
            p_raw, src_f, src_r, _cap_flag, dst_str, promo_raw = alg_match.groups()
            piece_en = "P"
            if p_raw:
                # Se 'B' existe tanto em PT quanto EN, mapeia igual; R/D/T/C mapeiam se compatível
                if p_raw in "KQN":
                    piece_en = p_raw
                elif p_raw in PT_PIECE_TO_EN and p_raw != "R":
                    piece_en = PT_PIECE_TO_EN[p_raw]
                elif p_raw == "R":
                    # Em EN 'R' é Torre; em PT 'R' é Rei. Testa candidatos legais!
                    piece_en = "R_OR_K"
                else:
                    piece_en = p_raw

            promo_en: str | None = None
            if promo_raw:
                promo_map = {"Q": "q", "R": "r", "B": "b", "N": "n", "D": "q", "T": "r", "C": "n"}
                promo_en = promo_map.get(promo_raw.upper())

            dst_sq = name_to_sq(dst_str)
            candidates: list[Move] = []
            for mv in legal:
                if mv.to_sq != dst_sq or mv.promotion != promo_en:
                    continue
                mv_piece = (self.squares[mv.from_sq] or "").upper()
                if piece_en == "R_OR_K":
                    if mv_piece not in ("R", "K"):
                        continue
                elif mv_piece != piece_en:
                    continue
                if src_f and FILES[sq_file(mv.from_sq)] != src_f:
                    continue
                if src_r and RANKS[sq_rank(mv.from_sq)] != src_r:
                    continue
                candidates.append(mv)

            if len(candidates) == 1:
                return candidates[0], False
            if len(candidates) > 1:
                # Se 'R_OR_K' gerou 2 (Torre e Rei), prioriza SAN inglês 'R'=Rook apenas se sem notação PT, senão ambíguo
                raise AmbiguousMoveError(
                    f"Lance algébrico ambíguo '{raw_token}': { [c.uci() for c in candidates] }"
                )

        # 4) UCI puro (e2e4, e7e8q)
        if re.match(r"^[a-h][1-8][a-h][1-8][qrbn]?$", stripped.lower()):
            return self.parse_uci(stripped.lower()), False

        # 5) Notação Descritiva Histórica (EN: P-K4, Kt-KB3, B-B4, PxP | PT: P-4R, C-3BR, B-4BD)
        desc_moves = self._resolve_descriptive(stripped, legal)
        if len(desc_moves) == 1:
            return desc_moves[0], True
        if len(desc_moves) > 1:
            raise AmbiguousMoveError(
                f"Lance descritivo ambíguo '{raw_token}': candidatos {[m.uci() for m in desc_moves]}"
            )

        raise ValueError(f"Não foi possível interpretar o lance '{raw_token}'.")

    def _resolve_descriptive(self, token: str, legal: list[Move]) -> list[Move]:
        up = token.upper().replace("KT", "N")
        side_is_white = self.turn == "w"

        def desc_rank_to_idx(rank_num: int) -> int:
            return (rank_num - 1) if side_is_white else (8 - rank_num)

        def map_piece_letter(p_str: str) -> str | None:
            mapping = {
                "P": "P",
                "N": "N",
                "C": "N",
                "B": "B",
                "R": "R",
                "T": "R",
                "Q": "Q",
                "D": "Q",
                "K": "K",
            }
            return mapping.get(p_str)

        # Captura descritiva: PxP, NxP, BxN, PxBP, CxP etc.
        cap_m = re.match(r"^([PNBC RTQDK])-?X([PNBCRTQDKB]{1,3})$", up.replace(" ", ""))
        if cap_m:
            attacker_code, victim_spec = cap_m.groups()
            att_en = map_piece_letter(attacker_code)
            # Se PT 'R' = Rei vs EN 'R' = Torre: aceita se único
            victim_en = map_piece_letter(victim_spec[-1])
            matches: list[Move] = []
            for mv in legal:
                p_src = (self.squares[mv.from_sq] or "").upper()
                p_dst = (self.squares[mv.to_sq] or ("P" if mv.is_en_passant else "")).upper()
                if not p_dst:
                    continue
                att_ok = p_src == att_en or (attacker_code == "R" and p_src in ("R", "K"))
                vic_ok = p_dst == victim_en or (victim_spec[-1] == "R" and p_dst in ("R", "K"))
                if att_ok and vic_ok:
                    matches.append(mv)
            return matches

        # Movimento descritivo EN: P-K4, N-KB3, B-B4, Q-R5
        en_m = re.match(r"^([PNBRQK])-([KQ]?[RNBKQ])([1-8])$", up)
        if en_m:
            p_let, file_code, r_digit = en_m.groups()
            piece_en = map_piece_letter(p_let)
            r_idx = desc_rank_to_idx(int(r_digit))
            possible_files: list[int] = []
            if file_code in DESC_FILES_EN:
                possible_files.append(DESC_FILES_EN[file_code])
            elif file_code in ("R", "N", "B"):
                pair_map = {"R": [0, 7], "N": [1, 6], "B": [2, 5]}
                possible_files.extend(pair_map[file_code])
            return [
                mv
                for mv in legal
                if (self.squares[mv.from_sq] or "").upper() == piece_en
                and sq_rank(mv.to_sq) == r_idx
                and sq_file(mv.to_sq) in possible_files
            ]

        # Movimento descritivo PT: P-4R, C-3BR, B-4BD, T-1R, D-4D
        pt_m = re.match(r"^([PCBTDR])-([1-8])([TCBDR]{1,2})$", up)
        if pt_m:
            p_let, r_digit, file_code = pt_m.groups()
            pt_piece_map = {"P": "P", "C": "N", "B": "B", "T": "R", "D": "Q", "R": "K"}
            piece_en = pt_piece_map.get(p_let)
            r_idx = desc_rank_to_idx(int(r_digit))
            possible_files = []
            if file_code in DESC_FILES_PT:
                possible_files.append(DESC_FILES_PT[file_code])
            elif file_code in ("T", "C", "B"):
                pair_map_pt = {"T": [0, 7], "C": [1, 6], "B": [2, 5]}
                possible_files.extend(pair_map_pt[file_code])
            return [
                mv
                for mv in legal
                if (self.squares[mv.from_sq] or "").upper() == piece_en
                and sq_rank(mv.to_sq) == r_idx
                and sq_file(mv.to_sq) in possible_files
            ]

        return []


class AmbiguousMoveError(ValueError):
    """Indica que o texto do livro permite múltiplos lances legais e exige revisão humana."""


def clean_move_token(raw: str) -> str:
    text = raw.strip()
    for fig, repl in FIGURINE_MAP.items():
        text = text.replace(fig, repl)
    text = text.replace("–", "-").replace("—", "-").replace("0-0-0", "O-O-O").replace("0-0", "O-O")
    text = re.sub(r"^\d+\.(\.\.)?", "", text).strip()
    text = re.sub(r"[!?]+$", "", text).strip()
    return text


def validate_fen_record(
    raw_fen: str,
    *,
    explicit_turn: bool = True,
    explicit_castling: bool = False,
    explicit_ep: bool = False,
    explicit_clocks: bool = False,
) -> dict[str, Any]:
    """Valida FEN sem inventar metadados ausentes na obra impressa."""
    parts = raw_fen.strip().split()
    missing: list[str] = ["repetition_history"]
    review_reasons: list[str] = []

    if len(parts) == 1:
        # Apenas colocação de peças (8 fileiras) sem lado a jogar!
        # Validamos se as duas cores não estão em xeque simultaneamente, mas encaminhamos à revisão!
        placement = parts[0]
        valid_for_turns: list[str] = []
        for candidate_turn in ("w", "b"):
            try:
                ChessBoard.from_fen(f"{placement} {candidate_turn} - - 0 1")
                valid_for_turns.append(candidate_turn)
            except ValueError:
                pass
        if not valid_for_turns:
            return {
                "fen": None,
                "sideToMove": "unknown",
                "validationStatus": "rejected_illegal",
                "confidenceLevel": "low_ambiguous",
                "confidenceScore": 0.0,
                "missingFenFields": [
                    "side_to_move",
                    "castling_rights",
                    "en_passant_target",
                    "move_counters",
                    "repetition_history",
                ],
                "reviewReasons": ["Diagrama ilegal para ambos os turnos (reis ou peões inválidos)."],
            }
        # Não inventa o turno quando ambos são estruturalmente possíveis!
        return {
            "fen": None,
            "sideToMove": "unknown",
            "validationStatus": "needs_human_review",
            "confidenceLevel": "low_ambiguous",
            "confidenceScore": 0.45,
            "missingFenFields": [
                "side_to_move",
                "castling_rights",
                "en_passant_target",
                "move_counters",
                "repetition_history",
            ],
            "reviewReasons": [
                f"Lado a jogar não explicitado na fonte (placement '{placement}'); encaminhado para revisão humana."
            ],
        }

    if len(parts) == 2:
        raw_fen = f"{parts[0]} {parts[1]} - - 0 1"
        explicit_castling = False
        explicit_ep = False
        explicit_clocks = False
    elif len(parts) == 4:
        raw_fen = f"{parts[0]} {parts[1]} {parts[2]} {parts[3]} 0 1"
        explicit_clocks = False

    try:
        board = ChessBoard.from_fen(raw_fen)
    except ValueError as exc:
        return {
            "fen": None,
            "sideToMove": "unknown",
            "validationStatus": "rejected_illegal",
            "confidenceLevel": "low_ambiguous",
            "confidenceScore": 0.0,
            "missingFenFields": [],
            "reviewReasons": [str(exc)],
        }

    if not explicit_turn:
        missing.insert(0, "side_to_move")
        review_reasons.append("Lado a jogar inferido sem indicação explícita; requer revisão.")
        return {
            "fen": None,
            "sideToMove": "unknown",
            "validationStatus": "needs_human_review",
            "confidenceLevel": "low_ambiguous",
            "confidenceScore": 0.5,
            "missingFenFields": missing,
            "reviewReasons": review_reasons,
        }

    if not explicit_castling:
        missing.append("castling_rights")
    if not explicit_ep:
        missing.append("en_passant_target")
    if not explicit_clocks:
        missing.append("move_counters")

    full_explicit = explicit_castling and explicit_ep and explicit_clocks
    status = "verified_legal" if full_explicit else "partial_metadata"
    conf_level = "verified" if full_explicit else "inferred_partial"
    conf_score = 0.99 if full_explicit else 0.86

    return {
        "fen": board.to_fen(),
        "sideToMove": board.turn,
        "validationStatus": status,
        "confidenceLevel": conf_level,
        "confidenceScore": conf_score,
        "missingFenFields": missing,
        "reviewReasons": review_reasons,
    }


def strip_pgn_comments_and_variations(movetext: str) -> tuple[str, int]:
    """Remove comentários {...} e variantes (...) contando quantos ramos de variante existiam."""
    no_braces = re.sub(r"\{[^}]*\}", " ", movetext)
    no_semi = re.sub(r";[^\n]*", " ", no_braces)
    variant_count = 0
    out: list[str] = []
    depth = 0
    for ch in no_semi:
        if ch == "(":
            depth += 1
            variant_count += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        elif depth == 0:
            out.append(ch)
    return "".join(out), variant_count


def normalize_and_replay_moves(
    movetext: str, start_fen: str = START_FEN
) -> dict[str, Any]:
    """Normaliza sequência (SAN EN/PT, figurinhas ou descritiva EN/PT) e valida lance a lance."""
    board = ChessBoard.from_fen(start_fen)
    cleaned_line, variant_count = strip_pgn_comments_and_variations(movetext)
    raw_tokens = re.split(r"\s+", cleaned_line.strip())

    moves_san: list[str] = []
    moves_uci: list[str] = []
    used_descriptive = False
    ambiguous_reason: str | None = None
    error_reason: str | None = None

    for tok in raw_tokens:
        if not tok:
            continue
        if tok in ("1-0", "0-1", "1/2-1/2", "*"):
            break
        if re.match(r"^\$\d+$", tok) or re.match(r"^\d+\.+$", tok):
            continue
        # Suporta "1.e4" colado ao número
        sub = re.sub(r"^\d+\.+", "", tok).strip()
        if not sub or sub in ("1-0", "0-1", "1/2-1/2", "*"):
            continue
        try:
            mv, is_desc = board.parse_move_token(sub)
            used_descriptive = used_descriptive or is_desc
            san = board.move_to_san(mv)
            uci = mv.uci()
            board.play(mv)
            moves_san.append(san)
            moves_uci.append(uci)
        except AmbiguousMoveError as amb:
            ambiguous_reason = str(amb)
            break
        except ValueError as err:
            error_reason = str(err)
            break

    return {
        "startFen": start_fen,
        "finalFen": board.to_fen(),
        "movesSan": moves_san,
        "movesUci": moves_uci,
        "pliesCount": len(moves_uci),
        "variantsDetected": variant_count,
        "usedDescriptive": used_descriptive,
        "isAmbiguous": ambiguous_reason is not None,
        "ambiguousReason": ambiguous_reason,
        "errorReason": error_reason,
    }
