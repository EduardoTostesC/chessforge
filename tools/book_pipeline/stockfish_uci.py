"""Integração UCI com executável Stockfish externo isolado (sem vinculação GPL)."""

from __future__ import annotations

import os
import re
import subprocess
from pathlib import Path
from typing import Any


def discover_stockfish_binary(explicit_path: str | Path | None = None) -> Path | None:
    candidates: list[Path] = []
    if explicit_path:
        candidates.append(Path(explicit_path))
    env_sf = os.environ.get("CHESSFORGE_TEST_STOCKFISH", "").strip()
    if env_sf:
        candidates.append(Path(env_sf))
    local_app = os.environ.get("LOCALAPPDATA", "")
    if local_app:
        candidates.append(
            Path(local_app)
            / "ChessForgeDev"
            / "stockfish"
            / "stockfish-windows-x86-64-universal.exe"
        )
    for cand in candidates:
        if cand.is_file():
            return cand
    return None


def analyze_fen_with_stockfish(
    fen: str,
    *,
    stockfish_path: str | Path | None = None,
    depth: int = 10,
    movetime_ms: int = 500,
) -> dict[str, Any] | None:
    """Consulta o Stockfish externo sobre uma posição FEN validada."""
    binary = discover_stockfish_binary(stockfish_path)
    if binary is None:
        return None

    creationflags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    go_cmd = f"go depth {max(1, depth)}"
    if movetime_ms > 0:
        go_cmd += f" movetime {max(50, movetime_ms)}"

    init_commands = (
        "uci\nsetoption name Threads value 1\nsetoption name Hash value 16\nisready\n"
    )

    engine_name = "Stockfish"
    best_move = ""
    best_depth = 1
    score_cp: int | None = None
    mate_in: int | None = None
    pv_uci: list[str] = []

    proc = subprocess.Popen(
        [str(binary)],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
        errors="replace",
        creationflags=creationflags,
    )
    try:
        assert proc.stdin is not None and proc.stdout is not None
        proc.stdin.write(init_commands)
        proc.stdin.flush()

        for raw_line in proc.stdout:
            line = raw_line.strip()
            if line.startswith("id name "):
                engine_name = line[len("id name ") :].strip()
            elif line == "readyok":
                break

        proc.stdin.write(f"ucinewgame\nposition fen {fen}\n{go_cmd}\n")
        proc.stdin.flush()

        for raw_line in proc.stdout:
            line = raw_line.strip()
            if line.startswith("info ") and " pv " in line:
                d_match = re.search(r"\bdepth\s+(\d+)", line)
                cp_match = re.search(r"\bscore\s+cp\s+(-?\d+)", line)
                mate_match = re.search(r"\bscore\s+mate\s+(-?\d+)", line)
                pv_idx = line.find(" pv ")
                if d_match:
                    best_depth = int(d_match.group(1))
                if cp_match:
                    score_cp = int(cp_match.group(1))
                    mate_in = None
                elif mate_match:
                    mate_in = int(mate_match.group(1))
                    score_cp = None
                if pv_idx != -1:
                    pv_uci = line[pv_idx + 4 :].strip().split()[:10]
            elif line.startswith("bestmove "):
                parts = line.split()
                if len(parts) >= 2 and parts[1] != "(none)":
                    best_move = parts[1]
                break

        proc.stdin.write("quit\n")
        proc.stdin.flush()
        proc.wait(timeout=5.0)
    except (OSError, subprocess.TimeoutExpired):
        proc.kill()
        return None

    if not best_move and pv_uci:
        best_move = pv_uci[0]
    if not best_move:
        return None

    return {
        "engineName": engine_name,
        "depth": best_depth,
        "bestMoveUci": best_move,
        "scoreCp": score_cp,
        "mateIn": mate_in,
        "pvUci": pv_uci,
    }
