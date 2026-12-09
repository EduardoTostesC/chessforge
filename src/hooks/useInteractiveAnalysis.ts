import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Chess, Color, Square } from 'chess.js'
import { resolveProfileOptions, type AnyEngineProfile } from '../components/EnginePanel'
import type { EvalBarStatus } from '../components/EvalBar'
import { parseUciArrow } from '../domain/chess'
import { terminalWhiteEval, uciLineToWhiteEval, type WhiteEval } from '../domain/evaluation'
import {
  describeError,
  desktop,
  desktopAvailable,
  type Analysis,
  type Settings,
} from '../infrastructure/desktop'
import { mobileThermalController, registerBackgroundPause } from '../infrastructure/mobile-engine'

/**
 * Gerador global monotônico de `requestId` compartilhado entre todos os consumidores
 * (Análise, Revisão/Variantes, etc.) para evitar colisões na engine Stockfish persistente.
 */
let globalEngineRequestSeq = 100

export function nextEngineRequestId(): number {
  globalEngineRequestSeq += 1
  return globalEngineRequestSeq
}

export function buildPositionHistoryKey(rootFen: string, uciMoves: readonly string[], displayedFen: string): string {
  return `${rootFen}|${uciMoves.join(' ')}|${displayedFen}`
}

export type InteractiveAnalysisParams = {
  /** Ativa o controlador (ex.: tela visível e, na revisão, modo exploração ativo). */
  enabled: boolean
  /** Posição efetivamente exibida no tabuleiro. */
  position: Chess | null
  /** FEN completo da posição raiz da partida/estudo (para envio `position fen <root> moves ...`). */
  rootFen: string
  /** Sequência completa de lances UCI desde `rootFen` até a posição exibida. */
  uciMoves: readonly string[]
  /** Perfil de análise selecionado. */
  profile: AnyEngineProfile
  /** Dispara análise automaticamente após debounce sempre que a posição ou perfil mudar. */
  autoAnalyze: boolean
  /** Engine disponível (Stockfish embarcado ou executável configurado). */
  engineConfigured: boolean
  /** Ambiente mobile Android (ativa controle térmico e perfis mobile). */
  isMobile: boolean
  /** Preferências globais (threads/hash). */
  settings: Pick<Settings, 'analysisThreads' | 'analysisHashMb'>
  /** Tempo de debounce em ms para análise automática. */
  debounceMs?: number
}

export type InteractiveAnalysisState = {
  status: 'idle' | 'running' | 'cancelling'
  positionKey: string
  fen: string
  turn: Color
  activeResult: Analysis | null
  whiteEval: WhiteEval | null
  evalBarStatus: EvalBarStatus
  evalStatusLabel: string
  engineArrow: { from: Square; to: Square } | null
  error: string
  thermalNotice: string | null
  cancelledByUser: boolean
  isTerminal: boolean
  analyze: () => Promise<void>
  cancel: (manual?: boolean) => void
}

type StoredAnalysis = {
  positionKey: string
  fen: string
  turn: Color
  profile: AnyEngineProfile
  data: Analysis
}

