import type { Color } from 'chess.js'
import type { EngineLine } from '../infrastructure/desktop'

export function formatScore(line: EngineLine, turn: Color) {
  const value = turn === 'w' ? line.score.value : -line.score.value
  const positive = value > 0 ? '+' : ''
  const lower = line.bound === 'lower' && turn === 'w' || line.bound === 'upper' && turn === 'b'
  const bound = line.bound === null ? '' : lower ? '≥ ' : '≤ '
  if (line.score.kind === 'mate') return `${bound}${positive}M${value === 0 ? 0 : value}`.replace('M-', '−M')
  return bound + positive + (value / 100).toFixed(2).replace('.', ',')
}

export function whiteWdl(line: EngineLine, turn: Color) {
  if (!line.wdl) return null
  const [win, draw, loss] = line.wdl
  return turn === 'w' ? [win, draw, loss] : [loss, draw, win]
}
