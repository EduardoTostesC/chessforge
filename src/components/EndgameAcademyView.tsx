import { Chess, type Square } from 'chess.js'
import { useCallback, useEffect, useMemo, useState } from 'react'
import type { Promotion } from '../domain/chess'
import {
  previewEndgameAcademyOverview,
  previewEndgameModuleDetail,
  previewPlayerEndgameReport,
} from '../domain/endgameAcademyPreview'
import {
  evaluateFiftyMoveRisk,
  validateEndgameSequenceWithChessJs,
} from '../domain/endgameValidation'
import {
  describeError,
  desktop,
  desktopAvailable,
  type EndgameAcademyOverview,
  type EndgameModuleDetail,
  type EndgameMoveEvaluation,
  type EndgameSessionDetail,
  type PlayEndgameVsEngineResponse,
  type PlayerEndgameDiagnosticReport,
  type SyzygyProbeResult,
} from '../infrastructure/desktop'
import { Board } from './Board'

type WorkspaceTab = 'curriculum' | 'modes' | 'syzygy' | 'player'
type LevelFilter = 'all' | 'basic' | 'intermediate' | 'advanced' | 'specialist'

type Props = {
  active: boolean
  revision: number
  onOpenFenInAnalysis: (fen: string) => void
  onOpenGameReview: (gameId: number, ply?: number) => void
}

const LEVEL_FILTERS: Array<{ id: LevelFilter; label: string }> = [
  { id: 'all', label: 'Todos (40)' },
  { id: 'basic', label: 'Básico (8)' },
  { id: 'intermediate', label: 'Intermediário (12)' },
  { id: 'advanced', label: 'Avançado (14)' },
  { id: 'specialist', label: 'Especialista (6)' },
]

const WDL_LABELS: Record<string, string> = {
  win: 'Vitória teórica (WDL = Win)',
  cursed_win: 'Vitória amaldiçoada (Cursed Win · 50 lances)',
  draw: 'Empate teórico (WDL = Draw)',
  blessed_loss: 'Derrota abençoada (Blessed Loss · 50 lances)',
  loss: 'Derrota teórica (WDL = Loss)',
  unknown: 'Indeterminado (sem tablebase instalada)',
}

const MASTERY_LABELS: Record<string, string> = {
  not_started: 'Não iniciado',
  studying: 'Em estudo',
  practicing: 'Em prática',
  needs_retention: 'Revisão FSRS-5 pendente',
  mastered: 'Dominado',
}

function safeChess(fen: string): Chess {
  try {
    return new Chess(fen)
  } catch {
    return new Chess()
  }
}

