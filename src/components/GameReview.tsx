import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  Activity,
  AlertTriangle,
  ArrowDownUp,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Clock,
  Cpu,
  Download,
  GitBranch,
  Maximize2,
  Minimize2,
  Pause,
  Play,
  RefreshCw,
  Square as StopIcon,
  Trash2,
  Undo2,
  X,
} from 'lucide-react'
import type { Color, Square } from 'chess.js'
import { Board } from './Board'
import { EvalBar, type EvalBarStatus } from './EvalBar'
import { profiles, resolveProfileOptions, type AnyEngineProfile, type Profile } from './EnginePanel'
import { PlayerStrip } from './PlayerStrip'
import { formatVariation, importStudy, parseUciArrow, positionAt, positionLabel, type Promotion } from '../domain/chess'
import {
  classificationMeta,
  evalSnapshotToWhiteEval,
  formatClockSeconds,
  formatDurationSeconds,
  formatEvalDelta,
  formatScore,
  formatWhiteEvalFull,
  formatWhiteScore,
  terminalWhiteEval,
  whiteWinPercentFromScore,
  type WhiteEval,
} from '../domain/evaluation'
import { computeMaterial } from '../domain/material'
import { useInteractiveAnalysis } from '../hooks/useInteractiveAnalysis'
import {
  describeError,
  desktop,
  desktopAvailable,
  type AnalysisQueueJob,
  type GameAnalysisDetail,
  type PlyEvaluation,
  type QueueSnapshot,
  type Settings,
} from '../infrastructure/desktop'
import { mobileEngineProfiles } from '../infrastructure/mobile-engine'
import type { ExplorationState } from './MoveHistory'

const queueStatusLabel: Record<AnalysisQueueJob['status'], string> = {
  queued: 'Na fila',
  running: 'Analisando',
  paused: 'Pausada',
  completed: 'Concluída',
  cancelled: 'Cancelada',
  failed: 'Erro',
}

function downloadText(filename: string, text: string) {
  const blob = new Blob([text], { type: 'application/x-chess-pgn;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = filename
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(url), 1000)
}

function sanitizeFileSlug(text: string) {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 32) || 'partida'
}

