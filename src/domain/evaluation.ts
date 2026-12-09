import type { Chess, Color } from 'chess.js'
import type { EngineLine, EngineScore, EvalSnapshot, MoveClassification } from '../infrastructure/desktop'

/**
 * Avaliação normalizada estritamente na perspectiva das BRANCAS.
 * Evita inversões duplicadas quando o lado a jogar ou a orientação do tabuleiro mudam.
 */
export type WhiteEval = {
  score: EngineScore
  bound: 'upper' | 'lower' | null
  sideToMove: Color
  depth?: number
  seldepth?: number | null
  nodes?: number | null
  nps?: number | null
  wdlWhite?: [number, number, number] | null
  terminal?: 'checkmate' | 'draw'
  terminalLabel?: string
}

/**
 * Converte uma linha UCI (sempre na perspectiva do lado a jogar `sideToMove`)
 * para o contrato explícito `WhiteEval` na perspectiva das Brancas.
 */
export function uciLineToWhiteEval(line: EngineLine, sideToMove: Color): WhiteEval {
  const isWhite = sideToMove === 'w'
  const score: EngineScore = isWhite
    ? { kind: line.score.kind, value: line.score.value }
    : { kind: line.score.kind, value: -line.score.value }
  const bound: 'upper' | 'lower' | null = line.bound == null
    ? null
    : isWhite
      ? line.bound
      : line.bound === 'lower'
        ? 'upper'
        : 'lower'
  const wdlWhite: [number, number, number] | null = line.wdl
    ? isWhite
      ? [line.wdl[0], line.wdl[1], line.wdl[2]]
      : [line.wdl[2], line.wdl[1], line.wdl[0]]
    : null
  return {
    score,
    bound,
    sideToMove,
    depth: line.depth,
    seldepth: line.seldepth ?? null,
    nodes: line.nodes ?? null,
    nps: line.nps ?? null,
    wdlWhite,
  }
}

/**
 * Converte um `EvalSnapshot` persistido (já na perspectiva das Brancas) para `WhiteEval`.
 */
export function evalSnapshotToWhiteEval(snapshot: EvalSnapshot | null | undefined, sideToMove: Color): WhiteEval | null {
  if (!snapshot) return null
  return {
    score: { kind: snapshot.whiteScore.kind, value: snapshot.whiteScore.value },
    bound: snapshot.bound ?? null,
    sideToMove,
    depth: snapshot.depth,
    nodes: snapshot.nodes ?? null,
    wdlWhite: snapshot.wdlWhite ? [snapshot.wdlWhite[0], snapshot.wdlWhite[1], snapshot.wdlWhite[2]] : null,
  }
}

/**
 * Determina a avaliação exata para posições terminais (xeque-mate ou empate regulamentar)
 * sem depender de resposta da engine nem inventar valores.
 */
export function terminalWhiteEval(position: Chess): WhiteEval | null {
  const sideToMove = position.turn()
  if (position.isCheckmate()) {
    return {
      score: { kind: 'mate', value: 0 },
      bound: null,
      sideToMove,
      depth: 0,
      wdlWhite: sideToMove === 'w' ? [0, 0, 1000] : [1000, 0, 0],
      terminal: 'checkmate',
      terminalLabel: sideToMove === 'w' ? 'Xeque-mate (vitória das Pretas)' : 'Xeque-mate (vitória das Brancas)',
    }
  }
  if (position.isStalemate()) {
    return {
      score: { kind: 'cp', value: 0 },
      bound: null,
      sideToMove,
      depth: 0,
      wdlWhite: [0, 1000, 0],
      terminal: 'draw',
      terminalLabel: 'Empate por afogamento',
    }
  }
  if (position.isInsufficientMaterial()) {
    return {
      score: { kind: 'cp', value: 0 },
      bound: null,
      sideToMove,
      depth: 0,
      wdlWhite: [0, 1000, 0],
      terminal: 'draw',
      terminalLabel: 'Empate por material insuficiente',
    }
  }
  if (position.isThreefoldRepetition()) {
    return {
      score: { kind: 'cp', value: 0 },
      bound: null,
      sideToMove,
      depth: 0,
      wdlWhite: [0, 1000, 0],
      terminal: 'draw',
      terminalLabel: 'Empate por tripla repetição',
    }
  }
  if (position.isDraw()) {
    return {
      score: { kind: 'cp', value: 0 },
      bound: null,
      sideToMove,
      depth: 0,
      wdlWhite: [0, 1000, 0],
      terminal: 'draw',
      terminalLabel: 'Empate regulamentar',
    }
  }
  return null
}

export function formatWhiteEvalFull(evalData: WhiteEval): string {
  const prefix = evalData.bound === 'lower' ? '≥ ' : evalData.bound === 'upper' ? '≤ ' : ''
  if (evalData.score.kind === 'mate') {
    if (evalData.score.value === 0) {
      return `${prefix}${evalData.sideToMove === 'w' ? '−' : '+'}M0`
    }
    return evalData.score.value > 0
      ? `${prefix}+M${evalData.score.value}`
      : `${prefix}−M${Math.abs(evalData.score.value)}`
  }
  const value = evalData.score.value
  const sign = value > 0 ? '+' : value < 0 ? '−' : ''
  return `${prefix}${sign}${(Math.abs(value) / 100).toFixed(2).replace('.', ',')}`
}

