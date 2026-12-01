import type { Color } from 'chess.js'
import type { EngineLine, EngineScore, MoveClassification } from '../infrastructure/desktop'

export function formatScore(line: EngineLine, turn: Color) {
  const value = turn === 'w' ? line.score.value : -line.score.value
  const positive = value > 0 ? '+' : ''
  const lower = (line.bound === 'lower' && turn === 'w') || (line.bound === 'upper' && turn === 'b')
  const bound = line.bound === null ? '' : lower ? '≥ ' : '≤ '
  if (line.score.kind === 'mate') {
    if (value === 0) return `${bound}${turn === 'w' ? '−' : '+'}M0`
    return `${bound}${positive}M${value}`.replace('M-', '−M')
  }
  return bound + positive + (value / 100).toFixed(2).replace('.', ',').replace(/^-/, '−')
}

export function formatWhiteScore(score: EngineScore, bound: 'upper' | 'lower' | null = null): string {
  const prefix = bound === 'lower' ? '≥ ' : bound === 'upper' ? '≤ ' : ''
  if (score.kind === 'mate') {
    if (score.value === 0) return `${prefix}M0`
    return score.value > 0 ? `${prefix}+M${score.value}` : `${prefix}−M${Math.abs(score.value)}`
  }
  const sign = score.value > 0 ? '+' : score.value < 0 ? '−' : ''
  return `${prefix}${sign}${(Math.abs(score.value) / 100).toFixed(2).replace('.', ',')}`
}

export function whiteAdvantageRatio(line: EngineLine, turn: Color): number {
  const value = turn === 'w' ? line.score.value : -line.score.value
  if (line.score.kind === 'mate') {
    if (value === 0) return turn === 'w' ? 0 : 1
    return value > 0 ? 1 : 0
  }
  // Curva logística baseada na fórmula pública do Lichess (https://lichess.org/page/accuracy).
  const winChance = 2 / (1 + Math.exp(-0.00368208 * value)) - 1
  return Math.min(0.97, Math.max(0.03, 0.5 + 0.5 * winChance))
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
  if (!line.wdl) return null
  const [win, draw, loss] = line.wdl
  return turn === 'w' ? [win, draw, loss] : [loss, draw, win]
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

export function classificationMeta(classification: MoveClassification): {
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
      return { label: 'Capivarada', symbol: '??', tone: 'blunder' }
    default:
      return { label: 'Incompleto', symbol: '…', tone: 'incomplete' }
  }
}
