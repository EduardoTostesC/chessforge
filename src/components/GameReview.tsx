import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  Activity,
  AlertTriangle,
  ArrowDownUp,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Clock,
  Download,
  GitBranch,
  Pause,
  Play,
  RefreshCw,
  Square as StopIcon,
  Trash2,
  Undo2,
  X,
} from 'lucide-react'
import type { Square } from 'chess.js'
import { Board } from './Board'
import { EvalBar } from './EvalBar'
import { profiles, type Profile } from './EnginePanel'
import { PlayerStrip } from './PlayerStrip'
import { importStudy, parseUciArrow, positionAt, positionLabel, type Promotion } from '../domain/chess'
import {
  classificationMeta,
  formatClockSeconds,
  formatDurationSeconds,
  formatWhiteScore,
  whiteWinPercentFromScore,
} from '../domain/evaluation'
import { computeMaterial } from '../domain/material'
import {
  describeError,
  desktop,
  desktopAvailable,
  type AnalysisQueueJob,
  type EngineLine,
  type GameAnalysisDetail,
  type PlyEvaluation,
  type QueueSnapshot,
  type Settings,
} from '../infrastructure/desktop'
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

function evalSnapshotToLine(ply: PlyEvaluation | undefined): EngineLine | undefined {
  const snap = ply?.evalAfter
  if (!snap) return undefined
  // EvalBar espera a pontuação na perspectiva do lado a jogar (após o lance `ply`).
  const turnAfterIsWhite = ply.side === 'black'
  const score = turnAfterIsWhite
    ? snap.whiteScore
    : { kind: snap.whiteScore.kind, value: -snap.whiteScore.value }
  const bound = snap.bound == null
    ? null
    : turnAfterIsWhite
      ? snap.bound
      : snap.bound === 'lower' ? 'upper' : 'lower'
  const wdl = snap.wdlWhite
    ? (turnAfterIsWhite ? snap.wdlWhite : [snap.wdlWhite[2], snap.wdlWhite[1], snap.wdlWhite[0]] as [number, number, number])
    : null
  return {
    rank: 1,
    depth: snap.depth,
    score,
    bound,
    pv: [],
    nodes: snap.nodes,
    nps: null,
    wdl,
  }
}