export function EndgameAcademyView({ active, revision, onOpenFenInAnalysis, onOpenGameReview }: Props) {
  const [tab, setTab] = useState<WorkspaceTab>('curriculum')
  const [overview, setOverview] = useState<EndgameAcademyOverview | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [statusMsg, setStatusMsg] = useState<string | null>(null)

  // Currículo 40 módulos
  const [levelFilter, setLevelFilter] = useState<LevelFilter>('all')
  const [searchQuery, setSearchQuery] = useState('')
  const [selectedSlug, setSelectedSlug] = useState<string | null>(null)
  const [moduleDetail, setModuleDetail] = useState<EndgameModuleDetail | null>(null)
  const [loadingDetail, setLoadingDetail] = useState(false)
  const [demoStepIdx, setDemoStepIdx] = useState<number>(-1) // -1 = posição inicial
  const [checkpointAnswer, setCheckpointAnswer] = useState<number | null>(null)
  const [notesDraft, setNotesDraft] = useState('')

  // Exercício & Prática contra engine dentro do módulo
  const [modulePracticeKind, setModulePracticeKind] = useState<'exercise' | 'vs_engine'>('exercise')
  const [exerciseIdx, setExerciseIdx] = useState(0)
  const [showHint, setShowHint] = useState(false)
  const [moveEval, setMoveEval] = useState<EndgameMoveEvaluation | null>(null)
  const [vsEngineFen, setVsEngineFen] = useState<string>(new Chess().fen())
  const [vsEngineState, setVsEngineState] = useState<PlayEndgameVsEngineResponse | null>(null)

  // Modos de estudo (10 modos) + sessão ativa + cronômetro
  const [sessionMode, setSessionMode] = useState<string>('convert_winning')
  const [sessionModuleSlug, setSessionModuleSlug] = useState<string>('')
  const [timedLimitSec, setTimedLimitSec] = useState<number>(180)
  const [activeSession, setActiveSession] = useState<EndgameSessionDetail | null>(null)
  const [sessionHintShown, setSessionHintShown] = useState(false)
  const [sessionEval, setSessionEval] = useState<EndgameMoveEvaluation | null>(null)
  const [sessionElapsedSec, setSessionElapsedSec] = useState(0)

  // Tablebases Syzygy
  const [syzygyPathsText, setSyzygyPathsText] = useState('')
  const [syzygyProbeLimit, setSyzygyProbeLimit] = useState(5)
  const [syzygyFiftyRule, setSyzygyFiftyRule] = useState(true)
  const [probeFenInput, setProbeFenInput] = useState('6k1/8/6K1/8/8/8/8/Q7 w - - 0 1')
  const [probeResult, setProbeResult] = useState<SyzygyProbeResult | null>(null)

  // Integração com o jogador (finais das próprias partidas)
  const [playerReport, setPlayerReport] = useState<PlayerEndgameDiagnosticReport | null>(null)
  const [analyzingPlayer, setAnalyzingPlayer] = useState(false)

  const loadOverview = useCallback(async () => {
    setLoading(true)
    setError(null)
    try {
      if (!desktopAvailable) {
        const prev = previewEndgameAcademyOverview()
        setOverview(prev)
        setSyzygyPathsText(prev.syzygyInventory.settings.paths.join('\n'))
        setSyzygyProbeLimit(prev.syzygyInventory.settings.probeLimit)
        setSyzygyFiftyRule(prev.syzygyInventory.settings.fiftyMoveRule)
        return
      }
      const ov = await desktop.getEndgameAcademyOverview()
      setOverview(ov)
      setSyzygyPathsText(ov.syzygyInventory.settings.paths.join('\n'))
      setSyzygyProbeLimit(ov.syzygyInventory.settings.probeLimit)
      setSyzygyFiftyRule(ov.syzygyInventory.settings.fiftyMoveRule)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    if (active) {
      void loadOverview()
    }
  }, [active, revision, loadOverview])

  // Cronômetro em tempo real quando sessão cronometrada está ativa
  useEffect(() => {
    if (!activeSession || activeSession.status !== 'active' || activeSession.mode !== 'timed_training') {
      return
    }
    const timer = window.setInterval(() => {
      setSessionElapsedSec((prev) => prev + 1)
    }, 1000)
    return () => window.clearInterval(timer)
  }, [activeSession])

  const openModule = useCallback(async (slug: string) => {
    setSelectedSlug(slug)
    setLoadingDetail(true)
    setError(null)
    setDemoStepIdx(-1)
    setCheckpointAnswer(null)
    setExerciseIdx(0)
    setShowHint(false)
    setMoveEval(null)
    setVsEngineState(null)
    setModulePracticeKind('exercise')
    try {
      const detail = desktopAvailable
        ? await desktop.getEndgameModuleDetail(slug)
        : previewEndgameModuleDetail(slug)
      setModuleDetail(detail)
      setNotesDraft(detail.progress.userNotes)
      setVsEngineFen(detail.startFen)
      setTab('curriculum')
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoadingDetail(false)
    }
  }, [])

  const filteredModules = useMemo(() => {
    if (!overview) return []
    const q = searchQuery.trim().toLowerCase()
    return overview.modules.filter((m) => {
      if (levelFilter !== 'all' && m.level !== levelFilter) return false
      if (!q) return true
      return (
        m.title.toLowerCase().includes(q) ||
        m.category.toLowerCase().includes(q) ||
        m.materialSignature.toLowerCase().includes(q) ||
        m.summary.toLowerCase().includes(q)
      )
    })
  }, [overview, levelFilter, searchQuery])

  // Validação independente em tempo real via chess.js da lição demonstrativa do módulo aberto
  const demoChessJsValidation = useMemo(() => {
    if (!moduleDetail) return null
    return validateEndgameSequenceWithChessJs(
      moduleDetail.startFen,
      moduleDetail.demoSteps.map((s) => s.moveUci),
    )
  }, [moduleDetail])

  const currentDemoFen = useMemo(() => {
    if (!moduleDetail) return new Chess().fen()
    if (demoStepIdx < 0 || demoStepIdx >= moduleDetail.demoSteps.length) {
      return moduleDetail.startFen
    }
    return moduleDetail.demoSteps[demoStepIdx].fenAfter
  }, [moduleDetail, demoStepIdx])

  const currentModuleExercise = useMemo(() => {
    if (!moduleDetail || moduleDetail.exercises.length === 0) return null
    return moduleDetail.exercises[exerciseIdx % moduleDetail.exercises.length] ?? null
  }, [moduleDetail, exerciseIdx])

  const handleCompleteStudyStep = async (stepKind: 'demo' | 'interactive') => {
    if (!moduleDetail) return
    setError(null)
    try {
      if (desktopAvailable) {
        const updated = await desktop.completeEndgameStudyStep(moduleDetail.slug, stepKind)
        setModuleDetail({ ...moduleDetail, progress: updated })
        void loadOverview()
      } else {
        setModuleDetail({
          ...moduleDetail,
          progress: {
            ...moduleDetail.progress,
            demoCompleted: stepKind === 'demo' ? true : moduleDetail.progress.demoCompleted,
            interactiveCompleted: stepKind === 'interactive' ? true : moduleDetail.progress.interactiveCompleted,
          },
        })
      }
      setStatusMsg(
        stepKind === 'demo'
          ? 'Lição demonstrativa concluída! Complete exercícios sem dicas para consolidar domínio.'
          : 'Explicação interativa concluída!',
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleSaveNotes = async () => {
    if (!moduleDetail) return
    setError(null)
    try {
      if (desktopAvailable) {
        const updated = await desktop.saveEndgameNotes(moduleDetail.slug, notesDraft)
        setModuleDetail({ ...moduleDetail, progress: updated })
      }
      setStatusMsg('Anotações do módulo salvas.')
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleModuleExerciseMove = async (from: Square, to: Square, promotion?: Promotion) => {
    if (!moduleDetail || !currentModuleExercise) return
    const uci = `${from}${to}${promotion ?? ''}`
    setError(null)
    try {
      if (desktopAvailable) {
        const res = await desktop.submitEndgameMove({
          moduleSlug: moduleDetail.slug,
          exerciseKey: currentModuleExercise.exerciseKey,
          fen: currentModuleExercise.fen,
          goal: currentModuleExercise.goal,
          primaryMoveUci: currentModuleExercise.primaryMoveUci,
          equivalentMovesUci: currentModuleExercise.equivalentMovesUci,
          playedMoveUci: uci,
          mode: 'move_choice',
          usedHint: showHint,
        })
        setMoveEval(res)
        setModuleDetail({ ...moduleDetail, progress: res.progress })
        void loadOverview()
      } else {
        const passed =
          uci === currentModuleExercise.primaryMoveUci ||
          currentModuleExercise.equivalentMovesUci.includes(uci)
        setMoveEval({
          passed,
          acceptedAsAlternative: passed && uci !== currentModuleExercise.primaryMoveUci,
          playedMoveSan: passed ? currentModuleExercise.primaryMoveSan : uci,
          playedMoveUci: uci,
          fenAfter: currentModuleExercise.fen,
          wdlBefore: 'win',
          wdlAfter: passed ? 'win' : 'draw',
          dtzAfter: passed ? 1 : 0,
          mateInMovesAfter: null,
          fiftyMoveRuleTriggered: false,
          validationSource: 'curated_verified',
          confidenceNote: 'Modo prévia web (validação completa Syzygy + Stockfish ativa no aplicativo nativo).',
          feedback: passed
            ? `Correto! ${currentModuleExercise.primaryMoveSan} preserva o objetivo técnico.`
            : `Esperado: ${currentModuleExercise.primaryMoveSan}. Tente novamente.`,
          srsState: passed ? 'review' : 'learning',
          srsStability: passed ? 3.2 : 0.4,
          srsScheduledDays: passed ? 3 : 0.01,
          progress: moduleDetail.progress,
          session: null,
        })
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleVsEngineMove = async (from: Square, to: Square, promotion?: Promotion) => {
    if (!moduleDetail) return
    const uci = `${from}${to}${promotion ?? ''}`
    setError(null)
    try {
      if (desktopAvailable) {
        const res = await desktop.playEndgameVsEngineMove({
          moduleSlug: moduleDetail.slug,
          fen: vsEngineFen,
          playerMoveUci: uci,
          goal: moduleDetail.goal,
        })
        setVsEngineState(res)
        setVsEngineFen(res.fenAfterEngine)
        if (res.gameOver && res.goalAchieved) {
          void loadOverview()
        }
      } else {
        const chess = safeChess(vsEngineFen)
        const mv = chess.move({ from, to, promotion })
        if (!mv) return
        setVsEngineFen(chess.fen())
        setVsEngineState({
          playerMoveSan: mv.san,
          fenAfterPlayer: chess.fen(),
          engineReplyUci: null,
          engineReplySan: null,
          fenAfterEngine: chess.fen(),
          gameOver: chess.isGameOver(),
          outcome: chess.isCheckmate() ? 'player_won' : chess.isDraw() ? 'draw' : 'ongoing',
          goalAchieved: chess.isCheckmate(),
          engineSource: 'builtin_endgame_opponent',
          confidenceNote: 'Prévia web: no aplicativo nativo Tauri a engine local/Stockfish responde lance a lance.',
          syzygyWdl: 'unknown',
          syzygyDtz: null,
          feedback: `Você jogou ${mv.san}.`,
        })
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleStartSession = async (modeOverride?: string) => {
    const chosenMode = modeOverride ?? sessionMode
    setSessionMode(chosenMode)
    setSessionHintShown(false)
    setSessionEval(null)
    setSessionElapsedSec(0)
    setError(null)
    try {
      if (desktopAvailable) {
        const detail = await desktop.startEndgameSession({
          mode: chosenMode,
          moduleSlug: sessionModuleSlug || null,
          timedLimitSec: chosenMode === 'timed_training' ? timedLimitSec : 0,
        })
        setActiveSession(detail)
        setTab('modes')
      } else {
        const previewMod = previewEndgameModuleDetail(sessionModuleSlug || 'kq_vs_k')
        setActiveSession({
          sessionId: 1,
          mode: chosenMode,
          modeLabel: overview?.studyModes.find((m) => m.id === chosenMode)?.label ?? chosenMode,
          moduleSlug: sessionModuleSlug || null,
          timedLimitSec: chosenMode === 'timed_training' ? timedLimitSec : 0,
          noHints: chosenMode === 'no_hints_exam',
          status: 'active',
          currentIndex: 0,
          totalItems: previewMod.exercises.length,
          solvedCount: 0,
          wrongCount: 0,
          elapsedMs: 0,
          currentExercise: previewMod.exercises[0] ?? null,
          currentSyzygyProbe: previewMod.syzygyProbe,
        })
        setTab('modes')
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleSessionMove = async (from: Square, to: Square, promotion?: Promotion) => {
    if (!activeSession || !activeSession.currentExercise) return
    const ex = activeSession.currentExercise
    const uci = `${from}${to}${promotion ?? ''}`
    setError(null)
    try {
      if (desktopAvailable) {
        const res = await desktop.submitEndgameMove({
          sessionId: activeSession.sessionId,
          moduleSlug: ex.moduleSlug,
          exerciseKey: ex.exerciseKey,
          fen: ex.fen,
          goal: ex.goal,
          primaryMoveUci: ex.primaryMoveUci,
          equivalentMovesUci: ex.equivalentMovesUci,
          playedMoveUci: uci,
          mode: activeSession.mode,
          usedHint: activeSession.noHints ? false : sessionHintShown,
          elapsedMs: sessionElapsedSec * 1000,
        })
        setSessionEval(res)
        if (res.session) {
          setActiveSession(res.session)
          setSessionHintShown(false)
        }
        void loadOverview()
      } else {
        const passed = uci === ex.primaryMoveUci || ex.equivalentMovesUci.includes(uci)
        setSessionEval({
          passed,
          acceptedAsAlternative: false,
          playedMoveSan: passed ? ex.primaryMoveSan : uci,
          playedMoveUci: uci,
          fenAfter: ex.fen,
          wdlBefore: 'win',
          wdlAfter: passed ? 'win' : 'draw',
          dtzAfter: 1,
          mateInMovesAfter: null,
          fiftyMoveRuleTriggered: false,
          validationSource: 'curated_verified',
          confidenceNote: 'Prévia web local.',
          feedback: passed ? `Correto! ${ex.primaryMoveSan} validado.` : `Esperado: ${ex.primaryMoveSan}.`,
          srsState: passed ? 'review' : 'learning',
          srsStability: passed ? 3.2 : 0.4,
          srsScheduledDays: passed ? 3 : 0.01,
          progress: previewEndgameModuleDetail(ex.moduleSlug).progress,
          session: activeSession,
        })
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleSaveSyzygySettings = async () => {
    setError(null)
    try {
      if (!desktopAvailable) {
        setStatusMsg('Configuração persistente de pastas Syzygy disponível no aplicativo nativo Windows/Android.')
        return
      }
      const paths = syzygyPathsText
        .split(/\r?\n/)
        .map((p) => p.trim())
        .filter(Boolean)
      const inv = await desktop.saveSyzygySettings({
        paths,
        probeLimit: syzygyProbeLimit,
        fiftyMoveRule: syzygyFiftyRule,
      })
      if (overview) {
        setOverview({ ...overview, syzygyInventory: inv })
      }
      setStatusMsg(
        `Configuração Syzygy salva: ${inv.validWdlFiles} WDL + ${inv.validDtzFiles} DTZ válidos (até ${inv.maxPiecesInstalled} peças).`,
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleProbeSyzygy = async () => {
    setError(null)
    try {
      if (!desktopAvailable) {
        const half = Number(probeFenInput.trim().split(/\s+/)[4] ?? '0')
        const fifty = evaluateFiftyMoveRisk(Number.isFinite(half) ? half : 0, 20)
        setProbeResult({
          fen: probeFenInput.trim(),
          materialSignature: 'KQvK',
          pieceCount: 3,
          castlingRightsPresent: false,
          halfmoveClock: Number.isFinite(half) ? half : 0,
          fiftyMoveRuleEnabled: syzygyFiftyRule,
          fiftyMoveRuleApplies: fifty.isCursedOrDrawn,
          wdl: fifty.isCursedOrDrawn ? 'cursed_win' : 'win',
          dtz: 20,
          mateInMoves: 1,
          localTableAvailable: true,
          probeSource: 'elementary_exact_oracle',
          tbHits: null,
          bestMoves: [],
          explanation: fifty.statusLabel,
        })
        return
      }
      const res = await desktop.probeSyzygyPosition(probeFenInput.trim(), syzygyFiftyRule)
      setProbeResult(res)
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleAnalyzePlayerEndgames = async (autoGenerate: boolean) => {
    setAnalyzingPlayer(true)
    setError(null)
    try {
      if (!desktopAvailable) {
        setPlayerReport(previewPlayerEndgameReport())
        return
      }
      const report = await desktop.analyzePlayerEndgames(autoGenerate)
      setPlayerReport(report)
      if (report.generatedNewExercises > 0) {
        setStatusMsg(
          `Diagnóstico concluído: ${report.generatedNewExercises} novo(s) exercício(s) de finais extraído(s) das suas partidas reais!`,
        )
        void loadOverview()
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setAnalyzingPlayer(false)
    }
  }

  return (
    <section className="endgame-academy" aria-label="ChessForge Endgame Academy">
      <div className="panel oa-hero">
        <div className="oa-hero-top">
          <div>
            <p className="eyebrow">Academia Profissional de Finais · Windows &amp; Android</p>
            <h2>ChessForge Endgame Academy</h2>
            <p className="muted">
              {overview
                ? `${overview.totalModules} módulos estruturados (${overview.basicCount} Básico · ${overview.intermediateCount} Intermediário · ${overview.advancedCount} Avançado · ${overview.specialistCount} Especialista) · 10 modos de estudo · Syzygy (WDL/DTZ/50 lances) + Stockfish.`
                : 'Carregando currículo de finais...'}
            </p>
          </div>
          <div className="oa-kpi-strip">
            <div className="oa-kpi">
              <strong>{overview?.totalModules ?? 40}</strong>
              <span>Módulos</span>
            </div>
            <div className="oa-kpi">
              <strong>{overview?.studyModes.length ?? 10}</strong>
              <span>Modos</span>
            </div>
            <div className="oa-kpi">
              <strong>{overview?.dueReviewsCount ?? 0}</strong>
              <span>FSRS-5 pendentes</span>
            </div>
            <div className="oa-kpi">
              <strong>{overview?.personalExercisesCount ?? 0}</strong>
              <span>Finais próprios</span>
            </div>
          </div>
        </div>

        <div className="edu-subtabs oa-mode-tabs" role="tablist" aria-label="Áreas da Endgame Academy">
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'curriculum'}
            className={tab === 'curriculum' ? 'control accent' : 'control subtle'}
            onClick={() => setTab('curriculum')}
          >
            Currículo (40 Módulos)
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'modes'}
            className={tab === 'modes' ? 'control accent' : 'control subtle'}
            onClick={() => setTab('modes')}
          >
            10 Modos de Estudo
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'syzygy'}
            className={tab === 'syzygy' ? 'control accent' : 'control subtle'}
            onClick={() => setTab('syzygy')}
          >
            Tablebases Syzygy &amp; Regras
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'player'}
            className={tab === 'player' ? 'control accent' : 'control subtle'}
            onClick={() => setTab('player')}
          >
            Meus Finais Reais
          </button>
        </div>
      </div>

      {error && (
        <div className="banner danger" role="alert">
          {error}
        </div>
      )}
      {statusMsg && (
        <div className="banner info" role="status">
          {statusMsg}
        </div>
      )}

      {/* ====================================================================
          ABA 1: CURRÍCULO COMPLETO (40 MÓDULOS EM 4 NÍVEIS)
         ==================================================================== */}
      {tab === 'curriculum' && (
        <div className="oa-catalog-shell">
          {!selectedSlug ? (
            <>
              <div className="panel oa-filter-bar">
                <div className="oa-group-pills" role="group" aria-label="Níveis do currículo de finais">
                  {LEVEL_FILTERS.map((lf) => (
                    <button
                      key={lf.id}
                      type="button"
                      className={levelFilter === lf.id ? 'control accent' : 'control subtle'}
                      onClick={() => setLevelFilter(lf.id)}
                    >
                      {lf.label}
                    </button>
                  ))}
                </div>
                <input
                  type="search"
                  className="oa-search-input"
                  placeholder="Buscar módulo (ex.: Lucena, Philidor, Vancura, Saavedra, Réti, Lado curto, Oposição)..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  aria-label="Buscar módulos de finais"
                />
              </div>

              {loading && !overview ? (
                <p className="muted">Carregando 40 módulos...</p>
              ) : (
                <div className="oa-family-grid">
                  {filteredModules.map((mod) => (
                    <article key={mod.slug} className="panel oa-family-card">
                      <div className="oa-card-head">
                        <span className="pill">{mod.levelLabel}</span>
                        <span className="muted">{mod.materialSignature} ({mod.pieceCount} peças)</span>
                      </div>
                      <h3>{mod.title}</h3>
                      <p className="muted oa-card-summary">{mod.summary}</p>
                      <div className="oa-card-meta">
                        <span>{mod.category}</span>
                        <span>{mod.syzygyEligible ? 'Syzygy ≤ 7 peças' : 'Avaliação Stockfish'}</span>
                      </div>
                      <div className="oa-card-footer">
                        <span className="pill subtle">
                          {MASTERY_LABELS[mod.masteryStatus] ?? mod.masteryStatus} ({mod.masteryScore.toFixed(0)}%)
                        </span>
                        <button
                          type="button"
                          className="control accent"
                          onClick={() => void openModule(mod.slug)}
                        >
                          Estudar final
                        </button>
                      </div>
                    </article>
                  ))}
                </div>
              )}

              {overview && (
                <div className="panel oa-expansion-note">
                  <strong>Metodologia de avaliação:</strong> {overview.evaluationMethodologySummary}
                </div>
              )}
            </>
          ) : loadingDetail || !moduleDetail ? (
            <div className="panel">
              <p className="muted">Carregando módulo de final...</p>
            </div>
          ) : (
            <div className="oa-course-view">
              <div className="oa-course-topbar">
                <button
                  type="button"
                  className="control subtle"
                  onClick={() => {
                    setSelectedSlug(null)
                    setModuleDetail(null)
                  }}
                >
                  ← Voltar aos 40 módulos
                </button>
                <div className="oa-course-actions">
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => {
                      setSessionModuleSlug(moduleDetail.slug)
                      void handleStartSession('no_hints_exam')
                    }}
                  >
                    Prova sem dicas
                  </button>
                  <button
                    type="button"
                    className="control accent"
                    onClick={() => onOpenFenInAnalysis(currentDemoFen)}
                  >
                    Abrir no Stockfish (Análise)
                  </button>
                </div>
              </div>

              <div className="panel oa-theory-banner">
                <div className="oa-theory-meta">
                  <span className="pill">{moduleDetail.levelLabel}</span>
                  <span className="pill subtle">{moduleDetail.category}</span>
                  <span className="pill subtle">{moduleDetail.goalLabel}</span>
                  <span className="pill subtle">
                    {moduleDetail.materialSignature} ({moduleDetail.pieceCount} peças)
                  </span>
                </div>
                <h3>{moduleDetail.title}</h3>
                <p>{moduleDetail.theoryExplanation}</p>
                <p className="oa-uncertainty-note">
                  <strong>Status Syzygy / 50 lances:</strong>{' '}
                  {WDL_LABELS[moduleDetail.syzygyProbe.wdl] ?? moduleDetail.syzygyProbe.wdl} ·{' '}
                  DTZ: {moduleDetail.syzygyProbe.dtz ?? '—'} ·{' '}
                  Mate: {moduleDetail.syzygyProbe.mateInMoves ?? '—'} ·{' '}
                  Relógio 50 lances: {moduleDetail.syzygyProbe.halfmoveClock}/100.{' '}
                  {moduleDetail.syzygyProbe.explanation}
                </p>
              </div>

              {/* Lição demonstrativa + Teoria e Checkpoint interativo */}
              <div className="oa-course-main-grid">
                <div className="panel oa-board-col">
                  <p className="eyebrow">Lição Demonstrativa Passo a Passo</p>
                  <div className="oa-board-frame">
                    <Board
                      position={safeChess(currentDemoFen)}
                      flipped={safeChess(moduleDetail.startFen).turn() === 'b'}
                      editable={false}
                      onMove={() => undefined}
                    />
                  </div>
                  <div className="oa-ex-controls">
                    <button
                      type="button"
                      className="control subtle"
                      disabled={demoStepIdx < 0}
                      onClick={() => setDemoStepIdx(-1)}
                    >
                      Início
                    </button>
                    <button
                      type="button"
                      className="control subtle"
                      disabled={demoStepIdx < 0}
                      onClick={() => setDemoStepIdx((i) => Math.max(-1, i - 1))}
                    >
                      ← Anterior
                    </button>
                    <button
                      type="button"
                      className="control accent"
                      disabled={demoStepIdx >= moduleDetail.demoSteps.length - 1}
                      onClick={() => setDemoStepIdx((i) => Math.min(moduleDetail.demoSteps.length - 1, i + 1))}
                    >
                      Próximo lance →
                    </button>
                  </div>
                  <p className="muted">
                    {demoStepIdx >= 0 && moduleDetail.demoSteps[demoStepIdx]
                      ? `Lance ${demoStepIdx + 1}/${moduleDetail.demoSteps.length} (${moduleDetail.demoSteps[demoStepIdx].moveSan}): ${moduleDetail.demoSteps[demoStepIdx].comment}`
                      : `Posição inicial (${moduleDetail.demoSteps.length} lance(s) na demonstração).`}
                  </p>
                  {demoChessJsValidation && (
                    <p className={demoChessJsValidation.valid ? 'oa-check-ok' : 'oa-check-err'}>
                      {demoChessJsValidation.valid
                        ? `✓ Dupla validação confirmada (cozy-chess + chess.js): ${demoChessJsValidation.movesSan.join(' ')}`
                        : `✗ Erro chess.js: ${demoChessJsValidation.error}`}
                    </p>
                  )}
                  <button
                    type="button"
                    className="control"
                    onClick={() => void handleCompleteStudyStep('demo')}
                  >
                    {moduleDetail.progress.demoCompleted ? '✓ Demonstração concluída' : 'Marcar demonstração concluída'}
                  </button>
                </div>

                <div className="oa-content-col">
                  <div className="panel oa-pedagogy-grid">
                    <div>
                      <h4>Princípios-Chave</h4>
                      <ul>
                        {moduleDetail.keyPrinciples.map((p) => (
                          <li key={p}>{p}</li>
                        ))}
                      </ul>
                    </div>
                    <div>
                      <h4>Checklist Técnico</h4>
                      <ul>
                        {moduleDetail.techniqueChecklist.map((c) => (
                          <li key={c}>{c}</li>
                        ))}
                      </ul>
                    </div>
                    <div>
                      <h4>Erros Frequentes</h4>
                      <ul>
                        {moduleDetail.commonMistakes.map((m) => (
                          <li key={m}>{m}</li>
                        ))}
                      </ul>
                    </div>
                  </div>

                  {/* Explicação Interativa (Checkpoint) */}
                  {moduleDetail.interactiveCheckpoints.map((cp) => (
                    <div key={cp.id} className="panel">
                      <p className="eyebrow">Explicação Interativa</p>
                      <h4>{cp.title}</h4>
                      <p>{cp.question}</p>
                      <div className="oa-variant-list">
                        {cp.options.map((opt, idx) => (
                          <button
                            key={opt}
                            type="button"
                            className={
                              checkpointAnswer === idx
                                ? idx === cp.correctIndex
                                  ? 'control accent'
                                  : 'control danger'
                                : 'control subtle'
                            }
                            onClick={() => {
                              setCheckpointAnswer(idx)
                              if (idx === cp.correctIndex) {
                                void handleCompleteStudyStep('interactive')
                              }
                            }}
                          >
                            {opt}
                          </button>
                        ))}
                      </div>
                      {checkpointAnswer !== null && (
                        <div className={checkpointAnswer === cp.correctIndex ? 'banner info' : 'banner danger'}>
                          <strong>{checkpointAnswer === cp.correctIndex ? 'Correto!' : 'Revise o conceito:'}</strong>{' '}
                          {cp.explanation}
                        </div>
                      )}
                    </div>
                  ))}

                  {/* Referências pedagógicas (sem reprodução de obras protegidas) */}
                  <div className="panel">
                    <h4>Referências Bibliográficas Pedagógicas</h4>
                    <ul>
                      {moduleDetail.references.map((r) => (
                        <li key={r.title}>
                          <strong>{r.title}</strong> ({r.author}) — {r.note}
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>
              </div>

              {/* Prática do Módulo: Escolha de Lance (Syzygy/Stockfish) OU Partida Completa vs Engine */}
              <div className="oa-course-bottom-grid">
                <div className="panel">
                  <div className="oa-ex-header">
                    <div className="oa-ex-controls">
                      <button
                        type="button"
                        className={modulePracticeKind === 'exercise' ? 'control accent' : 'control subtle'}
                        onClick={() => setModulePracticeKind('exercise')}
                      >
                        Exercício de Escolha de Lance
                      </button>
                      <button
                        type="button"
                        className={modulePracticeKind === 'vs_engine' ? 'control accent' : 'control subtle'}
                        onClick={() => {
                          setModulePracticeKind('vs_engine')
                          setVsEngineFen(moduleDetail.startFen)
                          setVsEngineState(null)
                        }}
                      >
                        Prática Completa contra Engine
                      </button>
                    </div>
                  </div>

                  {modulePracticeKind === 'exercise' && currentModuleExercise ? (
                    <>
                      <h4 className="oa-subheading">{currentModuleExercise.title}</h4>
                      <p className="muted">
                        Objetivo: <strong>{currentModuleExercise.goalLabel}</strong> ·{' '}
                        {currentModuleExercise.materialSignature} ({currentModuleExercise.pieceCount} peças)
                      </p>
                      <div className="oa-board-frame oa-board-sm">
                        <Board
                          position={safeChess(currentModuleExercise.fen)}
                          flipped={currentModuleExercise.sideToMove === 'black'}
                          editable={true}
                          onMove={(from, to, promo) => void handleModuleExerciseMove(from, to, promo)}
                        />
                      </div>
                      <div className="oa-ex-controls">
                        <button type="button" className="control subtle" onClick={() => setShowHint((v) => !v)}>
                          {showHint ? 'Ocultar dica' : 'Mostrar dica'}
                        </button>
                        {moduleDetail.exercises.length > 1 && (
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() => {
                              setExerciseIdx((i) => (i + 1) % moduleDetail.exercises.length)
                              setMoveEval(null)
                              setShowHint(false)
                            }}
                          >
                            Próximo exercício ({exerciseIdx + 1}/{moduleDetail.exercises.length}) →
                          </button>
                        )}
                      </div>
                      {showHint && <p className="banner info">Dica: {currentModuleExercise.hint}</p>}
                      {moveEval && (
                        <div className={moveEval.passed ? 'banner info' : 'banner danger'}>
                          <strong>{moveEval.passed ? 'Validado!' : 'Tente novamente'}</strong> {moveEval.feedback}
                          <p className="muted">
                            <small>
                              Fonte: <code>{moveEval.validationSource}</code> · WDL: {moveEval.wdlAfter} · DTZ:{' '}
                              {moveEval.dtzAfter ?? '—'} · Mate: {moveEval.mateInMovesAfter ?? '—'} · FSRS-5:{' '}
                              {moveEval.srsState} ({moveEval.srsScheduledDays.toFixed(1)}d)
                            </small>
                          </p>
                          <p className="muted"><small>{moveEval.confidenceNote}</small></p>
                        </div>
                      )}
                    </>
                  ) : (
                    <>
                      <h4 className="oa-subheading">Jogar posição completa contra Engine</h4>
                      <p className="muted">
                        Jogue lance a lance até confirmar o objetivo ({moduleDetail.goalLabel}). Usa Stockfish local
                        (com Syzygy se configurado) ou oponente de finais determinístico offline.
                      </p>
                      <div className="oa-board-frame oa-board-sm">
                        <Board
                          position={safeChess(vsEngineFen)}
                          flipped={safeChess(moduleDetail.startFen).turn() === 'b'}
                          editable={!vsEngineState?.gameOver}
                          onMove={(from, to, promo) => void handleVsEngineMove(from, to, promo)}
                        />
                      </div>
                      <div className="oa-ex-controls">
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => {
                            setVsEngineFen(moduleDetail.startFen)
                            setVsEngineState(null)
                          }}
                        >
                          Reiniciar posição
                        </button>
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => onOpenFenInAnalysis(vsEngineFen)}
                        >
                          Analisar posição atual
                        </button>
                      </div>
                      {vsEngineState && (
                        <div className={vsEngineState.gameOver && !vsEngineState.goalAchieved ? 'banner danger' : 'banner info'}>
                          <p>{vsEngineState.feedback}</p>
                          <p className="muted">
                            <small>
                              Motor: <code>{vsEngineState.engineSource}</code> · WDL: {vsEngineState.syzygyWdl} ·{' '}
                              {vsEngineState.confidenceNote}
                            </small>
                          </p>
                        </div>
                      )}
                    </>
                  )}
                </div>

                <div className="panel">
                  <h4>Domínio, Retenção FSRS-5 &amp; Anotações</h4>
                  <p>
                    Status:{' '}
                    <strong>{MASTERY_LABELS[moduleDetail.progress.masteryStatus] ?? moduleDetail.progress.masteryStatus}</strong>{' '}
                    ({moduleDetail.progress.masteryScore.toFixed(0)}%)
                  </p>
                  <p className="muted">
                    Acertos: {moduleDetail.progress.exercisesPassed}/{moduleDetail.progress.exercisesAttempted} ·
                    Sem dicas: {moduleDetail.progress.noHintPassed} ·
                    Defesa: {moduleDetail.progress.defensePassed} ·
                    Conversão: {moduleDetail.progress.conversionPassed} ·
                    Vs Engine: {moduleDetail.progress.vsEngineCompleted} ·
                    FSRS-5: {moduleDetail.progress.srsState} ({moduleDetail.progress.srsReps} rev.)
                  </p>
                  <label className="oa-notes-label">
                    Suas anotações pessoais para {moduleDetail.title}
                    <textarea
                      rows={6}
                      value={notesDraft}
                      onChange={(e) => setNotesDraft(e.target.value)}
                      placeholder="Registre casas-chave, planos de conversão/defesa e exceções práticas..."
                    />
                  </label>
                  <button type="button" className="control accent" onClick={() => void handleSaveNotes()}>
                    Salvar anotações
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* ====================================================================
          ABA 2: 10 MODOS DE ESTUDO DE FINAIS
         ==================================================================== */}
      {tab === 'modes' && (
        <div className="oa-repertoires-stack">
          <div className="panel">
            <h3>10 Modos Especializados de Treinamento em Finais</h3>
            <div className="oa-form-row">
              <label>
                Filtrar por módulo específico (opcional)
                <select value={sessionModuleSlug} onChange={(e) => setSessionModuleSlug(e.target.value)}>
                  <option value="">Todos os módulos compatíveis</option>
                  {(overview?.modules ?? []).map((m) => (
                    <option key={m.slug} value={m.slug}>
                      [{m.levelLabel}] {m.title}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Tempo do modo cronometrado (segundos)
                <input
                  type="number"
                  min={30}
                  max={3600}
                  value={timedLimitSec}
                  onChange={(e) => setTimedLimitSec(Number(e.target.value) || 180)}
                />
              </label>
            </div>

            <div className="oa-family-grid ea-modes-grid">
              {(overview?.studyModes ?? []).map((mode) => (
                <article key={mode.id} className="panel oa-family-card">
                  <h4>{mode.label}</h4>
                  <p className="muted">{mode.description}</p>
                  <button
                    type="button"
                    className={sessionMode === mode.id ? 'control accent' : 'control subtle'}
                    onClick={() => {
                      if (mode.id === 'demo_lesson' || mode.id === 'interactive_explanation' || mode.id === 'vs_engine') {
                        const target = sessionModuleSlug || 'lucena'
                        void openModule(target).then(() => {
                          if (mode.id === 'vs_engine') {
                            setModulePracticeKind('vs_engine')
                          }
                        })
                      } else {
                        void handleStartSession(mode.id)
                      }
                    }}
                  >
                    Iniciar modo
                  </button>
                </article>
              ))}
            </div>
          </div>

          {activeSession && (
            <div className="panel">
              <div className="oa-ex-header">
                <div>
                  <span className="pill">{activeSession.modeLabel}</span>{' '}
                  {activeSession.noHints && <span className="pill subtle">Dicas bloqueadas</span>}{' '}
                  {activeSession.timedLimitSec > 0 && (
                    <span className="pill subtle">
                      Relógio: {sessionElapsedSec}s / {activeSession.timedLimitSec}s
                    </span>
                  )}
                </div>
                <span className="muted">
                  Progresso: {activeSession.currentIndex}/{activeSession.totalItems} · Acertos: {activeSession.solvedCount} · Erros: {activeSession.wrongCount}
                </span>
              </div>

              {activeSession.currentExercise ? (
                <div className="oa-practice-stage">
                  <div className="oa-board-frame oa-board-sm">
                    <Board
                      position={safeChess(activeSession.currentExercise.fen)}
                      flipped={activeSession.currentExercise.sideToMove === 'black'}
                      editable={activeSession.status === 'active'}
                      onMove={(from, to, promo) => void handleSessionMove(from, to, promo)}
                    />
                  </div>
                  <div className="oa-practice-info">
                    <h4>{activeSession.currentExercise.title}</h4>
                    <p>
                      Objetivo: <strong>{activeSession.currentExercise.goalLabel}</strong> ·{' '}
                      {activeSession.currentExercise.materialSignature} ({activeSession.currentExercise.pieceCount} peças)
                    </p>
                    {activeSession.currentSyzygyProbe && (
                      <p className="muted">
                        <small>
                          Syzygy: {WDL_LABELS[activeSession.currentSyzygyProbe.wdl] ?? activeSession.currentSyzygyProbe.wdl} ·
                          DTZ: {activeSession.currentSyzygyProbe.dtz ?? '—'} ·
                          50 lances: {activeSession.currentSyzygyProbe.halfmoveClock}/100
                        </small>
                      </p>
                    )}
                    <div className="oa-ex-controls">
                      {!activeSession.noHints && (
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => setSessionHintShown((v) => !v)}
                        >
                          {sessionHintShown ? 'Ocultar dica' : 'Ver dica'}
                        </button>
                      )}
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => onOpenFenInAnalysis(activeSession.currentExercise!.fen)}
                      >
                        Analisar no Stockfish
                      </button>
                    </div>
                    {sessionHintShown && !activeSession.noHints && (
                      <p className="banner info">Dica: {activeSession.currentExercise.hint}</p>
                    )}
                    {sessionEval && (
                      <div className={sessionEval.passed ? 'banner info' : 'banner danger'}>
                        <strong>{sessionEval.passed ? 'Aprovado!' : 'Revisar'}</strong> {sessionEval.feedback}
                        <p className="muted"><small>{sessionEval.confidenceNote}</small></p>
                      </div>
                    )}
                  </div>
                </div>
              ) : (
                <div className="banner info">
                  {activeSession.totalItems === 0
                    ? 'Nenhum exercício disponível neste recorte ainda (para "Finais das próprias partidas", execute primeiro a análise na aba Meus Finais Reais).'
                    : `Sessão concluída! ${activeSession.solvedCount} acerto(s) e ${activeSession.wrongCount} erro(s).`}
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {/* ====================================================================
          ABA 3: TABLEBASES SYZYGY (3–5 PEÇAS OPCIONAIS, 6–7 EXPANSÃO, WDL/DTZ/50 LANCES)
         ==================================================================== */}
      {tab === 'syzygy' && overview && (
        <div className="oa-repertoires-stack">
          <div className="panel">
            <h3>Tablebases Syzygy Locais e Regra dos 50 Lances</h3>
            <p className="muted">
              A instalação de tablebases Syzygy é <strong>totalmente opcional</strong>. Dispositivos Android nunca precisam
              armazenar bases gigantescas: conjuntos compactos de 3–4 peças (~70 MB) ou 3–5 peças (~1 GiB) cobrem a vasta
              maioria dos finais práticos; 6 e 7 peças são expansões opcionais apenas para desktop.
            </p>

            <div className="oa-kpi-strip">
              <div className="oa-kpi">
                <strong>{overview.syzygyInventory.validWdlFiles}</strong>
                <span>WDL (.rtbw)</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.syzygyInventory.validDtzFiles}</strong>
                <span>DTZ (.rtbz)</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.syzygyInventory.maxPiecesInstalled}</strong>
                <span>Máx. peças</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.syzygyInventory.missingDtzCompanions}</strong>
                <span>Sem DTZ</span>
              </div>
            </div>

            <div className="oa-family-grid ea-modes-grid">
              {overview.syzygyInventory.recommendedPacks.map((pack) => (
                <article key={pack.id} className="panel oa-family-card">
                  <span className="pill subtle">Até {pack.maxPieces} peças</span>
                  <h4>{pack.label}</h4>
                  <p><strong>Tamanho aproximado:</strong> {pack.approxSize}</p>
                  <p className="muted">{pack.recommendedFor}</p>
                </article>
              ))}
            </div>

            <div className="oa-editorial-inputs">
              <label>
                Pastas locais com arquivos Syzygy (.rtbw / .rtbz — um caminho por linha)
                <textarea
                  rows={3}
                  value={syzygyPathsText}
                  onChange={(e) => setSyzygyPathsText(e.target.value)}
                  placeholder="Ex.: C:\Syzygy\3-4-5"
                />
              </label>
              <div className="oa-form-row">
                <label>
                  Limite de peças para sondagem (`SyzygyProbeLimit`)
                  <select
                    value={syzygyProbeLimit}
                    onChange={(e) => setSyzygyProbeLimit(Number(e.target.value))}
                  >
                    <option value={3}>3 peças</option>
                    <option value={4}>4 peças</option>
                    <option value={5}>5 peças (recomendado)</option>
                    <option value={6}>6 peças (expansão desktop)</option>
                    <option value={7}>7 peças (seletivo desktop)</option>
                  </select>
                </label>
                <label className="oa-checkbox-inline">
                  <input
                    type="checkbox"
                    checked={syzygyFiftyRule}
                    onChange={(e) => setSyzygyFiftyRule(e.target.checked)}
                  />
                  Respeitar regra FIDE dos 50 lances (`Syzygy50MoveRule`)
                </label>
                <button type="button" className="control accent" onClick={() => void handleSaveSyzygySettings()}>
                  Salvar e inspecionar pastas Syzygy
                </button>
              </div>
            </div>
            <p className="muted"><small>{overview.syzygyInventory.licensingNote}</small></p>
          </div>

          <div className="panel">
            <h4>Sondador Syzygy (WDL vs. DTZ vs. Mate e Regra dos 50 Lances)</h4>
            <div className="oa-form-row">
              <label>
                FEN da posição final (inclua o 5º campo = relógio de 50 lances!)
                <input
                  type="text"
                  value={probeFenInput}
                  onChange={(e) => setProbeFenInput(e.target.value)}
                />
              </label>
              <button type="button" className="control accent" onClick={() => void handleProbeSyzygy()}>
                Consultar WDL / DTZ / Mate
              </button>
            </div>
            {probeResult && (
              <div className="oa-transposition-box">
                <p>
                  <strong>Assinatura:</strong> {probeResult.materialSignature} ({probeResult.pieceCount} peças) ·{' '}
                  <strong>WDL:</strong> {WDL_LABELS[probeResult.wdl] ?? probeResult.wdl}
                </p>
                <p>
                  <strong>DTZ (meios-lances até zerar 50 lances):</strong> {probeResult.dtz ?? '—'} ·{' '}
                  <strong>Mate exato (DTM em lances):</strong> {probeResult.mateInMoves ?? '—'} ·{' '}
                  <strong>Relógio 50 lances:</strong> {probeResult.halfmoveClock}/100 ({probeResult.fiftyMoveRuleApplies ? 'Regra ativa/impacta resultado!' : 'Dentro do limite'})
                </p>
                <p className="muted">{probeResult.explanation}</p>
              </div>
            )}
          </div>
        </div>
      )}

      {/* ====================================================================
          ABA 4: INTEGRAÇÃO COM O JOGADOR (FINAIS DAS PRÓPRIAS PARTIDAS)
         ==================================================================== */}
      {tab === 'player' && (
        <div className="oa-repertoires-stack">
          <div className="panel">
            <h3>Diagnóstico dos Finais nas Suas Partidas Reais</h3>
            <p className="muted">
              Analisa suas partidas pessoais já avaliadas (excluindo partidas de adversários), identifica quais finais
              surgem com mais frequência, aponta <strong>vitórias teóricas desperdiçadas</strong> e{' '}
              <strong>empates não preservados</strong>, recomenda módulos exatos do currículo e converte posições reais
              em exercícios práticos.
            </p>
            <div className="oa-ex-controls">
              <button
                type="button"
                className="control accent"
                disabled={analyzingPlayer}
                onClick={() => void handleAnalyzePlayerEndgames(true)}
              >
                {analyzingPlayer ? 'Analisando finais reais...' : 'Analisar finais reais e gerar exercícios'}
              </button>
              <button
                type="button"
                className="control subtle"
                onClick={() => void handleStartSession('own_games_endgames')}
              >
                Treinar finais extraídos das minhas partidas
              </button>
            </div>

            {playerReport && (
              <div className="oa-comparison-results">
                <div className="oa-kpi-strip">
                  <div className="oa-kpi">
                    <strong>{playerReport.totalAnalyzedPersonalGames}</strong>
                    <span>Partidas analisadas</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{playerReport.gamesReachingEndgame}</strong>
                    <span>Chegaram ao final</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{playerReport.wastedTheoreticalWins}</strong>
                    <span>Vitórias desperdiçadas</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{playerReport.unpreservedDraws}</strong>
                    <span>Empates perdidos</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{playerReport.personalExercises.length}</strong>
                    <span>Exercícios gerados</span>
                  </div>
                </div>

                {playerReport.classStats.length > 0 && (
                  <>
                    <h4 className="oa-subheading">Frequência por Classe de Final</h4>
                    <div className="oa-table-wrap">
                      <table className="oa-table">
                        <thead>
                          <tr>
                            <th>Classe de Final</th>
                            <th>Partidas</th>
                            <th>Perda média (%)</th>
                            <th>Vitórias perdidas</th>
                            <th>Empates perdidos</th>
                            <th>Módulos recomendados</th>
                          </tr>
                        </thead>
                        <tbody>
                          {playerReport.classStats.map((st) => (
                            <tr key={st.endgameClass}>
                              <td>{st.label}</td>
                              <td>{st.gamesCount}</td>
                              <td>{st.avgWinPctLoss.toFixed(1)}%</td>
                              <td>{st.wastedWins}</td>
                              <td>{st.unpreservedDraws}</td>
                              <td>
                                {st.recommendedModules.map((slug) => (
                                  <button
                                    key={slug}
                                    type="button"
                                    className="control subtle"
                                    onClick={() => void openModule(slug)}
                                  >
                                    {slug}
                                  </button>
                                ))}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </>
                )}

                {playerReport.recommendations.length > 0 && (
                  <>
                    <h4 className="oa-subheading">Módulos Recomendados para Suas Deficiências</h4>
                    <div className="oa-variant-list">
                      {playerReport.recommendations.map((rec) => (
                        <div key={rec.moduleSlug} className="oa-variant-row">
                          <div>
                            <span className="pill subtle">{rec.levelLabel}</span>{' '}
                            <strong>{rec.moduleTitle}</strong> ({rec.evidenceCount} ocorrência(s))
                            <p className="muted">{rec.reason}</p>
                          </div>
                          <div className="oa-ex-controls">
                            <button
                              type="button"
                              className="control accent"
                              onClick={() => void openModule(rec.moduleSlug)}
                            >
                              Estudar módulo
                            </button>
                            {rec.sampleGameIds[0] !== undefined && (
                              <button
                                type="button"
                                className="control subtle"
                                onClick={() => onOpenGameReview(rec.sampleGameIds[0])}
                              >
                                Abrir partida
                              </button>
                            )}
                          </div>
                        </div>
                      ))}
                    </div>
                  </>
                )}

                {playerReport.personalExercises.length > 0 && (
                  <>
                    <h4 className="oa-subheading">
                      Exercícios Convertidos Automaticamente ({playerReport.personalExercises.length})
                    </h4>
                    <div className="oa-variant-list">
                      {playerReport.personalExercises.slice(0, 12).map((ex) => (
                        <div key={ex.id} className="oa-variant-row">
                          <div>
                            <span className="pill subtle">{ex.lossKind}</span>{' '}
                            <strong>Partida #{ex.gameId} (lance {ex.ply})</strong> · Módulo:{' '}
                            {ex.recommendedModuleTitle}
                            <p className="muted">
                              Jogado: {ex.playedMoveSan} · Melhor: {ex.bestMoveSan} · {ex.evidenceNote}
                            </p>
                          </div>
                          <div className="oa-ex-controls">
                            <button
                              type="button"
                              className="control subtle"
                              onClick={() => onOpenFenInAnalysis(ex.fen)}
                            >
                              Analisar
                            </button>
                            <button
                              type="button"
                              className="control subtle"
                              onClick={() => onOpenGameReview(ex.gameId, ex.ply)}
                            >
                              Ver partida
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </>
                )}

                <p className="muted"><small>{playerReport.methodologyNote}</small></p>
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  )
}
