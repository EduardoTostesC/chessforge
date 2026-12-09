import type { Color } from 'chess.js'
import {
  formatWhiteEvalCompact,
  formatWhiteEvalFull,
  uciLineToWhiteEval,
  whiteAdvantageRatioFromWhiteEval,
  type WhiteEval,
} from '../domain/evaluation'
import type { EngineLine } from '../infrastructure/desktop'

export type EvalBarStatus = 'ready' | 'loading' | 'idle' | 'unavailable' | 'cancelled' | 'error'

type Props = {
  /** Avaliação já normalizada na perspectiva das Brancas (preferencial — evita inversão acidental). */
  whiteEval?: WhiteEval | null
  /** Compatibilidade: linha UCI na perspectiva de `turn`. Ignorado quando `whiteEval` é fornecido. */
  line?: EngineLine
  turn: Color
  flipped: boolean
  running: boolean
  status?: EvalBarStatus
  statusLabel?: string
  orientation?: 'vertical' | 'horizontal'
}

export function EvalBar({
  whiteEval,
  line,
  turn,
  flipped,
  running,
  status,
  statusLabel,
  orientation = 'vertical',
}: Props) {
  const resolved: WhiteEval | null = whiteEval !== undefined
    ? whiteEval
    : line
      ? uciLineToWhiteEval(line, turn)
      : null

  const effectiveStatus: EvalBarStatus = status ?? (resolved ? 'ready' : running ? 'loading' : 'idle')
  const isLoading = running || effectiveStatus === 'loading'
  const ratio = resolved ? whiteAdvantageRatioFromWhiteEval(resolved) : 0.5
  const whitePercent = Math.round(ratio * 1000) / 10
  const fullLabel = resolved ? formatWhiteEvalFull(resolved) : ''
  const compact = resolved
    ? formatWhiteEvalCompact(resolved)
    : isLoading
      ? '…'
      : '—'
  const whiteAhead = ratio >= 0.5
  const labelAtBottom = flipped ? !whiteAhead : whiteAhead

  const fallbackAriaText = statusLabel
    ?? (effectiveStatus === 'loading'
      ? 'Analisando posição atual…'
      : effectiveStatus === 'unavailable'
        ? 'Engine indisponível'
        : effectiveStatus === 'cancelled'
          ? 'Análise cancelada'
          : effectiveStatus === 'error'
            ? 'Erro na análise'
            : 'Sem avaliação')

  const ariaValueText = resolved
    ? resolved.terminalLabel
      ? `${resolved.terminalLabel} (${fullLabel})`
      : `Avaliação ${fullLabel}`
    : fallbackAriaText

  const titleText = resolved
    ? resolved.terminalLabel
      ? `${resolved.terminalLabel} (${fullLabel})`
      : `Avaliação: ${fullLabel}${resolved.depth != null && resolved.depth > 0 ? ` · Profundidade ${resolved.depth}` : ''}`
    : fallbackAriaText

  return (
    <div
      className={`eval-bar ${orientation === 'horizontal' ? 'horizontal' : ''} ${flipped ? 'flipped' : ''} ${isLoading ? 'running' : ''} ${!resolved ? 'neutral' : ''}`}
      role="meter"
      aria-label="Barra de avaliação da posição"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(whitePercent)}
      aria-valuetext={ariaValueText}
      data-eval-status={effectiveStatus}
      data-eval-score={resolved ? fullLabel : ''}
      title={titleText}
    >
      <div className="eval-fill-white" style={{ flexBasis: `${whitePercent}%` }} />
      <span className={`eval-label ${labelAtBottom ? 'bottom' : 'top'} ${whiteAhead ? 'on-white' : 'on-black'}`}>
        {compact}
      </span>
    </div>
  )
}
