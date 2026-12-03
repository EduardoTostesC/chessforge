import { Chess } from 'chess.js'

export type EndgameSequenceValidation = {
  valid: boolean
  finalFen: string | null
  halfmoveClock: number
  isCheckmate: boolean
  isStalemate: boolean
  isInsufficientMaterial: boolean
  isFiftyMoveDraw: boolean
  movesSan: string[]
  error: string | null
}

/**
 * Valida independentemente via `chess.js` uma posição inicial de final e uma sequência UCI
 * (incluindo subpromoções como `c7c8r` de Saavedra e `e7e8n`), preservando a leitura do
 * relógio de 50 lances, xeque-mate, afogamento e material insuficiente.
 */
export function validateEndgameSequenceWithChessJs(
  startFen: string,
  uciMoves: string[],
): EndgameSequenceValidation {
  let chess: Chess
  try {
    chess = new Chess(startFen.trim())
  } catch (err) {
    return {
      valid: false,
      finalFen: null,
      halfmoveClock: 0,
      isCheckmate: false,
      isStalemate: false,
      isInsufficientMaterial: false,
      isFiftyMoveDraw: false,
      movesSan: [],
      error: err instanceof Error ? err.message : 'FEN inicial inválida segundo chess.js.',
    }
  }

  const movesSan: string[] = []
  for (const rawUci of uciMoves) {
    const uci = rawUci.trim().toLowerCase()
    if (uci.length < 4 || uci.length > 5) {
      return {
        valid: false,
        finalFen: null,
        halfmoveClock: 0,
        isCheckmate: false,
        isStalemate: false,
        isInsufficientMaterial: false,
        isFiftyMoveDraw: false,
        movesSan,
        error: `Lance UCI malformado: "${rawUci}".`,
      }
    }
    const from = uci.slice(0, 2)
    const to = uci.slice(2, 4)
    const promotion = uci.length === 5 ? (uci[4] as 'q' | 'r' | 'b' | 'n') : undefined
    try {
      const mv = chess.move({ from, to, promotion })
      if (!mv) {
        return {
          valid: false,
          finalFen: null,
          halfmoveClock: 0,
          isCheckmate: false,
          isStalemate: false,
          isInsufficientMaterial: false,
          isFiftyMoveDraw: false,
          movesSan,
          error: `Lance ilegal segundo chess.js: "${rawUci}".`,
        }
      }
      movesSan.push(mv.san)
    } catch {
      return {
        valid: false,
        finalFen: null,
        halfmoveClock: 0,
        isCheckmate: false,
        isStalemate: false,
        isInsufficientMaterial: false,
        isFiftyMoveDraw: false,
        movesSan,
        error: `Lance ilegal segundo chess.js: "${rawUci}".`,
      }
    }
  }

  const finalFen = chess.fen()
  const halfmoveClock = Number(finalFen.split(/\s+/)[4] ?? '0')
  return {
    valid: true,
    finalFen,
    halfmoveClock: Number.isFinite(halfmoveClock) ? halfmoveClock : 0,
    isCheckmate: chess.isCheckmate(),
    isStalemate: chess.isStalemate(),
    isInsufficientMaterial: chess.isInsufficientMaterial(),
    isFiftyMoveDraw: halfmoveClock >= 100,
    movesSan,
    error: null,
  }
}

/**
 * Classificação de regra dos 50 lances no frontend para exibição transparente WDL vs DTZ vs Mate.
 */
export function evaluateFiftyMoveRisk(halfmoveClock: number, dtzPlies: number | null): {
  statusLabel: string
  isCursedOrDrawn: boolean
} {
  if (halfmoveClock >= 100) {
    return {
      statusLabel: 'Regra dos 50 lances atingida (empate oficial — 100/100 meios-lances)',
      isCursedOrDrawn: true,
    }
  }
  if (dtzPlies !== null && halfmoveClock + Math.abs(dtzPlies) > 100) {
    return {
      statusLabel: `Alerta de 50 lances: relógio (${halfmoveClock}) + |DTZ| (${Math.abs(dtzPlies)}) > 100 (Vitória amaldiçoada / Empate abençoado)`,
      isCursedOrDrawn: true,
    }
  }
  return {
    statusLabel: `Dentro do limite FIDE (${halfmoveClock}/100 meios-lances sem captura ou avanço de peão)`,
    isCursedOrDrawn: false,
  }
}