export function GameReview({
  active,
  gameId,
  initialPly,
  settings,
  engineConfigured,
  isMobile = false,
  informalBlunderLabel = false,
  onSelectGameId,
  onOpenSettings,
  onOpenCatalog,
  onAnalysisCompleted,
}: {
  active: boolean
  gameId: number | null
  initialPly?: number | null
  settings: Settings
  engineConfigured?: boolean
  isMobile?: boolean
  informalBlunderLabel?: boolean
  onSelectGameId: (id: number) => void
  onOpenSettings: () => void
  onOpenCatalog: () => void
  onAnalysisCompleted?: () => void
}) {
  const [detail, setDetail] = useState<GameAnalysisDetail | null>(null)
  const [loadingDetail, setLoadingDetail] = useState(false)
  const [detailError, setDetailError] = useState('')
  const [queue, setQueue] = useState<QueueSnapshot | null>(null)
  const [queueError, setQueueError] = useState('')
  const [profile, setProfile] = useState<Profile>('Padrão')
  const [variantProfile, setVariantProfile] = useState<AnyEngineProfile>(() => (isMobile ? 'Equilibrado' : 'Padrão'))
  const [forceReprocess, setForceReprocess] = useState(false)
  const [cursor, setCursor] = useState(0)
  const [flipped, setFlipped] = useState(false)
  const [focusMode, setFocusMode] = useState(false)
  const [queueManagerOpen, setQueueManagerOpen] = useState(false)
  const [exploration, setExploration] = useState<ExplorationState | null>(null)
  const [hoverArrow, setHoverArrow] = useState<{ from: Square; to: Square } | null>(null)
  const [feedback, setFeedback] = useState<{ text: string; error?: boolean } | null>(null)
  const [exporting, setExporting] = useState(false)
  const [busyAction, setBusyAction] = useState(false)

  const effectiveEngineConfigured = engineConfigured ?? Boolean(settings.enginePath)
  const prevActiveJobRef = useRef<{ jobId: number; gameId: number | null } | null>(null)
  const detailLoadTokenRef = useRef(0)
  const onAnalysisCompletedRef = useRef(onAnalysisCompleted)
  onAnalysisCompletedRef.current = onAnalysisCompleted
  const gameIdRef = useRef(gameId)
  gameIdRef.current = gameId

  const loadDetail = useCallback(async (targetId: number | null, silent = false) => {
    const token = ++detailLoadTokenRef.current
    if (!desktopAvailable || targetId == null) {
      setDetail(null)
      setLoadingDetail(false)
      setDetailError('')
      return
    }
    if (!silent) {
      setLoadingDetail(true)
      setDetailError('')
    }
    try {
      const loaded = await desktop.loadGameAnalysis(targetId)
      // Protege contra respostas atrasadas quando o usuário alternou rapidamente de partida.
      if (detailLoadTokenRef.current !== token || gameIdRef.current !== targetId) return
      setDetail(loaded)
      setDetailError('')
    } catch (error) {
      if (detailLoadTokenRef.current !== token || gameIdRef.current !== targetId) return
      if (!silent) setDetailError(describeError(error))
    } finally {
      if (detailLoadTokenRef.current === token && !silent) {
        setLoadingDetail(false)
      }
    }
  }, [])

  const loadQueue = useCallback(async () => {
    if (!desktopAvailable) return
    try {
      const snap = await desktop.getAnalysisQueue()
      if (snap && Array.isArray(snap.jobs)) {
        setQueue(snap)
        setQueueError('')
        const prev = prevActiveJobRef.current
        if (prev !== null && snap.activeJobId !== prev.jobId) {
          onAnalysisCompletedRef.current?.()
          // Só recarrega silenciosamente se o job concluído pertencer à partida aberta, sem resetar cursor/variante!
          if (gameIdRef.current != null && (prev.gameId == null || prev.gameId === gameIdRef.current)) {
            void loadDetail(gameIdRef.current, true)
          }
        }
        prevActiveJobRef.current = snap.activeJobId != null
          ? { jobId: snap.activeJobId, gameId: snap.activeGameId ?? null }
          : null
      }
    } catch (error) {
      setQueueError(describeError(error))
    }
  }, [loadDetail])

  // Ao abrir ou trocar de partida explicitamente, carrega a nova partida e reseta variante/cursor.
  useEffect(() => {
    if (!active || !desktopAvailable) return
    void loadQueue()
    setHoverArrow(null)
    if (gameId != null) {
      setCursor(initialPly != null && initialPly > 0 ? initialPly : 0)
      setExploration(null)
      void loadDetail(gameId, false)
    } else {
      setDetail(null)
      setExploration(null)
      setCursor(0)
    }
  }, [active, gameId, initialPly, loadDetail, loadQueue])

  // Polling leve enquanto há jobs ativos/na fila na tela de revisão.
  useEffect(() => {
    if (!active || !desktopAvailable) return
    const hasPending = Boolean(
      queue && (queue.activeJobId != null || queue.jobs.some((job) => job.status === 'queued' || job.status === 'running')),
    )
    const interval = window.setInterval(() => {
      void loadQueue()
    }, hasPending ? 900 : 4000)
    return () => window.clearInterval(interval)
  }, [active, queue, loadQueue])

  const study = useMemo(() => {
    if (!detail?.pgn) return null
    try {
      return importStudy(detail.pgn, 'pgn')
    } catch {
      return null
    }
  }, [detail?.pgn])

  const position = useMemo(() => {
    if (!study) return null
    if (!exploration) return positionAt(study, Math.min(cursor, study.moves.length))
    const board = positionAt(study, exploration.anchor)
    for (const mv of exploration.moves.slice(0, exploration.index)) board.move(mv)
    return board
  }, [study, cursor, exploration])

  const displayedFen = useMemo(
    () => (position ? position.fen({ forceEnpassantSquare: true }) : ''),
    [position],
  )

  const explorationUciMoves = useMemo(() => {
    if (!study || !exploration) return []
    return [
      ...study.moves.slice(0, exploration.anchor).map((mv) => mv.lan),
      ...exploration.moves.slice(0, exploration.index).map((mv) => mv.lan),
    ]
  }, [study, exploration])

  // Controlador compartilhado de análise em tempo real para o MODO EXPLORAÇÃO DE VARIANTES.
  const variantAnalysis = useInteractiveAnalysis({
    enabled: active && Boolean(exploration) && Boolean(study) && Boolean(position),
    position,
    rootFen: study?.root ?? '',
    uciMoves: explorationUciMoves,
    profile: variantProfile,
    autoAnalyze: true,
    engineConfigured: effectiveEngineConfigured,
    isMobile,
    settings,
    debounceMs: 180,
  })

  const material = useMemo(() => (position ? computeMaterial(position) : null), [position])

  const currentPlyEval: PlyEvaluation | undefined = detail && cursor > 0 ? detail.moves[cursor - 1] : undefined

  // Avaliação histórica do MODO REVISÃO (estritamente vinculada ao cursor real da partida).
  const historicalWhiteEval: WhiteEval | null = useMemo(() => {
    if (!detail || !position || exploration) return null
    const terminal = terminalWhiteEval(position)
    if (terminal) return terminal
    if (cursor === 0) {
      const initialTurn: Color = position.turn()
      return evalSnapshotToWhiteEval(detail.moves[0]?.evalBefore, initialTurn)
    }
    const ply = detail.moves[cursor - 1]
    if (!ply?.evalAfter) return null
    const turnAfter: Color = ply.side === 'white' ? 'b' : 'w'
    return evalSnapshotToWhiteEval(ply.evalAfter, turnAfter)
  }, [detail, position, exploration, cursor])

  // Contrato unificado da EvalBar: separa totalmente Modo Revisão vs. Modo Exploração.
  const activeEvalBarWhiteEval: WhiteEval | null = exploration ? variantAnalysis.whiteEval : historicalWhiteEval
  const activeEvalBarRunning = Boolean(exploration && variantAnalysis.status === 'running')
  const activeEvalBarStatus: EvalBarStatus = exploration
    ? variantAnalysis.evalBarStatus
    : historicalWhiteEval
      ? 'ready'
      : 'idle'
  const activeEvalBarLabel = exploration
    ? variantAnalysis.evalStatusLabel
    : historicalWhiteEval
      ? undefined
      : 'Sem avaliação armazenada para esta posição'

  const criticalPlies = detail?.summary.criticalPlies ?? []
  const prevCritical = useMemo(
    () => [...criticalPlies].reverse().find((ply) => ply < cursor) ?? null,
    [criticalPlies, cursor],
  )
  const nextCritical = useMemo(
    () => criticalPlies.find((ply) => ply > cursor) ?? null,
    [criticalPlies, cursor],
  )

  const hasClocks = useMemo(
    () => Boolean(detail?.moves.some((mv) => mv.clockSec != null)),
    [detail?.moves],
  )

  const chartPoints = useMemo(() => {
    if (!detail?.moves.length) return []
    const pts: { ply: number; winPct: number; classification: PlyEvaluation['classification'] | 'start'; isCritical: boolean; san: string }[] = []
    const firstBefore = detail.moves[0]?.evalBefore
    pts.push({
      ply: 0,
      winPct: firstBefore ? whiteWinPercentFromScore(firstBefore.whiteScore, 'w') : 50,
      classification: 'start',
      isCritical: false,
      san: 'Início',
    })
    for (const mv of detail.moves) {
      const pct = mv.evalAfter
        ? whiteWinPercentFromScore(mv.evalAfter.whiteScore, mv.side === 'white' ? 'b' : 'w')
        : (pts.at(-1)?.winPct ?? 50)
      pts.push({
        ply: mv.ply,
        winPct: pct,
        classification: mv.classification,
        isCritical: mv.isCritical,
        san: mv.moveSan,
      })
    }
    return pts
  }, [detail?.moves])

  const activeMoveRows = useMemo(() => {
    if (!detail) return []
    const rows: { number: number; white?: PlyEvaluation; black?: PlyEvaluation }[] = []
    for (const mv of detail.moves) {
      const moveNumber = Math.ceil(mv.ply / 2)
      const last = rows.at(-1)
      const row = last?.number === moveNumber ? last : { number: moveNumber }
      if (row !== last) rows.push(row)
      if (mv.side === 'white') row.white = mv
      else row.black = mv
    }
    return rows
  }, [detail])

  function buildProfileOptions() {
    const base = resolveProfileOptions(profile, isMobile)
    return {
      ...base,
      threads: Math.min(base.threads, settings.analysisThreads ?? 2),
      hashMb: Math.min(base.hashMb, settings.analysisHashMb ?? 64),
    }
  }

  async function enqueueSingleGame(targetId: number, reprocess: boolean) {
    if (!effectiveEngineConfigured) {
      setFeedback({ text: 'Engine Stockfish indisponível. Verifique Configurações antes de iniciar a análise.', error: true })
      return
    }
    setBusyAction(true)
    setFeedback(null)
    try {
      const added = await desktop.enqueueAnalysisGames({
        gameIds: [targetId],
        profileName: profile,
        options: buildProfileOptions(),
        forceReprocess: reprocess,
        prioritize: true,
      })
      setFeedback({
        text: added > 0
          ? 'Partida adicionada com prioridade máxima na fila de análise.'
          : 'A partida já está na fila ou já possui análise concluída com esta configuração (marque Reprocessar para refazer).',
      })
      await loadQueue()
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setBusyAction(false)
    }
  }

  async function enqueueUnanalyzed() {
    if (!effectiveEngineConfigured) {
      setFeedback({ text: 'Engine Stockfish indisponível. Verifique Configurações antes de iniciar a análise em lote.', error: true })
      return
    }
    setBusyAction(true)
    setFeedback(null)
    try {
      const count = await desktop.enqueueUnanalyzedGames(profile, buildProfileOptions(), 100)
      setFeedback({
        text: count > 0
          ? `${count} ${count === 1 ? 'partida não avaliada enfileirada' : 'partidas não avaliadas enfileiradas'} (mais recentes priorizadas).`
          : 'Todas as partidas do catálogo já foram avaliadas ou já estão na fila.',
      })
      await loadQueue()
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setBusyAction(false)
    }
  }

  async function togglePauseQueue() {
    setBusyAction(true)
    try {
      if (queue?.paused) {
        await desktop.resumeAnalysisQueue()
        setFeedback({ text: 'Fila de análise retomada.' })
      } else {
        await desktop.pauseAnalysisQueue()
        setFeedback({ text: 'Fila de análise pausada. O estado permanece salvo após reinício.' })
      }
      await loadQueue()
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setBusyAction(false)
    }
  }

  async function cancelAllJobs() {
    setBusyAction(true)
    try {
      const count = await desktop.cancelAllAnalysisJobs()
      setFeedback({ text: `${count} ${count === 1 ? 'item cancelado' : 'itens cancelados'} na fila.` })
      await loadQueue()
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setBusyAction(false)
    }
  }

  async function clearFinishedJobs() {
    setBusyAction(true)
    try {
      await desktop.clearFinishedAnalysisJobs()
      await loadQueue()
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setBusyAction(false)
    }
  }

  async function clearCache() {
    setBusyAction(true)
    try {
      const removed = await desktop.clearPositionEvalCache()
      setFeedback({ text: `Cache limpo (${removed} posições removidas).` })
      await loadQueue()
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setBusyAction(false)
    }
  }

  async function handleExportAnnotatedPgn() {
    if (!detail) return
    setExporting(true)
    setFeedback(null)
    try {
      const annotated = await desktop.exportAnnotatedPgn(detail.gameId)
      const name = `chessforge-${sanitizeFileSlug(detail.white || 'brancas')}-x-${sanitizeFileSlug(detail.black || 'pretas')}-anotada.pgn`
      downloadText(name, annotated)
      setFeedback({ text: 'PGN anotado exportado. O PGN original no catálogo permaneceu intacto.' })
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setExporting(false)
    }
  }

  function playOnReviewBoard(from: Square, to: Square, promotion?: Promotion) {
    if (!study) return
    try {
      const anchor = exploration ? exploration.anchor : cursor
      const prefix = exploration ? exploration.moves.slice(0, exploration.index) : []
      const board = positionAt(study, anchor)
      for (const step of prefix) board.move(step)
      const played = board.move({ from, to, promotion })
      const nextMoves = [...prefix, played]
      setHoverArrow(null)
      setExploration({ anchor, moves: nextMoves, index: nextMoves.length })
    } catch {
      // Lance ilegal ignorado defensivamente.
    }
  }

  function playUciInExploration(uci: string) {
    const parsed = parseUciArrow(uci)
    if (!parsed) return
    const promo = uci.length === 5 ? (uci[4] as Promotion) : undefined
    playOnReviewBoard(parsed.from, parsed.to, promo)
  }

  function exploreVariation(pvUci: string[], anchorPly: number) {
    if (!study || !pvUci.length) return
    try {
      const board = positionAt(study, anchorPly)
      const moves = []
      for (const uci of pvUci.slice(0, 8)) {
        const parsed = parseUciArrow(uci)
        if (!parsed) break
        const promo = uci.length === 5 ? (uci[4] as Promotion) : undefined
        const played = board.move({ from: parsed.from, to: parsed.to, promotion: promo })
        moves.push(played)
      }
      if (moves.length) {
        setHoverArrow(null)
        setExploration({ anchor: anchorPly, moves, index: 1 })
      }
    } catch {
      // Ignora variante inválida.
    }
  }

  function exitExploration() {
    setHoverArrow(null)
    setExploration(null)
  }

  // Seta da engine:
  // - Em Modo Exploração: usa estritamente a melhor jogada legal da análise da variante atual.
  // - Em Modo Revisão: só desenha se corresponder a um lance legal na posição efetivamente exibida!
  const activeEngineArrow = useMemo(() => {
    if (!position) return null
    if (exploration) return variantAnalysis.engineArrow
    // Na posição atual da partida (após `cursor` lances), a recomendação válida para *esta* posição
    // é o melhor lance previsto antes do próximo lance (`detail.moves[cursor]`), nunca de `fenBefore`.
    const nextPly = detail?.moves[cursor]
    if (!nextPly?.bestMoveUci) return null
    const parsed = parseUciArrow(nextPly.bestMoveUci)
    if (!parsed) return null
    const legal = position.moves({ verbose: true }).some(
      (mv) => mv.from === parsed.from && mv.to === parsed.to,
    )
    return legal ? parsed : null
  }, [position, exploration, variantAnalysis.engineArrow, detail?.moves, cursor])

  // Seta de preview: só desenha se for legal na posição efetivamente exibida!
  const safePreviewArrow = useMemo(() => {
    if (!hoverArrow || !position) return null
    const legal = position.moves({ verbose: true }).some(
      (mv) => mv.from === hoverArrow.from && mv.to === hoverArrow.to,
    )
    return legal ? hoverArrow : null
  }, [hoverArrow, position])

  const lastMove = useMemo(() => {
    if (!study) return undefined
    if (exploration) {
      return exploration.moves[exploration.index - 1] ?? study.moves[exploration.anchor - 1]
    }
    return study.moves[cursor - 1]
  }, [study, cursor, exploration])

  if (!desktopAvailable) {
    return (
      <section className="panel">
        <div className="panel-body">
          <p className="muted">A revisão lance a lance com Stockfish integrado está disponível no aplicativo instalado para Windows e Android.</p>
        </div>
      </section>
    )
  }

  const topColor = flipped ? 'w' : 'b'
  const bottomColor = flipped ? 'b' : 'w'
  const activeJobForGame = queue?.jobs.find(
    (job) => job.gameId === gameId && (job.status === 'running' || job.status === 'queued' || job.status === 'paused'),
  )
  const variantCatalog = isMobile ? mobileEngineProfiles : profiles
  const blunderCountLabel = informalBlunderLabel ? 'Capivaradas' : 'Erros graves'
  const activeJobsCount = queue?.jobs.filter((j) => j.status === 'queued' || j.status === 'running').length ?? 0

  return (
    <div className={`review-layout ${focusMode ? 'focus-mode' : ''}`}>
      {feedback && (
        <div className={`feedback feedback-row ${feedback.error ? 'error' : ''}`} role={feedback.error ? 'alert' : 'status'}>
          <span>{feedback.text}</span>
          <button type="button" className="icon-button compact-icon" aria-label="Fechar aviso" onClick={() => setFeedback(null)}>
            <X size={15} />
          </button>
        </div>
      )}

      {/* Barra compacta da fila de análise (ocultável no Modo de concentração) */}
      {!focusMode && (
        <section className="panel review-queue-panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><Activity size={19} /></span>
              <div>
                <h2>Fila de análise</h2>
                <p>
                  {queue
                    ? queue.activeJobId != null
                      ? `Analisando lance ${queue.activePly}/${queue.activeTotalPlies || '—'} · ${queue.cacheStats.analyzedGames} partidas revisadas`
                      : queue.paused
                        ? `Fila pausada · ${queue.cacheStats.analyzedGames} partidas revisadas`
                        : `${queue.cacheStats.analyzedGames} ${queue.cacheStats.analyzedGames === 1 ? 'partida revisada' : 'partidas revisadas'}${activeJobsCount > 0 ? ` · ${activeJobsCount} na fila` : ''}`
                    : 'Analise partidas individuais ou pendentes em segundo plano'}
                </p>
              </div>
            </div>
            <div className="row wrap">
              {gameId != null && (
                <button
                  type="button"
                  className="control accent compact"
                  disabled={busyAction || !effectiveEngineConfigured}
                  onClick={() => enqueueSingleGame(gameId, forceReprocess)}
                >
                  <Play size={14} /> {detail ? 'Reanalisar partida' : 'Analisar partida'}
                </button>
              )}
              <button
                type="button"
                className="control compact"
                disabled={busyAction || !effectiveEngineConfigured}
                onClick={enqueueUnanalyzed}
              >
                <RefreshCw size={14} /> Analisar não avaliadas
              </button>
              <button
                type="button"
                className="control subtle compact"
                aria-expanded={queueManagerOpen}
                onClick={() => setQueueManagerOpen((v) => !v)}
              >
                <ChevronDown size={14} style={{ transform: queueManagerOpen ? 'rotate(180deg)' : undefined, transition: 'transform 150ms ease' }} />
                {queueManagerOpen ? 'Ocultar fila e cache' : 'Gerenciar fila'}
              </button>
            </div>
          </header>

          {!effectiveEngineConfigured && (
            <div className="panel-body row between wrap">
              <span className="muted">Stockfish não disponível nesta sessão. Verifique as Configurações da engine.</span>
              <button type="button" className="control accent compact" onClick={onOpenSettings}>Abrir Configurações</button>
            </div>
          )}

          {queueError && <p className="panel-body error" role="alert">{queueError}</p>}

          {queue?.interactivePreempted && (
            <div className="panel-body review-banner" role="status">
              <AlertTriangle size={15} />
              <span>A análise em segundo plano cedeu prioridade temporariamente à sua análise no tabuleiro.</span>
            </div>
          )}

          {queueManagerOpen && (
            <div className="panel-body review-advanced-drawer">
              <div className="row between wrap" style={{ gap: 10, marginBottom: 10 }}>
                <div className="row wrap">
                  <label className="row muted" style={{ gap: 6 }}>
                    <span>Perfil da fila:</span>
                    <select
                      aria-label="Perfil de análise da fila"
                      value={profile}
                      onChange={(event) => setProfile(event.target.value as Profile)}
                    >
                      {Object.keys(profiles).map((opt) => (
                        <option key={opt} value={opt}>{opt}</option>
                      ))}
                    </select>
                  </label>
                  <label className="auto-analyze-toggle compact-toggle">
                    <input
                      type="checkbox"
                      checked={forceReprocess}
                      onChange={(event) => setForceReprocess(event.target.checked)}
                    />
                    Reprocessar
                  </label>
                </div>
                <div className="row wrap">
                  <button type="button" className="control subtle compact" disabled={busyAction} onClick={togglePauseQueue}>
                    {queue?.paused ? <><Play size={14} /> Retomar fila</> : <><Pause size={14} /> Pausar fila</>}
                  </button>
                  <button type="button" className="control subtle compact" disabled={busyAction} onClick={cancelAllJobs}>
                    <StopIcon size={13} /> Cancelar pendentes
                  </button>
                  <button type="button" className="control subtle compact" disabled={busyAction} onClick={clearCache} title="Limpa o cache local de posições avaliadas">
                    <Trash2 size={14} /> Limpar cache
                  </button>
                </div>
              </div>
              {queue && (
                <p className="muted" style={{ fontSize: '0.82rem', margin: 0 }}>
                  Detalhes técnicos: {queue.cacheStats.entries} posições em cache ({queue.cacheStats.totalHits} reaproveitamentos) · metodologia {queue.algoVersion}
                </p>
              )}
            </div>
          )}

          {queue && queue.jobs.length > 0 && (queueManagerOpen || queue.activeJobId != null || gameId == null) && (
            <div className="panel-body queue-list-wrap">
              <div className="row between wrap" style={{ marginBottom: 8 }}>
                <span className="muted">
                  {queue.activeJobId != null
                    ? `Em andamento: lance ${queue.activePly}/${queue.activeTotalPlies || '—'}`
                    : 'Partidas recentes na fila'}
                </span>
                <button type="button" className="control subtle compact" onClick={clearFinishedJobs}>
                  Limpar concluídas
                </button>
              </div>
              <div className="queue-jobs-grid">
                {queue.jobs.slice(0, 8).map((job) => {
                  const pct = job.totalPlies > 0 ? Math.min(100, Math.round((job.currentPly / job.totalPlies) * 100)) : 0
                  return (
                    <div key={job.id} className={`queue-job-card status-${job.status}`}>
                      <div className="row between">
                        <button
                          type="button"
                          className="queue-job-title"
                          onClick={() => onSelectGameId(job.gameId)}
                          title="Abrir revisão desta partida"
                        >
                          {job.white || 'Brancas'} × {job.black || 'Pretas'}
                        </button>
                        <span className={`queue-status-pill status-${job.status}`}>
                          {queueStatusLabel[job.status]}
                        </span>
                      </div>
                      <div className="row between muted queue-job-meta">
                        <span>{job.profileName} · {job.playedOn || `#${job.gameId}`}</span>
                        <span>{job.status === 'running' ? `${job.currentPly}/${job.totalPlies} (${pct}%)` : `${job.totalPlies} meios-lances`}</span>
                      </div>
                      {job.status === 'running' && (
                        <div className="queue-progress-track">
                          <div className="queue-progress-fill" style={{ width: `${pct}%` }} />
                        </div>
                      )}
                      {job.errorMessage && <p className="error queue-job-error">{job.errorMessage}</p>}
                      {(job.status === 'queued' || job.status === 'running' || job.status === 'paused') && (
                        <div className="row" style={{ marginTop: 6 }}>
                          <button
                            type="button"
                            className="control subtle compact"
                            onClick={() => desktop.cancelAnalysisJob(job.id).then(loadQueue)}
                          >
                            Cancelar
                          </button>
                        </div>
                      )}
                    </div>
                  )
                })}
              </div>
            </div>
          )}
        </section>
      )}

      {/* Conteúdo principal de revisão da partida */}
      {gameId == null ? (
        <section className="panel">
          <div className="panel-body row between wrap">
            <div>
              <h3>Nenhuma partida selecionada para revisão</h3>
              <p className="muted">Escolha uma partida em Minhas partidas ou clique em uma partida concluída na fila acima.</p>
            </div>
            <button type="button" className="control accent" onClick={onOpenCatalog}>Abrir Minhas partidas</button>
          </div>
        </section>
      ) : loadingDetail ? (
        <section className="panel"><div className="panel-body muted" role="status">Carregando revisão da partida…</div></section>
      ) : detailError ? (
        <section className="panel"><div className="panel-body error" role="alert">{detailError}</div></section>
      ) : !detail ? (
        <section className="panel">
          <div className="panel-body row between wrap">
            <div>
              <h3>Partida ainda não analisada</h3>
              <p className="muted">
                {activeJobForGame
                  ? `Esta partida está ${queueStatusLabel[activeJobForGame.status].toLowerCase()} na fila (${activeJobForGame.currentPly}/${activeJobForGame.totalPlies} meios-lances).`
                  : 'Clique em "Analisar partida agora" para gerar precisão, gráfico de avaliação, momentos críticos e alternativas.'}
              </p>
            </div>
            {!activeJobForGame && (
              <button
                type="button"
                className="control accent"
                disabled={!effectiveEngineConfigured || busyAction}
                onClick={() => enqueueSingleGame(gameId, false)}
              >
                <Play size={15} /> Analisar partida agora
              </button>
            )}
          </div>
        </section>
      ) : (
        <>
          {/* Resumo compacto da partida, precisão e gráfico (ocultável no Modo de concentração) */}
          {!focusMode && (
            <section className="panel review-summary-panel">
              <header className="panel-heading">
                <div>
                  <h2>{detail.white || 'Brancas'} × {detail.black || 'Pretas'}</h2>
                  <p>
                    {[
                      detail.eco,
                      detail.openingName,
                      detail.playedOn,
                      detail.result !== '*' ? detail.result : '',
                      `Perfil ${detail.profileName} · Profundidade ${detail.budget.depth}`,
                    ].filter(Boolean).join(' · ')}
                  </p>
                </div>
                <div className="row wrap">
                  <span className={`coverage-pill ${detail.summary.coveragePct < 100 || detail.summary.lowConfidencePlies > 0 ? 'warn' : ''}`}>
                    Cobertura {detail.summary.coveragePct.toLocaleString('pt-BR')}% ({detail.summary.evaluatedPlies}/{detail.summary.totalPlies})
                  </span>
                  <button
                    type="button"
                    className="control compact"
                    disabled={exporting}
                    onClick={handleExportAnnotatedPgn}
                  >
                    <Download size={15} /> {exporting ? 'Exportando…' : 'Exportar PGN anotado'}
                  </button>
                </div>
              </header>

              {(detail.summary.coveragePct < 100 || detail.summary.lowConfidencePlies > 0) && (
                <div className="panel-body review-banner" role="status">
                  <AlertTriangle size={15} />
                  <span>
                    {detail.summary.coveragePct < 100
                      ? `Análise parcial (${detail.summary.coveragePct}% avaliado). `
                      : ''}
                    {detail.summary.lowConfidencePlies > 0
                      ? `${detail.summary.lowConfidencePlies} ${detail.summary.lowConfidencePlies === 1 ? 'lance possui' : 'lances possuem'} baixa confiança ou profundidades incompatíveis e não são tratados como perdas definitivas.`
                      : ''}
                  </span>
                </div>
              )}

              <div className="panel-body review-players-grid">
                {[
                  {
                    label: 'Brancas',
                    name: detail.white || 'Brancas',
                    elo: detail.whiteElo,
                    accuracy: detail.summary.whiteAccuracy,
                    acpl: detail.summary.whiteAcpl,
                    acplSamples: detail.summary.whiteAcplSamples,
                    counts: detail.summary.whiteCounts,
                  },
                  {
                    label: 'Pretas',
                    name: detail.black || 'Pretas',
                    elo: detail.blackElo,
                    accuracy: detail.summary.blackAccuracy,
                    acpl: detail.summary.blackAcpl,
                    acplSamples: detail.summary.blackAcplSamples,
                    counts: detail.summary.blackCounts,
                  },
                ].map((player) => (
                  <div key={player.label} className="review-player-card">
                    <div className="row between">
                      <div>
                        <span className="muted review-side-label">{player.label}</span>
                        <h3>{player.name}{player.elo != null ? ` (${player.elo})` : ''}</h3>
                      </div>
                      <div className="review-accuracy-box">
                        <span className="muted" style={{ fontSize: '0.74rem' }}>Precisão da partida</span>
                        <strong>{player.accuracy != null ? `${player.accuracy.toLocaleString('pt-BR')}%` : '—'}</strong>
                        <span className="muted" title="Perda média em centipeões (ACPL)">
                          Perda média: {player.acpl != null ? `${player.acpl.toLocaleString('pt-BR')} cp` : '—'} ({player.acplSamples} lances)
                        </span>
                      </div>
                    </div>
                    <div className="review-category-pills">
                      <span className="cat-pill tone-best">★ Melhores: {player.counts.best}</span>
                      <span className="cat-pill tone-good">✓ Bons: {player.counts.good}</span>
                      <span className="cat-pill tone-inaccuracy">?! Imprecisões: {player.counts.inaccuracy}</span>
                      <span className="cat-pill tone-mistake">? Erros: {player.counts.mistake}</span>
                      <span className="cat-pill tone-blunder">?? {blunderCountLabel}: {player.counts.blunder}</span>
                      {player.counts.incomplete > 0 && (
                        <span className="cat-pill tone-incomplete">… Incompletos: {player.counts.incomplete}</span>
                      )}
                    </div>
                  </div>
                ))}
              </div>

              {/* Gráfico interativo de avaliação */}
              <div className="panel-body review-chart-section">
                <div className="row between wrap" style={{ marginBottom: 8 }}>
                  <div>
                    <h3>Gráfico de avaliação</h3>
                    <p className="muted">Chance estimada das Brancas ao longo da partida. Clique em qualquer ponto para ir ao lance.</p>
                  </div>
                  <div className="row wrap">
                    <button
                      type="button"
                      className="control subtle compact"
                      disabled={prevCritical == null}
                      onClick={() => { if (prevCritical != null) { exitExploration(); setCursor(prevCritical) } }}
                    >
                      <ChevronLeft size={14} /> Crítico anterior
                    </button>
                    <span className="muted mono-tag">
                      {criticalPlies.length} {criticalPlies.length === 1 ? 'momento crítico' : 'momentos críticos'}
                    </span>
                    <button
                      type="button"
                      className="control subtle compact"
                      disabled={nextCritical == null}
                      onClick={() => { if (nextCritical != null) { exitExploration(); setCursor(nextCritical) } }}
                    >
                      Próximo crítico <ChevronRight size={14} />
                    </button>
                  </div>
                </div>

                {chartPoints.length > 1 && (
                  <EvaluationChart
                    points={chartPoints}
                    activePly={exploration ? exploration.anchor : cursor}
                    onSelectPly={(ply) => { exitExploration(); setCursor(ply) }}
                  />
                )}
              </div>
            </section>
          )}

          {/* Tabuleiro interativo + Inspetor (Modo Revisão OU Modo Exploração) + Lista anotada */}
          {study && position && material && (
            <div className="studio-grid review-board-grid">
              <section className="panel board-panel">
                <header className="panel-heading">
                  <div className="panel-title">
                    <div>
                      <h2>{exploration ? 'Explorando variante' : 'Tabuleiro de revisão'}</h2>
                      <p>
                        {exploration
                          ? `Variante a partir do lance ${exploration.anchor} · PGN original preservado`
                          : `Lance ${cursor} de ${detail.moves.length}`}
                      </p>
                    </div>
                  </div>
                  <div className="row" style={{ gap: 8 }}>
                    <span className="turn-badge" role="status">
                      <span className={`turn-dot ${position.turn() === 'b' ? 'black' : ''}`} />
                      {positionLabel(position)}
                    </span>
                    <button
                      type="button"
                      className="icon-button"
                      aria-label={focusMode ? 'Sair do modo de concentração' : 'Modo de concentração'}
                      title={focusMode ? 'Sair do modo de concentração' : 'Modo de concentração (destacar tabuleiro)'}
                      onClick={() => setFocusMode((v) => !v)}
                    >
                      {focusMode ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
                    </button>
                  </div>
                </header>
                <div className="board-content">
                  <div className="board-stage">
                    <div className="board-strip-offset">
                      <PlayerStrip
                        color={topColor}
                        name={topColor === 'w' ? detail.white : detail.black}
                        rating={topColor === 'w' ? detail.whiteElo?.toString() : detail.blackElo?.toString()}
                        active={position.turn() === topColor}
                        captured={topColor === 'w' ? material.capturedByWhite : material.capturedByBlack}
                        advantage={topColor === 'w' ? Math.max(0, material.balance) : Math.max(0, -material.balance)}
                      />
                    </div>
                    <div className="board-row">
                      <EvalBar
                        whiteEval={activeEvalBarWhiteEval}
                        turn={position.turn()}
                        flipped={flipped}
                        running={activeEvalBarRunning}
                        status={activeEvalBarStatus}
                        statusLabel={activeEvalBarLabel}
                      />
                      <Board
                        position={position}
                        flipped={flipped}
                        editable
                        lastMove={lastMove}
                        engineArrow={activeEngineArrow}
                        previewArrow={safePreviewArrow}
                        onMove={playOnReviewBoard}
                      />
                    </div>
                    <div className="board-strip-offset">
                      <PlayerStrip
                        color={bottomColor}
                        name={bottomColor === 'w' ? detail.white : detail.black}
                        rating={bottomColor === 'w' ? detail.whiteElo?.toString() : detail.blackElo?.toString()}
                        active={position.turn() === bottomColor}
                        captured={bottomColor === 'w' ? material.capturedByWhite : material.capturedByBlack}
                        advantage={bottomColor === 'w' ? Math.max(0, material.balance) : Math.max(0, -material.balance)}
                      />
                    </div>
                  </div>
                </div>
                <footer className="board-actions">
                  <div className="row">
                    <button type="button" className="control subtle compact" onClick={() => setFlipped(!flipped)}>
                      <ArrowDownUp size={15} /> Inverter
                    </button>
                    {exploration && (
                      <button type="button" className="control accent compact" onClick={exitExploration}>
                        <Undo2 size={14} /> Voltar à partida
                      </button>
                    )}
                  </div>
                  <div className="row">
                    <button type="button" className="icon-button" aria-label="Início da partida" disabled={!exploration && cursor === 0} onClick={() => { exitExploration(); setCursor(0) }}>
                      <ChevronsLeft size={17} />
                    </button>
                    <button type="button" className="icon-button" aria-label="Lance anterior" disabled={!exploration && cursor === 0} onClick={() => {
                      if (exploration) {
                        if (exploration.index > 1) setExploration({ ...exploration, index: exploration.index - 1 })
                        else exitExploration()
                      } else {
                        setCursor((v) => Math.max(0, v - 1))
                      }
                    }}>
                      <ChevronLeft size={17} />
                    </button>
                    <button type="button" className="icon-button" aria-label="Próximo lance" disabled={exploration ? exploration.index >= exploration.moves.length : cursor >= detail.moves.length} onClick={() => {
                      if (exploration) {
                        setExploration({ ...exploration, index: Math.min(exploration.moves.length, exploration.index + 1) })
                      } else {
                        setCursor((v) => Math.min(detail.moves.length, v + 1))
                      }
                    }}>
                      <ChevronRight size={17} />
                    </button>
                    <button type="button" className="icon-button" aria-label="Fim da partida" disabled={exploration ? exploration.index >= exploration.moves.length : cursor >= detail.moves.length} onClick={() => {
                      if (exploration) setExploration({ ...exploration, index: exploration.moves.length })
                      else setCursor(detail.moves.length)
                    }}>
                      <ChevronsRight size={17} />
                    </button>
                  </div>
                </footer>
              </section>

              <div className="inspector review-inspector">
                {exploration ? (
                  /* MODO EXPLORAÇÃO DE VARIANTES — completamente separado da avaliação histórica */
                  <section className="panel variant-analysis-panel" aria-label="Análise da variante explorada">
                    <header className="panel-heading">
                      <div className="panel-title">
                        <span className="panel-symbol"><GitBranch size={18} /></span>
                        <div>
                          <h2>Modo Exploração de Variante</h2>
                          <p>
                            Analisando a posição atual no tabuleiro · PGN original preservado
                          </p>
                        </div>
                      </div>
                      <button type="button" className="control accent compact" onClick={exitExploration}>
                        <Undo2 size={14} /> Voltar à partida
                      </button>
                    </header>
                    <div className="panel-body review-move-detail">
                      <div className="exploration-bar" role="status">
                        <div className="exploration-head">
                          <span className="exploration-label"><GitBranch size={14} /> Variante explorada (desde o lance {exploration.anchor})</span>
                          <button type="button" className="control subtle compact" onClick={exitExploration}>Voltar</button>
                        </div>
                        <div className="exploration-moves">
                          {exploration.moves.map((mv, idx) => (
                            <button
                              key={`${idx}-${mv.lan}`}
                              type="button"
                              className={`exploration-move ${exploration.index === idx + 1 ? 'current' : ''}`}
                              onClick={() => setExploration({ ...exploration, index: idx + 1 })}
                            >
                              {mv.san}
                            </button>
                          ))}
                        </div>
                      </div>

                      {/* Controles da análise ao vivo da variante */}
                      <div className="row between wrap" style={{ gap: 8 }}>
                        <label className="row muted" style={{ gap: 6 }}>
                          <Cpu size={14} />
                          <span>Perfil:</span>
                          <select
                            aria-label="Perfil de análise da variante"
                            value={variantProfile in variantCatalog ? variantProfile : Object.keys(variantCatalog)[0]}
                            onChange={(event) => setVariantProfile(event.target.value as AnyEngineProfile)}
                          >
                            {Object.keys(variantCatalog).map((opt) => (
                              <option key={opt} value={opt}>{opt}</option>
                            ))}
                          </select>
                        </label>
                        {variantAnalysis.status === 'running' ? (
                          <button type="button" className="control subtle compact" onClick={() => variantAnalysis.cancel(true)}>
                            <StopIcon size={13} /> Cancelar análise
                          </button>
                        ) : (
                          <button
                            type="button"
                            className="control compact"
                            disabled={!effectiveEngineConfigured || variantAnalysis.isTerminal}
                            onClick={() => void variantAnalysis.analyze()}
                          >
                            <Play size={13} /> {variantAnalysis.whiteEval ? 'Reanalisar' : 'Analisar variante'}
                          </button>
                        )}
                      </div>

                      {variantAnalysis.thermalNotice && (
                        <p className="muted" role="status">{variantAnalysis.thermalNotice}</p>
                      )}

                      {variantAnalysis.error && (
                        <p className="error" role="alert">{variantAnalysis.error}</p>
                      )}

                      {variantAnalysis.whiteEval ? (
                        <div className="variant-live-summary">
                          <div className="row between wrap">
                            <span>
                              Avaliação da variante:{' '}
                              <strong data-testid="variant-eval-score">{formatWhiteEvalFull(variantAnalysis.whiteEval)}</strong>
                            </span>
                            <span className="muted">
                              {variantAnalysis.whiteEval.terminalLabel
                                ? variantAnalysis.whiteEval.terminalLabel
                                : variantAnalysis.status === 'running'
                                  ? `Analisando… Profundidade ${variantAnalysis.whiteEval.depth ?? 0}`
                                  : `Profundidade ${variantAnalysis.whiteEval.depth ?? 0}`}
                            </span>
                          </div>

                          {variantAnalysis.activeResult && variantAnalysis.activeResult.lines.length > 0 && (
                            <div className="review-alternatives" onMouseLeave={() => setHoverArrow(null)}>
                              <h3>Melhores continuações nesta posição</h3>
                              {variantAnalysis.activeResult.lines.map((line) => {
                                const firstMove = line.pv[0]
                                const sanLine = line.pv.length ? formatVariation(displayedFen, line.pv) : ''
                                const scoreText = formatScore(line, position.turn())
                                return firstMove ? (
                                  <button
                                    key={line.rank}
                                    type="button"
                                    className="pv pv-button"
                                    onMouseEnter={() => setHoverArrow(parseUciArrow(firstMove))}
                                    onFocus={() => setHoverArrow(parseUciArrow(firstMove))}
                                    onBlur={() => setHoverArrow(null)}
                                    onClick={() => playUciInExploration(firstMove)}
                                    title="Clique para jogar esta continuação na variante"
                                  >
                                    <strong className="line-score">{scoreText}</strong>
                                    <span className="pv-moves">{sanLine || firstMove}</span>
                                  </button>
                                ) : (
                                  <div key={line.rank} className="pv">
                                    <strong className="line-score">{scoreText}</strong>
                                    <span className="pv-moves">Posição final (sem lances legais)</span>
                                  </div>
                                )
                              })}
                            </div>
                          )}
                        </div>
                      ) : (
                        <p className="muted" role="status" data-testid="variant-eval-status">
                          {variantAnalysis.evalStatusLabel}
                        </p>
                      )}
                    </div>
                  </section>
                ) : (
                  /* MODO REVISÃO DA PARTIDA — diagnóstico histórico estritamente vinculado ao lance real */
                  <section className="panel" aria-label="Diagnóstico do lance na partida">
                    <header className="panel-heading">
                      <div>
                        <h2>{currentPlyEval ? `Lance ${Math.ceil(currentPlyEval.ply / 2)}${currentPlyEval.side === 'white' ? '.' : '...'} ${currentPlyEval.moveSan}` : 'Posição inicial'}</h2>
                        <p>
                          {currentPlyEval
                            ? `Profundidade ${currentPlyEval.depthBefore ?? '—'} → ${currentPlyEval.depthAfter ?? '—'}${currentPlyEval.lowConfidence ? ' · Baixa confiança' : ''}`
                            : 'Navegue pelos lances ou mova peças no tabuleiro para testar variantes.'}
                        </p>
                      </div>
                      {currentPlyEval && (() => {
                        const meta = classificationMeta(currentPlyEval.classification, { informalBlunder: informalBlunderLabel })
                        return (
                          <span className={`cat-pill tone-${meta.tone}`}>
                            {meta.symbol} {meta.label}
                          </span>
                        )
                      })()}
                    </header>
                    <div className="panel-body review-move-detail">
                      {currentPlyEval ? (
                        <>
                          <p className="review-reason">{currentPlyEval.reason}</p>
                          <div className="review-metrics-strip">
                            <span>
                              Avaliação antes:{' '}
                              <strong>
                                {currentPlyEval.evalBefore
                                  ? formatWhiteScore(currentPlyEval.evalBefore.whiteScore, currentPlyEval.evalBefore.bound)
                                  : '—'}
                              </strong>
                            </span>
                            <span>
                              Avaliação depois:{' '}
                              <strong>
                                {currentPlyEval.evalAfter
                                  ? formatWhiteScore(currentPlyEval.evalAfter.whiteScore, currentPlyEval.evalAfter.bound)
                                  : '—'}
                              </strong>
                            </span>
                            <span>
                              Mudança na avaliação:{' '}
                              <strong>{formatEvalDelta(currentPlyEval.evalBefore, currentPlyEval.evalAfter)}</strong>
                            </span>
                            {currentPlyEval.accuracy != null && (
                              <span>
                                Precisão do lance:{' '}
                                <strong>{currentPlyEval.accuracy.toLocaleString('pt-BR', { maximumFractionDigits: 1 })}%</strong>
                              </span>
                            )}
                            {currentPlyEval.winPctLoss != null && (
                              <span>
                                Perda estimada de chance de vitória:{' '}
                                <strong>{currentPlyEval.winPctLoss.toLocaleString('pt-BR', { maximumFractionDigits: 1 })} p.p.</strong>
                              </span>
                            )}
                          </div>

                          <details className="advanced-details">
                            <summary>Detalhes técnicos do lance</summary>
                            <div className="advanced-details-body muted">
                              {currentPlyEval.cpl != null && (
                                <span>Perda em centipeões (CPL): <strong>{Math.round(currentPlyEval.cpl)} cp</strong></span>
                              )}
                              {currentPlyEval.winPctBefore != null && currentPlyEval.winPctAfter != null && (
                                <span>
                                  Chance estimada (quem jogou):{' '}
                                  <strong>{currentPlyEval.winPctBefore.toLocaleString('pt-BR', { maximumFractionDigits: 1 })}% → {currentPlyEval.winPctAfter.toLocaleString('pt-BR', { maximumFractionDigits: 1 })}%</strong>
                                </span>
                              )}
                              <span>Metodologia: <strong>{detail.algoVersion}</strong> ({detail.engineName})</span>
                            </div>
                          </details>

                          {hasClocks && (
                            <div className="review-clock-strip">
                              <Clock size={14} />
                              <span>Relógio restante: <strong>{formatClockSeconds(currentPlyEval.clockSec)}</strong></span>
                              <span>Tempo gasto: <strong>{formatDurationSeconds(currentPlyEval.timeSpentSec)}</strong></span>
                            </div>
                          )}

                          {currentPlyEval.alternatives.length > 0 && (
                            <div className="review-alternatives">
                              <h3>Melhores alternativas (antes de {currentPlyEval.moveSan})</h3>
                              <p className="muted" style={{ fontSize: '0.8rem', margin: '0 0 6px' }}>
                                Clique em uma alternativa para explorar a variante ao vivo com o Stockfish.
                              </p>
                              {currentPlyEval.alternatives.map((alt) => (
                                <button
                                  key={alt.rank}
                                  type="button"
                                  className="pv pv-button"
                                  onClick={() => exploreVariation(alt.pvUci, currentPlyEval.ply - 1)}
                                  title="Clique para explorar esta alternativa no tabuleiro com análise ao vivo"
                                >
                                  <strong className="line-score">{formatWhiteScore(alt.whiteScore, alt.bound)}</strong>
                                  <span className="pv-moves">{alt.pvSan || alt.moveSan}</span>
                                </button>
                              ))}
                            </div>
                          )}
                        </>
                      ) : (
                        <div className="review-move-detail">
                          {historicalWhiteEval && (
                            <p>
                              Avaliação inicial: <strong>{formatWhiteEvalFull(historicalWhiteEval)}</strong>
                            </p>
                          )}
                          <p className="muted">
                            Mova qualquer peça no tabuleiro para abrir o Modo Exploração com análise ao vivo do Stockfish, sem alterar o PGN da partida.
                          </p>
                          <details className="advanced-details">
                            <summary>Detalhes técnicos da análise</summary>
                            <div className="advanced-details-body muted">
                              <span>Tempo total: {(detail.elapsedMs / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s</span>
                              <span>Nós avaliados: {detail.totalNodes.toLocaleString('pt-BR')}</span>
                              <span>Reaproveitamentos do cache: {detail.cacheHits}</span>
                              <span>Engine: {detail.engineName}{detail.nnueNetwork ? ` (${detail.nnueNetwork})` : ''} · {detail.algoVersion}</span>
                            </div>
                          </details>
                        </div>
                      )}
                    </div>
                  </section>
                )}

                {/* Lista anotada de lances */}
                <section className="panel history-panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Lances da partida</h2>
                      <p>{detail.moves.length} meios-lances · clique para navegar</p>
                    </div>
                  </header>
                  <div className="moves review-moves-list" aria-label="Lances anotados da revisão">
                    {activeMoveRows.map(({ number, white, black }) => (
                      <div className="move-row" key={number}>
                        <span className="move-number">{number}.</span>
                        {[white, black].map((mv, idx) => mv ? (
                          <button
                            key={idx}
                            type="button"
                            aria-current={cursor === mv.ply && !exploration ? 'step' : undefined}
                            className={`review-move-btn tone-${classificationMeta(mv.classification, { informalBlunder: informalBlunderLabel }).tone}`}
                            onClick={() => { exitExploration(); setCursor(mv.ply) }}
                            title={mv.reason}
                          >
                            <span>{mv.moveSan}</span>
                            <span className="move-tag">{classificationMeta(mv.classification, { informalBlunder: informalBlunderLabel }).symbol}</span>
                            {mv.timeSpentSec != null && (
                              <span className="move-time">{formatDurationSeconds(mv.timeSpentSec)}</span>
                            )}
                          </button>
                        ) : <span key={idx} className="muted">—</span>)}
                      </div>
                    ))}
                  </div>
                </section>
              </div>
            </div>
          )}
        </>
      )}
    </div>
  )
}

function EvaluationChart({
  points,
  activePly,
  onSelectPly,
}: {
  points: { ply: number; winPct: number; classification: string; isCritical: boolean; san: string }[]
  activePly: number
  onSelectPly: (ply: number) => void
}) {
  const width = 760
  const height = 160
  const padX = 16
  const padY = 14
  const usableW = width - padX * 2
  const usableH = height - padY * 2
  const maxPly = Math.max(1, points.length - 1)

  const coordX = (ply: number) => padX + (ply / maxPly) * usableW
  const coordY = (winPct: number) => padY + ((100 - winPct) / 100) * usableH

  const linePath = points
    .map((pt, idx) => `${idx === 0 ? 'M' : 'L'} ${coordX(pt.ply).toFixed(1)} ${coordY(pt.winPct).toFixed(1)}`)
    .join(' ')

  const areaPath = `${linePath} L ${coordX(points.at(-1)!.ply).toFixed(1)} ${(padY + usableH).toFixed(1)} L ${coordX(0).toFixed(1)} ${(padY + usableH).toFixed(1)} Z`

  return (
    <div className="eval-chart-wrap">
      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="eval-chart-svg"
        role="img"
        aria-label="Gráfico interativo de avaliação lance a lance"
      >
        {/* Fundo superior (vantagem Brancas) e inferior (vantagem Pretas) */}
        <rect x={padX} y={padY} width={usableW} height={usableH / 2} className="chart-half-white" />
        <rect x={padX} y={padY + usableH / 2} width={usableW} height={usableH / 2} className="chart-half-black" />
        <line x1={padX} y1={coordY(50)} x2={width - padX} y2={coordY(50)} className="chart-midline" />
        <path d={areaPath} className="chart-area" />
        <path d={linePath} className="chart-line" />

        {/* Cursor do lance atual */}
        <line
          x1={coordX(activePly)}
          y1={padY}
          x2={coordX(activePly)}
          y2={height - padY}
          className="chart-cursor"
        />

        {/* Pontos clicáveis (todos os lances com destaque nos críticos) */}
        {points.map((pt) => {
          const cx = coordX(pt.ply)
          const cy = coordY(pt.winPct)
          const isCurrent = pt.ply === activePly
          return (
            <g key={pt.ply} className="chart-point-group" onClick={() => onSelectPly(pt.ply)}>
              <circle cx={cx} cy={cy} r={8} fill="transparent" />
              {(pt.isCritical || isCurrent) && (
                <circle
                  cx={cx}
                  cy={cy}
                  r={isCurrent ? 5.5 : 4.2}
                  className={`chart-dot tone-${pt.classification} ${isCurrent ? 'active' : ''}`}
                >
                  <title>{pt.ply === 0 ? 'Posição inicial' : `Lance ${pt.ply}: ${pt.san} (${pt.winPct.toFixed(0)}% Brancas)`}</title>
                </circle>
              )}
            </g>
          )
        })}
      </svg>
    </div>
  )
}
