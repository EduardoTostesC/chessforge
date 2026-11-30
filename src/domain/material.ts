import type { Chess, PieceSymbol } from 'chess.js'

const PIECE_VALUES: Record<Exclude<PieceSymbol, 'k'>, number> = {
  q: 9,
  r: 5,
  b: 3,
  n: 3,
  p: 1,
}

const STARTING_COUNTS: Record<Exclude<PieceSymbol, 'k'>, number> = {
  q: 1,
  r: 2,
  b: 2,
  n: 2,
  p: 8,
}

const DISPLAY_ORDER: Exclude<PieceSymbol, 'k'>[] = ['q', 'r', 'b', 'n', 'p']

export type MaterialSummary = {
  whiteScore: number
  blackScore: number
  balance: number
  capturedByWhite: Exclude<PieceSymbol, 'k'>[]
  capturedByBlack: Exclude<PieceSymbol, 'k'>[]
}

export function computeMaterial(position: Chess): MaterialSummary {
  const present = {
    w: { q: 0, r: 0, b: 0, n: 0, p: 0 },
    b: { q: 0, r: 0, b: 0, n: 0, p: 0 },
  }

  for (const row of position.board()) {
    for (const square of row) {
      if (!square || square.type === 'k') continue
      present[square.color][square.type] += 1
    }
  }

  let whiteScore = 0
  let blackScore = 0
  const capturedByWhite: Exclude<PieceSymbol, 'k'>[] = []
  const capturedByBlack: Exclude<PieceSymbol, 'k'>[] = []

  for (const piece of DISPLAY_ORDER) {
    whiteScore += present.w[piece] * PIECE_VALUES[piece]
    blackScore += present.b[piece] * PIECE_VALUES[piece]

    const missingBlack = Math.max(0, STARTING_COUNTS[piece] - present.b[piece])
    const missingWhite = Math.max(0, STARTING_COUNTS[piece] - present.w[piece])
    for (let i = 0; i < missingBlack; i++) capturedByWhite.push(piece)
    for (let i = 0; i < missingWhite; i++) capturedByBlack.push(piece)
  }

  return {
    whiteScore,
    blackScore,
    balance: whiteScore - blackScore,
    capturedByWhite,
    capturedByBlack,
  }
}
