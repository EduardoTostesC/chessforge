import { Chess } from 'chess.js'
import type { GuessDecisionCategory, StrategyModelGameMoment } from '../infrastructure/desktop'

export type ParsedVariationCheck = {
  legal: boolean
  movesSan: string[]
  movesUci: string[]
  resultingFen: string | null
  error: string | null
}

function tryPlayToken(chess: Chess, token: string): { san: string; uci: string } | null {
  try {
    const mv = chess.move(token)
    if (mv) {
      return { san: mv.san, uci: `${mv.from}${mv.to}${mv.promotion ?? ''}` }
    }
  } catch {
    // tenta UCI abaixo
  }
  const low = token.toLowerCase()
  if (/^[a-h][1-8][a-h][1-8][qrbn]?$/.test(low)) {
    try {
      const mv = chess.move({
        from: low.slice(0, 2),
        to: low.slice(2, 4),
        promotion: low.length === 5 ? (low[4] as 'q' | 'r' | 'b' | 'n') : undefined,
      })
      if (mv) {
        return { san: mv.san, uci: `${mv.from}${mv.to}${mv.promotion ?? ''}` }
      }
    } catch {
      return null
    }
  }
  return null
}

/**
 * Validação independente no domínio TypeScript (chess.js) para variantes livres
 * propostas pelo usuário (SAN ou UCI) no Laboratório de Cálculo Estratégico.
 * Complementa a validação nativa obrigatória em cozy-chess no backend Rust.
 */
export function parseAndValidateVariationWithChessJs(
  startFen: string,
  rawLine: string,
): ParsedVariationCheck {
  let chess: Chess
  try {
    chess = new Chess(startFen)
  } catch {
    return {
      legal: false,
      movesSan: [],
      movesUci: [],
      resultingFen: null,
      error: 'FEN inicial inválido.',
    }
  }

  const cleaned = rawLine.replace(/[\r\n\t,]/g, ' ').trim()
  if (!cleaned) {
    return {
      legal: false,
      movesSan: [],
      movesUci: [],
      resultingFen: null,
      error: 'Informe ao menos um lance (SAN ou UCI) para validar a variante.',
    }
  }

  const tokens: string[] = []
  for (const rawTok of cleaned.split(/\s+/)) {
    if (rawTok === '1-0' || rawTok === '0-1' || rawTok === '1/2-1/2' || rawTok === '*') {
      continue
    }
    const stripped = rawTok.replace(/^[0-9.]+/, '').replace(/[!?]+$/, '')
    if (stripped) tokens.push(stripped)
  }

  if (tokens.length === 0) {
    return {
      legal: false,
      movesSan: [],
      movesUci: [],
      resultingFen: null,
      error: 'Nenhum lance reconhecido na variante informada.',
    }
  }
  if (tokens.length > 24) {
    return {
      legal: false,
      movesSan: [],
      movesUci: [],
      resultingFen: null,
      error: 'A variante proposta deve ter no máximo 24 meios-lances.',
    }
  }

  const movesSan: string[] = []
  const movesUci: string[] = []
  for (let idx = 0; idx < tokens.length; idx++) {
    const played = tryPlayToken(chess, tokens[idx])
    if (!played) {
      return {
        legal: false,
        movesSan,
        movesUci,
        resultingFen: null,
        error: `Lance '${tokens[idx]}' (passo ${idx + 1}) inválido ou ilegal nesta posição.`,
      }
    }
    movesSan.push(played.san)
    movesUci.push(played.uci)
  }

  return {
    legal: true,
    movesSan,
    movesUci,
    resultingFen: chess.fen(),
    error: null,
  }
}

export function evalDirectionMatches(userEval: string, expectedEval: string): boolean {
  if (userEval === expectedEval) return true
  return (
    (userEval === 'white_winning' && expectedEval === 'white_better') ||
    (userEval === 'white_better' && expectedEval === 'white_winning') ||
    (userEval === 'black_winning' && expectedEval === 'black_better') ||
    (userEval === 'black_better' && expectedEval === 'black_winning')
  )
}

export const GUESS_DECISION_LABELS: Record<GuessDecisionCategory, string> = {
  master_played: 'Lance jogado pelo mestre',
  engine_preferred: 'Lance preferido pela engine',
  equivalent_alternative: 'Alternativa equivalente',
  practical_acceptable: 'Decisão prática aceitável',
  objective_error: 'Erro objetivo',
}

export function classifyGuessMoveWithChessJs(
  moment: StrategyModelGameMoment,
  rawMove: string,
): {
  legal: boolean
  playedMoveUci: string
  playedMoveSan: string
  category: GuessDecisionCategory
  label: string
  acceptable: boolean
  error?: string
} {
  const chess = new Chess(moment.fen)
  const played = tryPlayToken(chess, rawMove.trim())
  if (!played) {
    return {
      legal: false,
      playedMoveUci: '',
      playedMoveSan: '',
      category: 'objective_error',
      label: GUESS_DECISION_LABELS.objective_error,
      acceptable: false,
      error: `Lance '${rawMove}' inválido ou ilegal nesta posição.`,
    }
  }

  const uci = played.uci.toLowerCase()
  let category: GuessDecisionCategory = 'objective_error'
  if (uci === moment.masterMoveUci.toLowerCase()) {
    category = 'master_played'
  } else if (uci === moment.enginePreferredUci.toLowerCase()) {
    category = 'engine_preferred'
  } else if (moment.equivalentMovesUci.some((m) => m.toLowerCase() === uci)) {
    category = 'equivalent_alternative'
  } else if (moment.practicalAcceptableUci.some((m) => m.toLowerCase() === uci)) {
    category = 'practical_acceptable'
  } else {
    category = 'objective_error'
  }

  return {
    legal: true,
    playedMoveUci: played.uci,
    playedMoveSan: played.san,
    category,
    label: GUESS_DECISION_LABELS[category],
    acceptable: category !== 'objective_error',
  }
}