export function useInteractiveAnalysis({
  enabled,
  position,
  rootFen,
  uciMoves,
  profile,
  autoAnalyze,
  engineConfigured,
  isMobile,
  settings,
  debounceMs = 260,
}: InteractiveAnalysisParams): InteractiveAnalysisState {
  const [status, setStatus] = useState<'idle' | 'running' | 'cancelling'>('idle')
  const [stored, setStored] = useState<StoredAnalysis | null>(null)
  const [error, setError] = useState('')
  const [thermalNotice, setThermalNotice] = useState<string | null>(null)
  const [cancelledKey, setCancelledKey] = useState<string | null>(null)

  const displayTokenRef = useRef(0)
  const runTokenRef = useRef(0)
  const activeRequestIdRef = useRef<number | null>(null)
  const autoSkipKeyRef = useRef<string | null>(null)
  const statusRef = useRef<'idle' | 'running' | 'cancelling'>('idle')
  statusRef.current = status

  const fen = useMemo(
    () => (position ? position.fen({ forceEnpassantSquare: true }) : ''),
    [position],
  )
  const turn: Color = position ? position.turn() : 'w'
  const uciMovesKey = uciMoves.join(' ')
  const positionKey = useMemo(
    () => (position ? buildPositionHistoryKey(rootFen, uciMoves, fen) : ''),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [position, rootFen, uciMovesKey, fen],
  )
  const requestTargetKey = `${positionKey}|${profile}`

  const terminalEval = useMemo(
    () => (position ? terminalWhiteEval(position) : null),
    [position],
  )

  // Só expõe o resultado se a identidade completa (raiz + histórico + FEN + perfil) coincidir exatamente!
  const activeResult = useMemo(() => {
    if (!enabled || !position || !stored) return null
    if (stored.positionKey !== positionKey || stored.profile !== profile) return null
    return stored.data
  }, [enabled, position, stored, positionKey, profile])

  const whiteEval: WhiteEval | null = useMemo(() => {
    if (!enabled || !position) return null
    if (terminalEval) return terminalEval
    const mainLine = activeResult?.lines[0]
    if (!mainLine) return null
    return uciLineToWhiteEval(mainLine, turn)
  }, [enabled, position, terminalEval, activeResult, turn])

  const engineArrow = useMemo(() => {
    if (!enabled || !position || terminalEval) return null
    const moveUci = activeResult?.bestMove ?? activeResult?.lines[0]?.pv[0]
    const parsed = parseUciArrow(moveUci)
    if (!parsed) return null
    // Valida que a seta corresponde de fato a um lance legal na posição atualmente exibida.
    const legal = position.moves({ verbose: true }).some(
      (mv) => mv.from === parsed.from && mv.to === parsed.to,
    )
    return legal ? parsed : null
  }, [enabled, position, terminalEval, activeResult])

  const cancel = useCallback((manual = false) => {
    if (manual && requestTargetKey) {
      autoSkipKeyRef.current = requestTargetKey
      setCancelledKey(requestTargetKey)
    }
    const reqToCancel = activeRequestIdRef.current
    displayTokenRef.current += 1
    if (statusRef.current !== 'running' || reqToCancel == null) return
    activeRequestIdRef.current = null
    statusRef.current = 'cancelling'
    setStatus('cancelling')
    setError('')
    void desktop.cancel(reqToCancel).catch((err) => {
      setError(describeError(err))
      statusRef.current = 'idle'
      setStatus('idle')
    })
  }, [requestTargetKey])

  // Ao mudar de posição, perfil ou desativar o modo, invalida resultados em voo e cancela busca anterior.
  useEffect(() => {
    autoSkipKeyRef.current = null
    setCancelledKey(null)
    setError('')
    if (statusRef.current !== 'idle' || activeRequestIdRef.current != null) {
      cancel(false)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [enabled, positionKey, profile])

  // Pausa automática ao enviar o app para segundo plano (especialmente no Android) e cancela ao desmontar.
  useEffect(() => {
    const unregPause = registerBackgroundPause(() => {
      if (statusRef.current !== 'idle') cancel(false)
    })
    return () => {
      unregPause()
      displayTokenRef.current += 1
      const req = activeRequestIdRef.current
      if (req != null) {
        activeRequestIdRef.current = null
        void desktop.cancel(req).catch(() => undefined)
      }
    }
  }, [cancel])

  const analyze = useCallback(async () => {
    if (!enabled || !position || !desktopAvailable) return
    if (terminalEval) {
      setError('')
      setCancelledKey(null)
      return
    }
    if (!engineConfigured) {
      setError('Engine indisponível. Verifique o Stockfish em Configurações.')
      return
    }

    const run = ++runTokenRef.current
    const display = ++displayTokenRef.current
    const requestId = nextEngineRequestId()
    activeRequestIdRef.current = requestId

    const targetFen = fen
    const targetTurn = turn
    const targetPositionKey = positionKey
    const targetProfile = profile
    const targetKey = `${targetPositionKey}|${targetProfile}`
    const history = uciMoves.length > 0 ? { rootFen, moves: [...uciMoves] } : undefined

    const baseOptions = resolveProfileOptions(targetProfile, isMobile)
    let boundedOptions = {
      ...baseOptions,
      threads: Math.min(baseOptions.threads, settings.analysisThreads ?? baseOptions.threads),
      hashMb: Math.min(baseOptions.hashMb, settings.analysisHashMb ?? baseOptions.hashMb),
    }

    if (isMobile) {
      const thermal = await mobileThermalController.evaluateState()
      if (displayTokenRef.current !== display) return
      setThermalNotice(thermal.reason)
      boundedOptions = mobileThermalController.applyThermalBudget(boundedOptions, thermal)
      mobileThermalController.markSearchStarted()
    } else {
      setThermalNotice(null)
    }

    autoSkipKeyRef.current = null
    setCancelledKey(null)
    setError('')
    statusRef.current = 'running'
    setStatus('running')

    try {
      const data = await desktop.analyze(targetFen, boundedOptions, history, {
        requestId,
        onEvent: (event) => {
          if (displayTokenRef.current !== display || event.requestId !== requestId) return
          if (event.event === 'progress') {
            setStored({
              positionKey: targetPositionKey,
              fen: targetFen,
              turn: targetTurn,
              profile: targetProfile,
              data: {
                requestId: event.requestId,
                engine: event.engine,
                nnueNetwork: event.nnueNetwork,
                bestMove: event.bestMove,
                depth: event.depth,
                seldepth: event.seldepth,
                nodes: event.nodes,
                nps: event.nps,
                elapsedMs: event.elapsedMs,
                lines: event.lines,
              },
            })
          }
        },
      })
      if (displayTokenRef.current === display) {
        setStored({
          positionKey: targetPositionKey,
          fen: targetFen,
          turn: targetTurn,
          profile: targetProfile,
          data,
        })
      }
    } catch (err) {
      const text = describeError(err)
      if (displayTokenRef.current === display && text !== 'Análise cancelada.') {
        autoSkipKeyRef.current = targetKey
        setError(text)
      }
    } finally {
      if (isMobile) {
        mobileThermalController.markSearchFinished()
      }
      if (runTokenRef.current === run) {
        activeRequestIdRef.current = null
        statusRef.current = 'idle'
        setStatus('idle')
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    enabled,
    position,
    terminalEval,
    engineConfigured,
    fen,
    turn,
    positionKey,
    profile,
    rootFen,
    uciMovesKey,
    isMobile,
    settings.analysisThreads,
    settings.analysisHashMb,
  ])

  // Auto-análise com debounce sempre que `enabled && autoAnalyze` estiver ativo.
  useEffect(() => {
    if (!enabled || !autoAnalyze || !desktopAvailable || !engineConfigured || !position || terminalEval) return
    if (status !== 'idle') return
    if (stored?.positionKey === positionKey && stored.profile === profile) return
    if (autoSkipKeyRef.current === requestTargetKey) return

    const timer = window.setTimeout(() => {
      if (statusRef.current === 'idle' && autoSkipKeyRef.current !== requestTargetKey) {
        void analyze()
      }
    }, debounceMs)
    return () => window.clearTimeout(timer)
  }, [
    enabled,
    autoAnalyze,
    engineConfigured,
    position,
    terminalEval,
    status,
    stored?.positionKey,
    stored?.profile,
    positionKey,
    profile,
    requestTargetKey,
    debounceMs,
    analyze,
  ])

  const cancelledByUser = cancelledKey === requestTargetKey
  const evalBarStatus: EvalBarStatus = useMemo(() => {
    if (whiteEval) return 'ready'
    if (status === 'running') return 'loading'
    if (error) return 'error'
    if (cancelledByUser) return 'cancelled'
    if (!desktopAvailable || !engineConfigured) return 'unavailable'
    if (enabled && autoAnalyze) return 'loading'
    return 'idle'
  }, [whiteEval, status, error, cancelledByUser, engineConfigured, enabled, autoAnalyze])

  const evalStatusLabel = useMemo(() => {
    switch (evalBarStatus) {
      case 'loading':
        return 'Analisando posição atual com o Stockfish…'
      case 'unavailable':
        return 'Engine indisponível nesta sessão'
      case 'cancelled':
        return 'Análise cancelada pelo usuário'
      case 'error':
        return error || 'Erro ao analisar a posição'
      case 'idle':
        return 'Aguardando análise'
      default:
        return ''
    }
  }, [evalBarStatus, error])

  return {
    status,
    positionKey,
    fen,
    turn,
    activeResult,
    whiteEval,
    evalBarStatus,
    evalStatusLabel,
    engineArrow,
    error,
    thermalNotice,
    cancelledByUser,
    isTerminal: Boolean(terminalEval),
    analyze,
    cancel,
  }
}
