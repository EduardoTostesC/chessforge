import type { Color } from 'chess.js'
import type { EngineLine } from '../infrastructure/desktop'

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

export function whiteAdvantageRatio(line: EngineLine, turn: Color): number {
  const value = turn === 'w' ? line.score.value : -line.score.value
  if (line.score.kind === 'mate') {
    if (value === 0) return turn === 'w' ? 0 : 1
    return value > 0 ? 1 : 0
  }
  // Curva logística inspirada na conversão cp→probabilidade de vitória do Lichess.
  const winChance = 2 / (1 + Math.exp(-0.00368208 * value)) - 1
  return Math.min(0.97, Math.max(0.03, 0.5 + 0.5 * winChance))
}

export function whiteWdl(line: EngineLine, turn: Color) {
  if (!line.wdl) return null
  const [win, draw, loss] = line.wdl
  return turn === 'w' ? [win, draw, loss] : [loss, draw, win]
}
