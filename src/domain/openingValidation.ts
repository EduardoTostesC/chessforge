import { Chess } from 'chess.js'

export type OpeningLineValidationResult = {
  valid: boolean
  finalFen: string | null
  posKey: string | null
  movesSan: string[]
  movesUci: string[]
  error: string | null
}

export type TranspositionCheckResult = {
  validBoth: boolean
  transposesToSamePosition: boolean
  posKeyA: string | null
  posKeyB: string | null
  error: string | null
}

/**
 * Extrai a chave posicional canônica (4 primeiros campos do FEN: peças, vez, roques, en passant),
 * compatível com a normalização `repertoire_pos_key` do backend Rust (`cozy-chess`).
 */
export function canonicalPosKeyFromFen(fen: string): string {
  const parts = fen.trim().split(/\s+/)
  if (parts.length < 4) return fen.trim()
  return `${parts[0]} ${parts[1]} ${parts[2]} ${parts[3]}`
}

/**
 * Validação independente de uma linha PGN de abertura utilizando `chess.js` no frontend,
 * complementando a validação independente em Rust (`cozy-chess`).
 */
export function validateOpeningPgnWithChessJs(pgn: string): OpeningLineValidationResult {
  const cleaned = pgn.trim()
  if (!cleaned) {
    return {
      valid: false,
      finalFen: null,
      posKey: null,
      movesSan: [],
      movesUci: [],
      error: 'A sequência PGN está vazia.',
    }
  }

  const chess = new Chess()
  // Remove headers PGN opcionais, números de lance, resultados e comentários simples
  const body = cleaned
    .replace(/\[[^\]]*\]/g, ' ')
    .replace(/\{[^}]*\}/g, ' ')
    .replace(/\b\d+\.+/g, ' ')
    .replace(/\b(1-0|0-1|1\/2-1\/2|\*)\b/g, ' ')
    .trim()

  const tokens = body.split(/\s+/).filter(Boolean)
  if (tokens.length === 0) {
    return {
      valid: false,
      finalFen: null,
      posKey: null,
      movesSan: [],
      movesUci: [],
      error: 'Nenhum lance SAN encontrado no PGN informado.',
    }
  }

  const movesSan: string[] = []
  const movesUci: string[] = []

  for (const token of tokens) {
    try {
      const mv = chess.move(token)
      if (!mv) {
        return {
          valid: false,
          finalFen: null,
          posKey: null,
          movesSan,
          movesUci,
          error: `Lance ilegal segundo chess.js: "${token}".`,
        }
      }
      movesSan.push(mv.san)
      movesUci.push(`${mv.from}${mv.to}${mv.promotion ?? ''}`)
    } catch {
      return {
        valid: false,
        finalFen: null,
        posKey: null,
        movesSan,
        movesUci,
        error: `Lance ilegal ou malformado segundo chess.js: "${token}".`,
      }
    }
  }

  const finalFen = chess.fen()
  return {
    valid: true,
    finalFen,
    posKey: canonicalPosKeyFromFen(finalFen),
    movesSan,
    movesUci,
    error: null,
  }
}

/**
 * Valida uma posição FEN isolada via `chess.js`.
 */
export function validateOpeningFenWithChessJs(fen: string): { valid: boolean; error: string | null } {
  const cleaned = fen.trim()
  if (!cleaned) return { valid: false, error: 'FEN vazio.' }
  try {
    new Chess(cleaned)
    return { valid: true, error: null }
  } catch (err) {
    return {
      valid: false,
      error: err instanceof Error ? err.message : 'FEN inválido segundo chess.js.',
    }
  }
}

/**
 * Confirma de maneira independente em `chess.js` se duas ordens de lances são legais
 * e se convergem exatamente para a mesma posição canônica (transposição).
 */
export function checkOpeningTranspositionWithChessJs(
  pgnOrderA: string,
  pgnOrderB: string,
): TranspositionCheckResult {
  const a = validateOpeningPgnWithChessJs(pgnOrderA)
  if (!a.valid || !a.posKey) {
    return {
      validBoth: false,
      transposesToSamePosition: false,
      posKeyA: null,
      posKeyB: null,
      error: `Ordem A inválida: ${a.error}`,
    }
  }
  const b = validateOpeningPgnWithChessJs(pgnOrderB)
  if (!b.valid || !b.posKey) {
    return {
      validBoth: false,
      transposesToSamePosition: false,
      posKeyA: a.posKey,
      posKeyB: null,
      error: `Ordem B inválida: ${b.error}`,
    }
  }
  return {
    validBoth: true,
    transposesToSamePosition: a.posKey === b.posKey,
    posKeyA: a.posKey,
    posKeyB: b.posKey,
    error: null,
  }
}
