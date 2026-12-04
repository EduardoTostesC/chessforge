import type { Color } from 'chess.js'
import { formatScore, whiteAdvantageRatio } from '../domain/evaluation'
import type { EngineLine } from '../infrastructure/desktop'

type Props = {
  line?: EngineLine
  turn: Color
  flipped: boolean
  running: boolean
  orientation?: 'vertical' | 'horizontal'
}

function compactEvalLabel(line: EngineLine, turn: Color): string {
  const value = turn === 'w' ? line.score.value : -line.score.value
  if (line.score.kind === 'mate') {
    if (value === 0) return 'M0'
    return `M${Math.abs(value)}`
  }
  const pawns = Math.abs(value) / 100
  if (pawns >= 10) return Math.round(pawns).toString()
  return pawns.toFixed(1).replace('.', ',')
}

export function EvalBar({ line, turn, flipped, running, orientation = 'vertical' }: Props) {
  const ratio = line ? whiteAdvantageRatio(line, turn) : 0.5
  const whitePercent = Math.round(ratio * 1000) / 10
  const fullLabel = line ? formatScore(line, turn) : ''
  const compact = line ? compactEvalLabel(line, turn) : running ? '…' : '—'
  const whiteAhead = ratio >= 0.5
  const labelAtBottom = flipped ? !whiteAhead : whiteAhead

  return (
    <div
      className={`eval-bar ${orientation === 'horizontal' ? 'horizontal' : ''} ${flipped ? 'flipped' : ''} ${running ? 'running' : ''}`}
      role="meter"
      aria-label="Barra de avaliação da posição"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(whitePercent)}
      aria-valuetext={line ? `Avaliação ${fullLabel}` : 'Sem avaliação'}
      title={line ? `Avaliação: ${fullLabel}` : 'Analise a posição para preencher a barra'}
    >
      <div className="eval-fill-white" style={{ flexBasis: `${whitePercent}%` }} />
      <span className={`eval-label ${labelAtBottom ? 'bottom' : 'top'} ${whiteAhead ? 'on-white' : 'on-black'}`}>
        {compact}
      </span>
    </div>
  )
}