export function GameReview({
  active,
  gameId,
  initialPly,
  settings,
  onSelectGameId,
  onOpenSettings,
  onOpenCatalog,
  onAnalysisCompleted,
}: {
  active: boolean
  gameId: number | null
  initialPly?: number | null
  settings: Settings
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
  const [forceReprocess, setForceReprocess] = useState(false)
  const [cursor, setCursor] = useState(0)
  const [flipped, setFlipped] = useState(false)
  const [exploration, setExploration] = useState<ExplorationState | null>(null)
  const [hoverArrow, setHoverArrow] = useState<{ from: Square; to: Square } | null>(null)
  const [feedback, setFeedback] = useState<{ text: string; error?: boolean } | null>(null)
  const [exporting, setExporting] = useState(false)
  const [busyAction, setBusyAction] = useState(false)
  const prevActiveJobRef = useRef<number | null>(null)

  const loadDetail = useCallback(async (targetId: number | null) => {
    if (!desktopAvailable || targetId == null) {
      setDetail(null)
      return
    }
    setLoadingDetail(true)
    setDetailError('')
    try {
      const loaded = await desktop.loadGameAnalysis(targetId)
      setDetail(loaded)
    } catch (error) {
      setDetailError(describeError(error))
    } finally {
      setLoadingDetail(false)
    }
  }, [])

  const loadQueue = useCallback(async () => {
    if (!desktopAvailable) return
    try {
      const snap = await desktop.getAnalysisQueue()
      if (snap && Array.isArray(snap.jobs)) {
        setQueue(snap)
        setQueueError('')
        // Se o job da partida selecionada acabou de concluir, recarrega automaticamente a revisão!
        if (prevActiveJobRef.current !== null && snap.activeJobId === null) {
          onAnalysisCompleted?.()
          if (gameId != null) {
            void loadDetail(gameId)
          }
        }
        prevActiveJobRef.current = snap.activeJobId
      }
    } catch (error) {
      setQueueError(describeError(error))
    }
  }, [gameId, loadDetail, onAnalysisCompleted])

  useEffect(() => {
    if (!active || !desktopAvailable) return
    void loadQueue()
    if (gameId != null) {
      setCursor(initialPly != null && initialPly > 0 ? initialPly : 0)
      setExploration(null)
      void loadDetail(gameId)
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

  const material = useMemo(() => (position ? computeMaterial(position) : null), [position])

  const currentPlyEval: PlyEvaluation | undefined = detail && cursor > 0 ? detail.moves[cursor - 1] : undefined
  const evalBarLine = useMemo(() => evalSnapshotToLine(currentPlyEval), [currentPlyEval])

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
    const base = profiles[profile]
    return {
      ...base,
      threads: Math.min(base.threads, settings.analysisThreads ?? 2),
      hashMb: Math.min(base.hashMb, settings.analysisHashMb ?? 64),
    }
  }

  async function enqueueSingleGame(targetId: number, reprocess: boolean) {
    if (!settings.enginePath) {
      setFeedback({ text: 'Configure o executável do Stockfish antes de iniciar a análise.', error: true })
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
    if (!settings.enginePath) {
      setFeedback({ text: 'Configure o executável do Stockfish antes de iniciar a análise em lote.', error: true })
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
      setExploration({ anchor, moves: nextMoves, index: nextMoves.length })
    } catch {
      // Lance ilegal ignorado defensivamente.
    }
  }

  function exploreVariation(pvUci: string[], anchorPly: number) {
    if (!study || !pvUci.length) return
    try {
      const board = positionAt(study, anchorPly)
      const moves = []
      for (const uci of pvUci.slice(0, 6)) {
        const parsed = parseUciArrow(uci)
        if (!parsed) break
        const promo = uci.length === 5 ? (uci[4] as Promotion) : undefined
        const played = board.move({ from: parsed.from, to: parsed.to, promotion: promo })
        moves.push(played)
      }
      if (moves.length) {
        setExploration({ anchor: anchorPly, moves, index: 1 })
      }
    } catch {
      // Ignora variante inválida.
    }
  }

  const bestArrow = useMemo(() => {
    if (exploration || !currentPlyEval) return null
    // Mostra a alternativa recomendada caso o lance jogado não seja o melhor da engine.
    if (currentPlyEval.bestMoveUci && currentPlyEval.bestMoveUci !== currentPlyEval.moveUci) {
      return parseUciArrow(currentPlyEval.bestMoveUci)
    }
    return null
  }, [exploration, currentPlyEval])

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
          <p className="muted">A revisão lance a lance com Stockfish persistente e fila SQLite está disponível no aplicativo local para Windows.</p>
        </div>
      </section>
    )
  }

  const topColor = flipped ? 'w' : 'b'
  const bottomColor = flipped ? 'b' : 'w'
  const activeJobForGame = queue?.jobs.find(
    (job) => job.gameId === gameId && (job.status === 'running' || job.status === 'queued' || job.status === 'paused'),
  )

  return (
    <div className="review-layout">
      {feedback && (
        <div className={`feedback feedback-row ${feedback.error ? 'error' : ''}`} role={feedback.error ? 'alert' : 'status'}>
          <span>{feedback.text}</span>
          <button type="button" className="icon-button compact-icon" aria-label="Fechar aviso" onClick={() => setFeedback(null)}>
            <X size={15} />
          </button>
        </div>
      )}

      {/* Barra superior da fila e controles de lote */}
      <section className="panel review-queue-panel">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><Activity size={19} /></span>
            <div>
              <h2>Fila persistente de análise</h2>
              <p>
                {queue
                  ? `${queue.cacheStats.analyzedGames} analisadas · ${queue.cacheStats.entries} posições em cache (${queue.cacheStats.totalHits} acertos) · ${queue.algoVersion}`
                  : 'Gerencie análises individuais, em lote e de partidas pendentes'}
              </p>
            </div>
          </div>
          <div className="row wrap">
            <select
              aria-label="Perfil de análise da fila"
              value={profile}
              onChange={(event) => setProfile(event.target.value as Profile)}
            >
              {Object.keys(profiles).map((opt) => (
                <option key={opt} value={opt}>{opt}</option>
              ))}
            </select>
            <label className="auto-analyze-toggle compact-toggle">
              <input
                type="checkbox"
                checked={forceReprocess}
                onChange={(event) => setForceReprocess(event.target.checked)}
              />
              Reprocessar
            </label>
            {gameId != null && (
              <button
                type="button"
                className="control accent compact"
                disabled={busyAction || !settings.enginePath}
                onClick={() => enqueueSingleGame(gameId, forceReprocess)}
              >
                <Play size={14} /> {detail ? 'Reanalisar partida' : 'Analisar partida'}
              </button>
            )}
            <button
              type="button"
              className="control compact"
              disabled={busyAction || !settings.enginePath}
              onClick={enqueueUnanalyzed}
            >
              <RefreshCw size={14} /> Analisar não avaliadas
            </button>
            <button
              type="button"
              className="control subtle compact"
              disabled={busyAction}
              onClick={togglePauseQueue}
            >
              {queue?.paused ? <><Play size={14} /> Retomar fila</> : <><Pause size={14} /> Pausar fila</>}
            </button>
            <button
              type="button"
              className="control subtle compact"
              disabled={busyAction}
              onClick={cancelAllJobs}
            >
              <StopIcon size={13} /> Cancelar pendentes
            </button>
            <button
              type="button"
              className="control subtle compact"
              disabled={busyAction}
              onClick={clearCache}
              title="Limpa o cache persistente de posições avaliadas"
            >
              <Trash2 size={14} /> Limpar cache
            </button>
          </div>
        </header>

        {!settings.enginePath && (
          <div className="panel-body row between wrap">
            <span className="muted">Configure o executável do Stockfish para habilitar a análise lance a lance.</span>
            <button type="button" className="control accent compact" onClick={onOpenSettings}>Configurar Stockfish</button>
          </div>
        )}

        {queueError && <p className="panel-body error" role="alert">{queueError}</p>}

        {queue?.interactivePreempted && (
          <div className="panel-body review-banner" role="status">
            <AlertTriangle size={15} />
            <span>A análise em segundo plano cedeu prioridade temporariamente à análise interativa no tabuleiro.</span>
          </div>
        )}

        {queue && queue.jobs.length > 0 && (
          <div className="panel-body queue-list-wrap">
            <div className="row between wrap" style={{ marginBottom: 8 }}>
              <span className="muted">
                {queue.activeJobId != null
                  ? `Em andamento: lance ${queue.activePly}/${queue.activeTotalPlies || '—'}`
                  : queue.paused
                    ? 'Fila pausada (estado persistido no banco local)'
                    : 'Fila ociosa'}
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

      {/* Conteúdo principal de revisão da partida */}
      {gameId == null ? (
        <section className="panel">
          <div className="panel-body row between wrap">
            <div>
              <h3>Nenhuma partida selecionada para revisão</h3>
              <p className="muted">Escolha uma partida no Banco de partidas ou clique em uma partida concluída na fila acima.</p>
            </div>
            <button type="button" className="control accent" onClick={onOpenCatalog}>Ir para o Banco de partidas</button>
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
                  : 'Clique em "Analisar partida" para gerar precisão, gráfico de avaliação, momentos críticos e alternativas.'}
              </p>
            </div>
            {!activeJobForGame && (
              <button
                type="button"
                className="control accent"
                disabled={!settings.enginePath || busyAction}
                onClick={() => enqueueSingleGame(gameId, false)}
              >
                <Play size={15} /> Analisar partida agora
              </button>
            )}
          </div>
        </section>
      ) : (
        <>
          {/* Resumo da partida, precisão e cobertura */}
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
                    `${detail.engineName}${detail.nnueNetwork ? ` (${detail.nnueNetwork})` : ''}`,
                    `Perfil ${detail.profileName} · Prof. ${detail.budget.depth}`,
                    detail.algoVersion,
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
                      <strong>{player.accuracy != null ? `${player.accuracy.toLocaleString('pt-BR')}%` : '—'}</strong>
                      <span className="muted">
                        ACPL {player.acpl != null ? player.acpl.toLocaleString('pt-BR') : '—'} (n={player.acplSamples})
                      </span>
                    </div>
                  </div>
                  <div className="review-category-pills">
                    <span className="cat-pill tone-best">★ Melhores: {player.counts.best}</span>
                    <span className="cat-pill tone-good">✓ Bons: {player.counts.good}</span>
                    <span className="cat-pill tone-inaccuracy">?! Imprecisões: {player.counts.inaccuracy}</span>
                    <span className="cat-pill tone-mistake">? Erros: {player.counts.mistake}</span>
                    <span className="cat-pill tone-blunder">?? Capivaradas: {player.counts.blunder}</span>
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
                  <h3>Gráfico de avaliação (probabilidade esperada das Brancas)</h3>
                  <p className="muted">Clique em qualquer ponto para navegar até a posição. Pontos destacados indicam momentos críticos.</p>
                </div>
                <div className="row wrap">
                  <button
                    type="button"
                    className="control subtle compact"
                    disabled={prevCritical == null}
                    onClick={() => { if (prevCritical != null) { setExploration(null); setCursor(prevCritical) } }}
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
                    onClick={() => { if (nextCritical != null) { setExploration(null); setCursor(nextCritical) } }}
                  >
                    Próximo crítico <ChevronRight size={14} />
                  </button>
                </div>
              </div>

              {chartPoints.length > 1 && (
                <EvaluationChart
                  points={chartPoints}
                  activePly={exploration ? exploration.anchor : cursor}
                  onSelectPly={(ply) => { setExploration(null); setCursor(ply) }}
                />
              )}
            </div>
          </section>

          {/* Tabuleiro interativo + Inspetor do lance atual + Lista anotada */}
          {study && position && material && (
            <div className="studio-grid review-board-grid">
              <section className="panel board-panel">
                <header className="panel-heading">
                  <div className="panel-title">
                    <div>
                      <h2>Tabuleiro de revisão</h2>
                      <p>{exploration ? 'Explorando variante alternativa (PGN original preservado)' : `Lance ${cursor} de ${detail.moves.length}`}</p>
                    </div>
                  </div>
                  <span className="turn-badge" role="status">
                    <span className={`turn-dot ${position.turn() === 'b' ? 'black' : ''}`} />
                    {positionLabel(position)}
                  </span>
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
                      <EvalBar line={evalBarLine} turn={position.turn()} flipped={flipped} running={false} />
                      <Board
                        position={position}
                        flipped={flipped}
                        editable
                        lastMove={lastMove}
                        engineArrow={bestArrow}
                        previewArrow={hoverArrow}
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
                      <button type="button" className="control compact" onClick={() => setExploration(null)}>
                        <Undo2 size={14} /> Voltar à partida
                      </button>
                    )}
                  </div>
                  <div className="row">
                    <button type="button" className="icon-button" aria-label="Início da partida" disabled={!exploration && cursor === 0} onClick={() => { setExploration(null); setCursor(0) }}>
                      <ChevronsLeft size={17} />
                    </button>
                    <button type="button" className="icon-button" aria-label="Lance anterior" disabled={!exploration && cursor === 0} onClick={() => {
                      if (exploration) {
                        if (exploration.index > 1) setExploration({ ...exploration, index: exploration.index - 1 })
                        else setExploration(null)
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
                {/* Diagnóstico objetivo do lance atual */}
                <section className="panel">
                  <header className="panel-heading">
                    <div>
                      <h2>{currentPlyEval ? `Lance ${Math.ceil(currentPlyEval.ply / 2)}${currentPlyEval.side === 'white' ? '.' : '...'} ${currentPlyEval.moveSan}` : 'Posição inicial'}</h2>
                      <p>
                        {currentPlyEval
                          ? `Prof. ${currentPlyEval.depthBefore ?? '—'} → ${currentPlyEval.depthAfter ?? '—'}${currentPlyEval.lowConfidence ? ' · Baixa confiança' : ''}`
                          : 'Navegue pelos lances ou clique no gráfico para inspecionar cada decisão.'}
                      </p>
                    </div>
                    {currentPlyEval && (() => {
                      const meta = classificationMeta(currentPlyEval.classification)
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
                            Antes: <strong>{currentPlyEval.evalBefore ? formatWhiteScore(currentPlyEval.evalBefore.whiteScore, currentPlyEval.evalBefore.bound) : '—'}</strong>
                          </span>
                          <span>
                            Depois: <strong>{currentPlyEval.evalAfter ? formatWhiteScore(currentPlyEval.evalAfter.whiteScore, currentPlyEval.evalAfter.bound) : '—'}</strong>
                          </span>
                          {currentPlyEval.winPctLoss != null && (
                            <span>ΔW: <strong>{currentPlyEval.winPctLoss.toLocaleString('pt-BR')}%</strong></span>
                          )}
                          {currentPlyEval.cpl != null && (
                            <span>CPL: <strong>{Math.round(currentPlyEval.cpl)}</strong></span>
                          )}
                        </div>

                        {hasClocks && (
                          <div className="review-clock-strip">
                            <Clock size={14} />
                            <span>Relógio restante: <strong>{formatClockSeconds(currentPlyEval.clockSec)}</strong></span>
                            <span>Tempo gasto: <strong>{formatDurationSeconds(currentPlyEval.timeSpentSec)}</strong></span>
                          </div>
                        )}

                        {currentPlyEval.alternatives.length > 0 && (
                          <div className="review-alternatives" onMouseLeave={() => setHoverArrow(null)}>
                            <h3>Alternativas exploráveis (antes do lance)</h3>
                            {currentPlyEval.alternatives.map((alt) => (
                              <button
                                key={alt.rank}
                                type="button"
                                className="pv pv-button"
                                onMouseEnter={() => setHoverArrow(parseUciArrow(alt.moveUci))}
                                onFocus={() => setHoverArrow(parseUciArrow(alt.moveUci))}
                                onBlur={() => setHoverArrow(null)}
                                onClick={() => exploreVariation(alt.pvUci, currentPlyEval.ply - 1)}
                                title="Clique para explorar esta alternativa no tabuleiro"
                              >
                                <strong className="line-score">{formatWhiteScore(alt.whiteScore, alt.bound)}</strong>
                                <span className="pv-moves">{alt.pvSan || alt.moveSan}</span>
                              </button>
                            ))}
                          </div>
                        )}
                      </>
                    ) : (
                      <p className="muted">
                        Média de análise: {(detail.elapsedMs / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s · {detail.totalNodes.toLocaleString('pt-BR')} nós · {detail.cacheHits} posições reutilizadas do cache.
                      </p>
                    )}

                    {exploration && (
                      <div className="exploration-bar" role="status">
                        <div className="exploration-head">
                          <span className="exploration-label"><GitBranch size={14} /> Variante explorada</span>
                          <button type="button" className="control compact" onClick={() => setExploration(null)}>Voltar</button>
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
                    )}
                  </div>
                </section>

                {/* Lista anotada de lances */}
                <section className="panel history-panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Lances anotados</h2>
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
                            className={`review-move-btn tone-${classificationMeta(mv.classification).tone}`}
                            onClick={() => { setExploration(null); setCursor(mv.ply) }}
                            title={mv.reason}
                          >
                            <span>{mv.moveSan}</span>
                            <span className="move-tag">{classificationMeta(mv.classification).symbol}</span>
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