export function formatWhiteEvalCompact(evalData: WhiteEval): string {
  if (evalData.score.kind === 'mate') {
    if (evalData.score.value === 0) return 'M0'
    return `M${Math.abs(evalData.score.value)}`
  }
  const pawns = Math.abs(evalData.score.value) / 100
  if (pawns >= 10) return Math.round(pawns).toString()
  return pawns.toFixed(1).replace('.', ',')
}

export function whiteAdvantageRatioFromWhiteEval(evalData: WhiteEval): number {
  if (evalData.score.kind === 'mate') {
    if (evalData.score.value === 0) return evalData.sideToMove === 'w' ? 0 : 1
    return evalData.score.value > 0 ? 1 : 0
  }
  // Curva logística baseada na fórmula pública do Lichess (https://lichess.org/page/accuracy).
  const winChance = 2 / (1 + Math.exp(-0.00368208 * evalData.score.value)) - 1
  return Math.min(0.97, Math.max(0.03, 0.5 + 0.5 * winChance))
}

export function formatScore(line: EngineLine, turn: Color) {
  return formatWhiteEvalFull(uciLineToWhiteEval(line, turn))
}

export function formatWhiteScore(score: EngineScore, bound: 'upper' | 'lower' | null = null, sideToMove: Color = 'w'): string {
  const prefix = bound === 'lower' ? '≥ ' : bound === 'upper' ? '≤ ' : ''
  if (score.kind === 'mate') {
    if (score.value === 0) return `${prefix}${sideToMove === 'w' ? '−' : '+'}M0`
    return score.value > 0 ? `${prefix}+M${score.value}` : `${prefix}−M${Math.abs(score.value)}`
  }
  const sign = score.value > 0 ? '+' : score.value < 0 ? '−' : ''
  return `${prefix}${sign}${(Math.abs(score.value) / 100).toFixed(2).replace('.', ',')}`
}

export function whiteAdvantageRatio(line: EngineLine, turn: Color): number {
  return whiteAdvantageRatioFromWhiteEval(uciLineToWhiteEval(line, turn))
}

export function whiteWinPercentFromScore(score: EngineScore, sideToMoveAfter?: Color): number {
  if (score.kind === 'mate') {
    if (score.value === 0) return sideToMoveAfter === 'w' ? 0 : 100
    return score.value > 0 ? 100 : 0
  }
  const clamped = Math.max(-1000, Math.min(1000, score.value))
  const winChance = 2 / (1 + Math.exp(-0.00368208 * clamped)) - 1
  return Math.max(0, Math.min(100, 50 + 50 * winChance))
}

export function whiteWdl(line: EngineLine, turn: Color) {
  return uciLineToWhiteEval(line, turn).wdlWhite ?? null
}

/**
 * Formata a diferença de avaliação em peões equivalentes entre antes e depois (perspectiva das Brancas).
 */
export function formatEvalDelta(before: EvalSnapshot | null | undefined, after: EvalSnapshot | null | undefined): string {
  if (!before || !after) return '—'
  if (before.whiteScore.kind === 'mate' || after.whiteScore.kind === 'mate') {
    return `${formatWhiteScore(before.whiteScore, before.bound)} → ${formatWhiteScore(after.whiteScore, after.bound)}`
  }
  const diffPawns = (after.whiteScore.value - before.whiteScore.value) / 100
  const sign = diffPawns > 0 ? '+' : diffPawns < 0 ? '−' : ''
  return `${sign}${Math.abs(diffPawns).toFixed(2).replace('.', ',')}`
}

export function formatClockSeconds(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds)) return '—'
  const clamped = Math.max(0, Math.floor(seconds))
  const h = Math.floor(clamped / 3600)
  const m = Math.floor((clamped % 3600) / 60)
  const s = clamped % 60
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  return `${m}:${String(s).padStart(2, '0')}`
}

export function formatDurationSeconds(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds)) return '—'
  if (seconds < 60) return `${seconds.toFixed(seconds < 10 ? 1 : 0).replace('.', ',')} s`
  const mins = Math.floor(seconds / 60)
  const rem = Math.round(seconds % 60)
  return `${mins}m ${String(rem).padStart(2, '0')}s`
}

export function classificationMeta(
  classification: MoveClassification,
  options?: { informalBlunder?: boolean },
): {
  label: string
  symbol: string
  tone: string
} {
  switch (classification) {
    case 'best':
      return { label: 'Melhor lance', symbol: '★', tone: 'best' }
    case 'good':
      return { label: 'Bom lance', symbol: '✓', tone: 'good' }
    case 'inaccuracy':
      return { label: 'Imprecisão', symbol: '?!', tone: 'inaccuracy' }
    case 'mistake':
      return { label: 'Erro', symbol: '?', tone: 'mistake' }
    case 'blunder':
      return { label: options?.informalBlunder ? 'Capivarada' : 'Erro grave', symbol: '??', tone: 'blunder' }
    default:
      return { label: 'Análise incompleta', symbol: '…', tone: 'incomplete' }
  }
}
