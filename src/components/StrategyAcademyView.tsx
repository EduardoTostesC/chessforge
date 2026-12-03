import { Chess, type Square } from 'chess.js'
import { useCallback, useEffect, useMemo, useState } from 'react'
import type { Promotion } from '../domain/chess'
import {
  previewCalculationExercises,
  previewEvaluateCalculationProposal,
  previewEvaluateGuessMove,
  previewPlayerStrategyIntegration,
  previewStrategyAcademyOverview,
  previewStrategyConceptDetail,
} from '../domain/strategyAcademyPreview'
import { parseAndValidateVariationWithChessJs } from '../domain/strategyValidation'
import {
  describeError,
  desktop,
  desktopAvailable,
  type CalculationExerciseItem,
  type CalculationProposalResult,
  type GuessMoveResult,
  type StrategyAcademyOverview,
  type StrategyConceptDetail,
  type StrategyPlayerIntegrationReport,
} from '../infrastructure/desktop'
import { Board } from './Board'

type WorkspaceTab = 'curriculum' | 'calculation' | 'guess' | 'integration'
type GroupFilter = 'all' | 'evaluation_structures' | 'pieces_dynamics' | 'operations_transitions'

type Props = {
  active: boolean
  revision: number
  onOpenFenInAnalysis: (fen: string) => void
  onOpenGameReview: (gameId: number, ply?: number) => void
  onOpenOpenings: () => void
  onOpenEndgames: () => void
}

const GROUP_FILTERS: Array<{ id: GroupFilter; label: string }> = [
  { id: 'all', label: 'Todos (28)' },
  { id: 'evaluation_structures', label: 'Estruturas & Avaliação (12)' },
  { id: 'pieces_dynamics', label: 'Peças & Dinâmica (10)' },
  { id: 'operations_transitions', label: 'Operações & Transições (6)' },
]

const EVAL_OPTIONS: Array<{ id: string; label: string }> = [
  { id: 'white_winning', label: 'Brancas com vantagem decisiva' },
  { id: 'white_better', label: 'Brancas melhores' },
  { id: 'equal_dynamic', label: 'Equilíbrio dinâmico / chances recíprocas' },
  { id: 'black_better', label: 'Pretas melhores' },
  { id: 'black_winning', label: 'Pretas com vantagem decisiva' },
]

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

export function StrategyAcademyView({
  active,
  revision,
  onOpenFenInAnalysis,
  onOpenGameReview,
  onOpenOpenings,
  onOpenEndgames,
}: Props) {
  const [tab, setTab] = useState<WorkspaceTab>('curriculum')
  const [overview, setOverview] = useState<StrategyAcademyOverview | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [statusMsg, setStatusMsg] = useState<string | null>(null)

  // Aba 1: Currículo (28 conceitos)
  const [groupFilter, setGroupFilter] = useState<GroupFilter>('all')
  const [searchQuery, setSearchQuery] = useState('')
  const [selectedSlug, setSelectedSlug] = useState<string | null>(null)
  const [conceptDetail, setConceptDetail] = useState<StrategyConceptDetail | null>(null)
  const [loadingDetail, setLoadingDetail] = useState(false)
  const [quizAnswer, setQuizAnswer] = useState<number | null>(null)
  const [notesDraft, setNotesDraft] = useState('')
  const [guessInput, setGuessInput] = useState('')
  const [guessResult, setGuessResult] = useState<GuessMoveResult | null>(null)
  const [busyGuess, setBusyGuess] = useState(false)

  // Aba 2: Laboratório de Cálculo (9 categorias)
  const [calcCategory, setCalcCategory] = useState<string>('all')
  const [calcExercises, setCalcExercises] = useState<CalculationExerciseItem[]>([])
  const [activeCalcId, setActiveCalcId] = useState<string>('calc-candidate-1')
  const [proposedLine, setProposedLine] = useState('')
  const [userEval, setUserEval] = useState('equal_dynamic')
  const [userReasoning, setUserReasoning] = useState('')
  const [showCalcHints, setShowCalcHints] = useState(false)
  const [calcResult, setCalcResult] = useState<CalculationProposalResult | null>(null)
  const [showResultingBoard, setShowResultingBoard] = useState(false)
  const [busyCalc, setBusyCalc] = useState(false)

  // Aba 3: Arena Adivinhe o Lance (28 Partidas Modelo)
  const [arenaSlug, setArenaSlug] = useState<string>('positional_evaluation')
  const [arenaDetail, setArenaDetail] = useState<StrategyConceptDetail | null>(null)
  const [arenaGuessInput, setArenaGuessInput] = useState('')
  const [arenaGuessResult, setArenaGuessResult] = useState<GuessMoveResult | null>(null)

  // Aba 4: Integração com Meu Jogo
  const [integrationReport, setIntegrationReport] =
    useState<StrategyPlayerIntegrationReport | null>(null)
  const [loadingIntegration, setLoadingIntegration] = useState(false)

  const refreshOverview = useCallback(async () => {
    setLoading(true)
    setError(null)
    try {
      if (desktopAvailable) {
        const [ov, exs] = await Promise.all([
          desktop.getStrategyAcademyOverview(),
          desktop.listCalculationExercises(null),
        ])
        setOverview(ov)
        setCalcExercises(exs)
      } else {
        setOverview(previewStrategyAcademyOverview())
        setCalcExercises(previewCalculationExercises(null))
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    if (!active && overview) return
    void refreshOverview()
  }, [active, revision, refreshOverview])

  const openConcept = useCallback(async (slug: string) => {
    setSelectedSlug(slug)
    setLoadingDetail(true)
    setError(null)
    setStatusMsg(null)
    setQuizAnswer(null)
    setGuessResult(null)
    setGuessInput('')
    try {
      const det = desktopAvailable
        ? await desktop.getStrategyConceptDetail(slug)
        : previewStrategyConceptDetail(slug)
      setConceptDetail(det)
      setNotesDraft(det.progress.userNotes)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoadingDetail(false)
    }
  }, [])

  const loadArenaConcept = useCallback(async (slug: string) => {
    setArenaSlug(slug)
    setArenaGuessResult(null)
    setArenaGuessInput('')
    try {
      const det = desktopAvailable
        ? await desktop.getStrategyConceptDetail(slug)
        : previewStrategyConceptDetail(slug)
      setArenaDetail(det)
    } catch (err) {
      setError(describeError(err))
    }
  }, [])

  useEffect(() => {
    if (tab === 'guess' && !arenaDetail) {
      void loadArenaConcept(arenaSlug)
    }
  }, [tab, arenaDetail, arenaSlug, loadArenaConcept])

  const refreshIntegration = useCallback(async () => {
    setLoadingIntegration(true)
    setError(null)
    try {
      const rep = desktopAvailable
        ? await desktop.analyzePlayerStrategyIntegration()
        : previewPlayerStrategyIntegration()
      setIntegrationReport(rep)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoadingIntegration(false)
    }
  }, [])

  useEffect(() => {
    if (tab === 'integration' && !integrationReport) {
      void refreshIntegration()
    }
  }, [tab, integrationReport, refreshIntegration])

  const filteredConcepts = useMemo(() => {
    if (!overview) return []
    const q = searchQuery.trim().toLowerCase()
    return overview.concepts.filter((c) => {
      if (groupFilter !== 'all' && c.group !== groupFilter) return false
      if (!q) return true
      return (
        c.title.toLowerCase().includes(q) ||
        c.summary.toLowerCase().includes(q) ||
        c.modelGameLabel.toLowerCase().includes(q)
      )
    })
  }, [overview, groupFilter, searchQuery])

  const filteredCalcExercises = useMemo(() => {
    if (calcCategory === 'all') return calcExercises
    return calcExercises.filter((e) => e.category === calcCategory)
  }, [calcExercises, calcCategory])

  const activeCalcExercise = useMemo(() => {
    return (
      filteredCalcExercises.find((e) => e.exerciseId === activeCalcId) ??
      filteredCalcExercises[0] ??
      calcExercises[0] ??
      null
    )
  }, [filteredCalcExercises, calcExercises, activeCalcId])

  const liveCalcCheck = useMemo(() => {
    if (!activeCalcExercise || !proposedLine.trim()) return null
    return parseAndValidateVariationWithChessJs(activeCalcExercise.fen, proposedLine)
  }, [activeCalcExercise, proposedLine])

  async function handleCompleteStep(stepKind: 'lesson' | 'model_game') {
    if (!conceptDetail) return
    setError(null)
    try {
      if (desktopAvailable) {
        const prog = await desktop.completeStrategyStep(conceptDetail.slug, stepKind)
        setConceptDetail({ ...conceptDetail, progress: prog })
        await refreshOverview()
      } else {
        setConceptDetail({
          ...conceptDetail,
          progress: {
            ...conceptDetail.progress,
            lessonCompleted: conceptDetail.progress.lessonCompleted || stepKind === 'lesson',
            modelGameCompleted:
              conceptDetail.progress.modelGameCompleted || stepKind === 'model_game',
            masteryScore: Math.max(conceptDetail.progress.masteryScore, stepKind === 'lesson' ? 10 : 20),
            masteryStatus: 'studying',
          },
        })
      }
      setStatusMsg(
        stepKind === 'lesson'
          ? 'Lição teórica marcada como estudada (domínio completo exige prática em cálculo e Adivinhe o Lance).'
          : 'Partida modelo marcada como estudada.',
      )
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleSaveNotes() {
    if (!conceptDetail) return
    setError(null)
    try {
      if (desktopAvailable) {
        const prog = await desktop.saveStrategyNotes(conceptDetail.slug, notesDraft)
        setConceptDetail({ ...conceptDetail, progress: prog })
      } else {
        setConceptDetail({
          ...conceptDetail,
          progress: { ...conceptDetail.progress, userNotes: notesDraft },
        })
      }
      setStatusMsg('Anotações de meio-jogo salvas localmente.')
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function runGuessMove(slug: string, moveStr: string, target: 'detail' | 'arena') {
    const trimmed = moveStr.trim()
    if (!trimmed) return
    setBusyGuess(true)
    setError(null)
    try {
      const res = desktopAvailable
        ? await desktop.submitGuessMove({ conceptSlug: slug, playedMoveUci: trimmed })
        : previewEvaluateGuessMove(slug, trimmed)
      if (target === 'detail') {
        setGuessResult(res)
        if (conceptDetail && conceptDetail.slug === slug) {
          setConceptDetail({ ...conceptDetail, progress: res.progress })
        }
      } else {
        setArenaGuessResult(res)
        if (arenaDetail && arenaDetail.slug === slug) {
          setArenaDetail({ ...arenaDetail, progress: res.progress })
        }
      }
      if (desktopAvailable) {
        await refreshOverview()
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusyGuess(false)
    }
  }

  function handleBoardGuessMove(
    slug: string,
    target: 'detail' | 'arena',
    from: Square,
    to: Square,
    promotion?: Promotion,
  ) {
    const uci = `${from}${to}${promotion ?? ''}`
    void runGuessMove(slug, uci, target)
  }

  async function handleSubmitCalculation() {
    if (!activeCalcExercise) return
    setBusyCalc(true)
    setError(null)
    setShowResultingBoard(false)
    try {
      const res = desktopAvailable
        ? await desktop.submitCalculationProposal({
            exerciseId: activeCalcExercise.exerciseId,
            proposedLine,
            userEval,
            userReasoning,
          })
        : previewEvaluateCalculationProposal(
            activeCalcExercise.exerciseId,
            proposedLine,
            userEval,
            userReasoning,
          )
      setCalcResult(res)
      if (desktopAvailable) {
        await refreshOverview()
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusyCalc(false)
    }
  }

  return (
    <section className="strategy-academy" aria-label="ChessForge Strategy Academy">
      <div className="edu-card oa-hero">
        <div className="oa-hero-head">
          <div>
            <h2>ChessForge Strategy Academy</h2>
            <p className="muted">
              Meio-jogo, avaliação posicional, cálculo estratégico livre (sem restringir à única PV da
              engine) e 28 partidas modelo históricas no modo Adivinhe o Lance.
            </p>
          </div>
          {overview && (
            <div className="oa-hero-metrics">
              <div className="oa-kpi">
                <strong>{overview.totalConcepts}</strong>
                <span>Conceitos</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.totalModelGames}</strong>
                <span>Partidas modelo</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.calculationCategories.length}</strong>
                <span>Tipos de cálculo</span>
              </div>
              <div className="oa-kpi">
                <strong>{overview.dueReviewsCount}</strong>
                <span>Revisões FSRS-5</span>
              </div>
            </div>
          )}
        </div>
        {overview && (
          <div className="oa-uncertainty-note">
            <strong>Transparência sobre engines:</strong> {overview.engineLimitationsPolicy}
          </div>
        )}
      </div>

      <div className="edu-subtabs" role="tablist" aria-label="Seções da Strategy Academy">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'curriculum'}
          className={tab === 'curriculum' ? 'control accent' : 'control subtle'}
          onClick={() => setTab('curriculum')}
        >
          Currículo (28 Conceitos)
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'calculation'}
          className={tab === 'calculation' ? 'control accent' : 'control subtle'}
          onClick={() => setTab('calculation')}
        >
          Laboratório de Cálculo (9 Categorias)
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'guess'}
          className={tab === 'guess' ? 'control accent' : 'control subtle'}
          onClick={() => setTab('guess')}
        >
          Adivinhe o Lance (28 Partidas)
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'integration'}
          className={tab === 'integration' ? 'control accent' : 'control subtle'}
          onClick={() => setTab('integration')}
        >
          Integração com Meu Jogo
        </button>
      </div>

      {error && (
        <div className="edu-card oa-check-err" role="alert">
          {error}
        </div>
      )}
      {statusMsg && <div className="edu-card oa-check-ok">{statusMsg}</div>}
      {loading && !overview && <div className="edu-card muted">Carregando Strategy Academy…</div>}

      {/* ABA 1: CURRÍCULO (28 CONCEITOS) */}
      {tab === 'curriculum' && overview && (
        <div className="oa-catalog-shell">
          {!selectedSlug ? (
            <>
              <div className="edu-card">
                <div className="oa-level-tabs">
                  {GROUP_FILTERS.map((f) => (
                    <button
                      key={f.id}
                      type="button"
                      className={groupFilter === f.id ? 'control accent' : 'control subtle'}
                      onClick={() => setGroupFilter(f.id)}
                    >
                      {f.label}
                    </button>
                  ))}
                </div>
                <div className="oa-form-row">
                  <label>
                    Buscar conceito, estrutura ou partida modelo
                    <input
                      type="search"
                      value={searchQuery}
                      onChange={(e) => setSearchQuery(e.target.value)}
                      placeholder="Ex.: Carlsbad, IQP, Profilaxia, Capablanca, Siciliana…"
                    />
                  </label>
                </div>
                <p className="oa-expansion-note">{overview.editorialPolicyNote}</p>
              </div>

              <div className="oa-grid">
                {filteredConcepts.map((c) => (
                  <article key={c.slug} className="edu-card oa-card">
                    <div className="oa-card-meta">
                      <span>{c.groupLabel}</span> · <span>Verificado ({c.editorialStatus})</span>
                    </div>
                    <h3>{c.title}</h3>
                    <p className="oa-card-summary">{c.summary}</p>
                    <div className="oa-pgn-chip">{c.modelGameLabel}</div>
                    <div className="oa-subvariant-tags">
                      <span className="tag-chip">
                        Domínio: {MASTERY_LABELS[c.masteryStatus] ?? c.masteryStatus} ({c.masteryScore.toFixed(0)}%)
                      </span>
                      <span className="tag-chip">
                        {c.relatedOpeningSlugs.length} abertura(s) · {c.relatedEndgameSlugs.length} final(is)
                      </span>
                      {c.userMatchingOpeningGames > 0 && (
                        <span className="tag-chip">
                          {c.userMatchingOpeningGames} partida(s) sua(s) ligadas
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      className="control accent"
                      onClick={() => void openConcept(c.slug)}
                    >
                      Estudar conceito & Partida Modelo
                    </button>
                  </article>
                ))}
              </div>
            </>
          ) : (
            <div className="oa-course-view">
              <div className="edu-card">
                <div className="oa-course-actions">
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => {
                      setSelectedSlug(null)
                      setConceptDetail(null)
                      setGuessResult(null)
                    }}
                  >
                    ← Voltar aos 28 conceitos
                  </button>
                  {conceptDetail && (
                    <>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => onOpenFenInAnalysis(conceptDetail.diagramFen)}
                      >
                        Abrir diagrama na Análise
                      </button>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => void handleCompleteStep('lesson')}
                      >
                        {conceptDetail.progress.lessonCompleted
                          ? '✓ Lição concluída'
                          : 'Marcar lição como estudada'}
                      </button>
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => void handleCompleteStep('model_game')}
                      >
                        {conceptDetail.progress.modelGameCompleted
                          ? '✓ Partida modelo concluída'
                          : 'Marcar partida modelo concluída'}
                      </button>
                    </>
                  )}
                </div>

                {loadingDetail && <p className="muted">Carregando conceito…</p>}
                {conceptDetail && (
                  <>
                    <div className="oa-theory-meta" style={{ marginTop: '0.75rem' }}>
                      <span className="tag-chip">{conceptDetail.groupLabel}</span>
                      <span className="tag-chip">
                        Editorial: {conceptDetail.editorialStatus} ({conceptDetail.editorialVerifiedOn})
                      </span>
                      <span className="tag-chip">
                        Domínio: {MASTERY_LABELS[conceptDetail.progress.masteryStatus] ?? conceptDetail.progress.masteryStatus} (
                        {conceptDetail.progress.masteryScore.toFixed(0)}%)
                      </span>
                      <span className="tag-chip">
                        FSRS-5: {conceptDetail.progress.srsState} ({conceptDetail.progress.srsReps} rev.)
                      </span>
                    </div>
                    <h2 style={{ marginTop: '0.5rem' }}>{conceptDetail.title}</h2>
                    <p>{conceptDetail.deepExplanation}</p>

                    <div className="oa-course-main-grid" style={{ marginTop: '0.85rem' }}>
                      <div className="oa-board-frame">
                        <div className="oa-board-caption">
                          {conceptDetail.modelGame.criticalMoment.title} (
                          {conceptDetail.modelGame.criticalMoment.sideToMove === 'white'
                            ? 'Jogam as Brancas'
                            : 'Jogam as Pretas'}
                          )
                        </div>
                        <Board
                          position={safeChess(conceptDetail.modelGame.criticalMoment.fen)}
                          flipped={conceptDetail.modelGame.criticalMoment.sideToMove === 'black'}
                          editable={!busyGuess}
                          onMove={(from, to, promo) =>
                            handleBoardGuessMove(conceptDetail.slug, 'detail', from, to, promo)
                          }
                        />
                        <p className="muted" style={{ fontSize: '0.82rem', marginTop: '0.35rem' }}>
                          Mova uma peça no tabuleiro acima ou digite um lance abaixo para testar o modo{' '}
                          <strong>Adivinhe o Lance</strong> (5 categorias).
                        </p>
                      </div>

                      <div className="oa-content-col">
                        <div className="oa-level-card">
                          <h3>Critérios de Avaliação Posicional</h3>
                          <ul>
                            {conceptDetail.evaluationCriteria.map((c, idx) => (
                              <li key={idx}>{c}</li>
                            ))}
                          </ul>
                        </div>

                        <div className="oa-two-col">
                          <div className="oa-level-card">
                            <h4>Planos das Brancas</h4>
                            <ul>
                              {conceptDetail.whitePlans.map((p, idx) => (
                                <li key={idx}>{p}</li>
                              ))}
                            </ul>
                          </div>
                          <div className="oa-level-card">
                            <h4>Planos das Pretas</h4>
                            <ul>
                              {conceptDetail.blackPlans.map((p, idx) => (
                                <li key={idx}>{p}</li>
                              ))}
                            </ul>
                          </div>
                        </div>

                        <div className="oa-level-card">
                          <h4>Erros comuns a evitar</h4>
                          <ul>
                            {conceptDetail.commonMistakes.map((m, idx) => (
                              <li key={idx}>{m}</li>
                            ))}
                          </ul>
                        </div>

                        {/* Conexão com Opening Academy e Endgame Academy */}
                        <div className="oa-two-col">
                          <div className="oa-level-card">
                            <h4>Aberturas relacionadas (Opening Academy)</h4>
                            <div className="oa-subvariant-tags">
                              {conceptDetail.relatedOpenings.map((o) => (
                                <button
                                  key={o.openingSlug}
                                  type="button"
                                  className="control subtle"
                                  onClick={onOpenOpenings}
                                >
                                  {o.openingName}
                                  {o.userGamesCount > 0 ? ` (${o.userGamesCount} suas)` : ''}
                                </button>
                              ))}
                            </div>
                          </div>
                          <div className="oa-level-card">
                            <h4>Finais resultantes (Endgame Academy)</h4>
                            <div className="oa-subvariant-tags">
                              {conceptDetail.relatedEndgames.map((e) => (
                                <button
                                  key={e.endgameSlug}
                                  type="button"
                                  className="control subtle"
                                  onClick={onOpenEndgames}
                                >
                                  {e.endgameTitle}
                                </button>
                              ))}
                            </div>
                          </div>
                        </div>
                      </div>
                    </div>

                    {/* Partida Modelo + Adivinhe o Lance (5 categorias) + Compreensão */}
                    <div className="oa-model-game" style={{ marginTop: '1rem' }}>
                      <h3>Partida Modelo: {conceptDetail.modelGame.title}</h3>
                      <div className="oa-card-meta">
                        {conceptDetail.modelGame.white} vs. {conceptDetail.modelGame.black} ·{' '}
                        {conceptDetail.modelGame.event} ({conceptDetail.modelGame.year}) · ECO{' '}
                        {conceptDetail.modelGame.eco} · {conceptDetail.modelGame.result}
                      </div>
                      <p className="muted" style={{ fontSize: '0.82rem' }}>
                        {conceptDetail.modelGame.provenance}
                      </p>
                      <p>{conceptDetail.modelGame.criticalMoment.contextExplanation}</p>

                      <div className="oa-form-row">
                        <label>
                          Adivinhe o Lance (digite SAN ou UCI, ex.: {conceptDetail.modelGame.criticalMoment.masterMoveSan} ou mova no tabuleiro)
                          <input
                            type="text"
                            value={guessInput}
                            onChange={(e) => setGuessInput(e.target.value)}
                            placeholder="Ex.: Ne4, d6, c5 ou f6e4"
                          />
                        </label>
                        <button
                          type="button"
                          className="control accent"
                          disabled={busyGuess || !guessInput.trim()}
                          onClick={() => void runGuessMove(conceptDetail.slug, guessInput, 'detail')}
                        >
                          Avaliar lance (5 categorias)
                        </button>
                      </div>

                      {guessResult && (
                        <div className="oa-level-card" style={{ marginTop: '0.5rem' }}>
                          <div className="oa-theory-meta">
                            <span className={guessResult.isAcceptableDecision ? 'oa-check-ok' : 'oa-check-err'}>
                              <strong>Categoria: {guessResult.decisionLabel}</strong> ({guessResult.playedMoveSan})
                            </span>
                            <span className="tag-chip">Fonte: {guessResult.validationSource}</span>
                          </div>
                          <p>{guessResult.feedback}</p>
                          <div className="oa-two-col">
                            <div>
                              <strong>Lance do mestre:</strong> {guessResult.masterMoveSan} —{' '}
                              {guessResult.masterMoveNote}
                            </div>
                            <div>
                              <strong>Preferência da engine:</strong> {guessResult.enginePreferredSan} —{' '}
                              {guessResult.enginePreferredNote}
                            </div>
                          </div>
                          <div className="oa-pgn-chip">
                            Variante ilustrativa verificada: {guessResult.illustrativeVariation}
                          </div>
                          <p className="muted" style={{ fontSize: '0.82rem' }}>
                            <strong>Limitações da engine:</strong> {guessResult.engineLimitationNote}
                          </p>
                        </div>
                      )}

                      {/* Questão de compreensão */}
                      <div className="oa-level-card" style={{ marginTop: '0.65rem' }}>
                        <h4>Questão de compreensão</h4>
                        <p>{conceptDetail.modelGame.comprehension.question}</p>
                        <div className="oa-subvariant-tags">
                          {conceptDetail.modelGame.comprehension.options.map((opt, idx) => (
                            <button
                              key={idx}
                              type="button"
                              className={quizAnswer === idx ? 'control accent' : 'control subtle'}
                              onClick={() => setQuizAnswer(idx)}
                            >
                              {opt}
                            </button>
                          ))}
                        </div>
                        {quizAnswer !== null && (
                          <p
                            className={
                              quizAnswer === conceptDetail.modelGame.comprehension.correctIndex
                                ? 'oa-check-ok'
                                : 'oa-check-err'
                            }
                          >
                            {quizAnswer === conceptDetail.modelGame.comprehension.correctIndex
                              ? 'Correto! '
                              : 'Revise o conceito: '}
                            {conceptDetail.modelGame.comprehension.explanation}
                          </p>
                        )}
                      </div>
                    </div>

                    <label className="oa-notes-label">
                      Suas anotações estratégicas (salvas no SQLite local)
                      <textarea
                        rows={3}
                        value={notesDraft}
                        onChange={(e) => setNotesDraft(e.target.value)}
                        placeholder="Anote padrões, planos das suas próprias partidas ou ideias de cálculo…"
                      />
                    </label>
                    <button type="button" className="control subtle" onClick={() => void handleSaveNotes()}>
                      Salvar anotações
                    </button>
                  </>
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {/* ABA 2: LABORATÓRIO DE CÁLCULO (9 CATEGORIAS) */}
      {tab === 'calculation' && overview && (
        <div className="oa-catalog-shell">
          <div className="edu-card">
            <h3>Laboratório de Cálculo Estratégico (9 Categorias)</h3>
            <p className="muted">
              Proponha variantes livres (SAN ou UCI), registre sua avaliação posicional e justificativa.
              O laboratório valida a legalidade em tempo real e aceita alternativas defensáveis sem exigir
              reprodução literal de uma única PV da engine.
            </p>
            <div className="oa-level-tabs" style={{ marginTop: '0.5rem' }}>
              <button
                type="button"
                className={calcCategory === 'all' ? 'control accent' : 'control subtle'}
                onClick={() => setCalcCategory('all')}
              >
                Todas ({calcExercises.length})
              </button>
              {overview.calculationCategories.map((cat) => (
                <button
                  key={cat.id}
                  type="button"
                  className={calcCategory === cat.id ? 'control accent' : 'control subtle'}
                  onClick={() => {
                    setCalcCategory(cat.id)
                    const first = calcExercises.find((e) => e.category === cat.id)
                    if (first) {
                      setActiveCalcId(first.exerciseId)
                      setProposedLine('')
                      setCalcResult(null)
                      setShowCalcHints(false)
                      setShowResultingBoard(false)
                    }
                  }}
                >
                  {cat.label}
                </button>
              ))}
            </div>
          </div>

          {activeCalcExercise && (
            <div className="edu-card">
              <div className="oa-level-tabs" style={{ marginBottom: '0.75rem' }}>
                {filteredCalcExercises.map((ex) => (
                  <button
                    key={ex.exerciseId}
                    type="button"
                    className={
                      activeCalcExercise.exerciseId === ex.exerciseId
                        ? 'control accent'
                        : 'control subtle'
                    }
                    onClick={() => {
                      setActiveCalcId(ex.exerciseId)
                      setProposedLine('')
                      setUserReasoning('')
                      setCalcResult(null)
                      setShowCalcHints(false)
                      setShowResultingBoard(false)
                    }}
                  >
                    {ex.categoryLabel}
                  </button>
                ))}
              </div>

              <div className="oa-theory-meta">
                <span className="tag-chip">{activeCalcExercise.categoryLabel}</span>
                <span className="tag-chip">
                  {activeCalcExercise.sideToMove === 'white' ? 'Jogam as Brancas' : 'Jogam as Pretas'}
                </span>
                {activeCalcExercise.isBlindMode && (
                  <span className="tag-chip">Modo Cálculo sem mover peças</span>
                )}
              </div>
              <h3 style={{ marginTop: '0.45rem' }}>{activeCalcExercise.title}</h3>
              <p>{activeCalcExercise.prompt}</p>

              {activeCalcExercise.isBlindMode && (
                <div className="oa-uncertainty-note">
                  <strong>Cálculo sem mover peças ativo:</strong> o tabuleiro está bloqueado para arrasto —
                  visualize a variante mentalmente e digite sua continuação em SAN ou UCI no campo ao lado.
                </div>
              )}

              <div className="oa-practice-stage">
                <div className="oa-board-frame oa-board-sm">
                  <Board
                    position={safeChess(
                      showResultingBoard && calcResult?.resultingFen
                        ? calcResult.resultingFen
                        : activeCalcExercise.fen,
                    )}
                    flipped={activeCalcExercise.sideToMove === 'black'}
                    editable={false}
                    onMove={() => undefined}
                  />
                  <div className="oa-ex-controls" style={{ marginTop: '0.45rem' }}>
                    <button
                      type="button"
                      className="control subtle"
                      onClick={() => onOpenFenInAnalysis(activeCalcExercise.fen)}
                    >
                      Abrir na Análise
                    </button>
                    {calcResult?.resultingFen && (
                      <button
                        type="button"
                        className="control subtle"
                        onClick={() => setShowResultingBoard((v) => !v)}
                      >
                        {showResultingBoard ? 'Ver posição inicial' : 'Ver posição resultante'}
                      </button>
                    )}
                  </div>
                </div>

                <div className="oa-practice-info">
                  <div className="oa-editorial-inputs" style={{ marginTop: 0 }}>
                    <label>
                      Variante proposta (SAN ou UCI — ex.: {activeCalcExercise.primaryLineSan.join(' ')})
                      <input
                        type="text"
                        value={proposedLine}
                        onChange={(e) => setProposedLine(e.target.value)}
                        placeholder="Ex.: Bd2 Bxd2+ Nxd2 ou c1d2 b4d2 b1d2"
                      />
                    </label>
                    {liveCalcCheck && (
                      <div className={liveCalcCheck.legal ? 'oa-check-ok' : 'oa-check-err'}>
                        {liveCalcCheck.legal
                          ? `Pré-validação chess.js OK: ${liveCalcCheck.movesSan.join(' ')}`
                          : liveCalcCheck.error}
                      </div>
                    )}

                    <label>
                      Sua avaliação da posição resultante
                      <select value={userEval} onChange={(e) => setUserEval(e.target.value)}>
                        {EVAL_OPTIONS.map((o) => (
                          <option key={o.id} value={o.id}>
                            {o.label}
                          </option>
                        ))}
                      </select>
                    </label>

                    <label>
                      Seu raciocínio estratégico (plano, ameaças e desequilíbrios)
                      <textarea
                        rows={3}
                        value={userReasoning}
                        onChange={(e) => setUserReasoning(e.target.value)}
                        placeholder="Descreva por que escolheu esta variante, qual ameaça neutralizou e como avalia o final da linha…"
                      />
                    </label>
                  </div>

                  <div className="oa-ex-controls">
                    <button
                      type="button"
                      className="control accent"
                      disabled={busyCalc || !proposedLine.trim()}
                      onClick={() => void handleSubmitCalculation()}
                    >
                      {busyCalc ? 'Validando variante…' : 'Avaliar variante proposta'}
                    </button>
                    <button
                      type="button"
                      className="control subtle"
                      onClick={() => setShowCalcHints((v) => !v)}
                    >
                      {showCalcHints ? 'Ocultar lances candidatos' : 'Ver lances candidatos'}
                    </button>
                  </div>

                  {showCalcHints && (
                    <div className="oa-level-card">
                      <strong>Lances candidatos de referência:</strong>
                      <ul>
                        {activeCalcExercise.candidateMovesHint.map((h, i) => (
                          <li key={i}>{h}</li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {calcResult && (
                    <div className="oa-level-card">
                      <div className="oa-theory-meta">
                        <span className={calcResult.acceptedDefensible ? 'oa-check-ok' : 'oa-check-err'}>
                          <strong>Veredito: {calcResult.verdictLabel}</strong>
                        </span>
                        <span className="tag-chip">Fonte: {calcResult.validationSource}</span>
                      </div>
                      <p>{calcResult.feedback}</p>
                      <div className="oa-pgn-chip">
                        Linha validada: {calcResult.proposedLineSan.join(' ')} (UCI:{' '}
                        {calcResult.proposedLineUci.join(' ')})
                      </div>
                      <p style={{ fontSize: '0.84rem' }}>
                        <strong>Avaliação esperada:</strong> {calcResult.expectedEvalLabel} (
                        {calcResult.userEvalMatchesDirection
                          ? 'alinhada com sua avaliação'
                          : 'revise a direção da sua avaliação'}
                        )
                      </p>
                      <p className="muted" style={{ fontSize: '0.82rem' }}>
                        {calcResult.engineNote}
                      </p>
                      <p className="muted" style={{ fontSize: '0.82rem' }}>
                        <strong>Limitações da engine:</strong> {calcResult.engineLimitationNote}
                      </p>
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* ABA 3: ARENA ADIVINHE O LANCE (28 PARTIDAS MODELO) */}
      {tab === 'guess' && overview && (
        <div className="oa-catalog-shell">
          <div className="edu-card">
            <h3>Modo Adivinhe o Lance — 28 Partidas Históricas Verificadas</h3>
            <p className="muted">
              Cada tentativa distingue explicitamente 5 categorias: <strong>Lance jogado pelo mestre</strong>,{' '}
              <strong>Lance preferido pela engine</strong>, <strong>Alternativa equivalente</strong>,{' '}
              <strong>Decisão prática aceitável</strong> e <strong>Erro objetivo</strong>.
            </p>
            <div className="oa-form-row">
              <label>
                Escolher partida modelo (28 disponíveis)
                <select
                  value={arenaSlug}
                  onChange={(e) => void loadArenaConcept(e.target.value)}
                >
                  {overview.concepts.map((c) => (
                    <option key={c.slug} value={c.slug}>
                      {c.title} — {c.modelGameLabel}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          </div>

          {arenaDetail && (
            <div className="edu-card">
              <h3>{arenaDetail.modelGame.title}</h3>
              <div className="oa-card-meta">
                {arenaDetail.modelGame.white} vs. {arenaDetail.modelGame.black} ({arenaDetail.modelGame.event},{' '}
                {arenaDetail.modelGame.year}) · ECO {arenaDetail.modelGame.eco}
              </div>
              <p>{arenaDetail.modelGame.criticalMoment.contextExplanation}</p>

              <div className="oa-practice-stage">
                <div className="oa-board-frame oa-board-sm">
                  <Board
                    position={safeChess(arenaDetail.modelGame.criticalMoment.fen)}
                    flipped={arenaDetail.modelGame.criticalMoment.sideToMove === 'black'}
                    editable={!busyGuess}
                    onMove={(from, to, promo) =>
                      handleBoardGuessMove(arenaDetail.slug, 'arena', from, to, promo)
                    }
                  />
                </div>
                <div className="oa-practice-info">
                  <div className="oa-form-row" style={{ marginTop: 0 }}>
                    <label>
                      Digite seu lance (SAN ou UCI) ou jogue no tabuleiro
                      <input
                        type="text"
                        value={arenaGuessInput}
                        onChange={(e) => setArenaGuessInput(e.target.value)}
                        placeholder="Ex.: Ne4, d6, c5 ou f6e4"
                      />
                    </label>
                    <button
                      type="button"
                      className="control accent"
                      disabled={busyGuess || !arenaGuessInput.trim()}
                      onClick={() => void runGuessMove(arenaDetail.slug, arenaGuessInput, 'arena')}
                    >
                      Enviar lance
                    </button>
                  </div>

                  {arenaGuessResult && (
                    <div className="oa-level-card">
                      <div className="oa-theory-meta">
                        <span
                          className={
                            arenaGuessResult.isAcceptableDecision ? 'oa-check-ok' : 'oa-check-err'
                          }
                        >
                          <strong>{arenaGuessResult.decisionLabel}</strong> ({arenaGuessResult.playedMoveSan})
                        </span>
                        <span className="tag-chip">Fonte: {arenaGuessResult.validationSource}</span>
                      </div>
                      <p>{arenaGuessResult.feedback}</p>
                      <div>
                        <strong>Mestre:</strong> {arenaGuessResult.masterMoveSan} —{' '}
                        {arenaGuessResult.masterMoveNote}
                      </div>
                      <div>
                        <strong>Engine:</strong> {arenaGuessResult.enginePreferredSan} —{' '}
                        {arenaGuessResult.enginePreferredNote}
                      </div>
                      <div className="oa-pgn-chip">
                        Variante verificada: {arenaGuessResult.illustrativeVariation}
                      </div>
                      <p className="muted" style={{ fontSize: '0.82rem' }}>
                        {arenaGuessResult.engineLimitationNote}
                      </p>
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* ABA 4: INTEGRAÇÃO COM MEU JOGO */}
      {tab === 'integration' && (
        <div className="oa-catalog-shell">
          <div className="edu-card">
            <div className="oa-hero-head">
              <div>
                <h3>Integração com Suas Partidas, Aberturas e Finais</h3>
                <p className="muted">
                  Cruza automaticamente suas aberturas reais e erros posicionais recorrentes no meio-jogo
                  (excluindo estritamente partidas de adversários) com as 28 lições desta academia.
                </p>
              </div>
              <button
                type="button"
                className="control accent"
                disabled={loadingIntegration}
                onClick={() => void refreshIntegration()}
              >
                {loadingIntegration ? 'Analisando…' : 'Atualizar diagnóstico de meio-jogo'}
              </button>
            </div>

            {integrationReport && (
              <>
                <div className="oa-goals-box">
                  <span>
                    <strong>{integrationReport.totalPersonalGamesAnalyzed}</strong> partidas pessoais analisadas
                  </span>
                  <span>
                    <strong>{integrationReport.middlegameErrorsDetected}</strong> erros de meio-jogo detectados
                  </span>
                  <span>
                    <strong>{integrationReport.recentCalculationLogsCount}</strong> registros de cálculo salvos
                  </span>
                </div>
                <p className="muted" style={{ fontSize: '0.84rem' }}>
                  {integrationReport.methodologyNote}
                </p>

                {integrationReport.topUserOpeningsLinked.length > 0 && (
                  <div className="oa-level-card" style={{ marginTop: '0.75rem' }}>
                    <h4>Suas aberturas mais frequentes conectadas ao meio-jogo</h4>
                    <div className="oa-subvariant-tags">
                      {integrationReport.topUserOpeningsLinked.map((o) => (
                        <button
                          key={o.openingSlug}
                          type="button"
                          className="control subtle"
                          onClick={onOpenOpenings}
                        >
                          {o.openingName} ({o.userGamesCount} partidas)
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                <h4 className="oa-subheading">Lições recomendadas para o seu meio-jogo</h4>
                {integrationReport.recommendations.length === 0 ? (
                  <p className="muted">
                    Importe e analise partidas pessoais (ou sincronize no módulo Integrações) para gerar
                    recomendações automáticas personalizadas.
                  </p>
                ) : (
                  <div className="oa-variant-list">
                    {integrationReport.recommendations.map((rec) => (
                      <div key={rec.conceptSlug} className="oa-variant-row">
                        <div>
                          <strong>{rec.conceptTitle}</strong>{' '}
                          <span className="tag-chip">{rec.groupLabel}</span>{' '}
                          <span className="tag-chip">{rec.evidenceCount} evidência(s)</span>
                          <p style={{ margin: '0.35rem 0', fontSize: '0.86rem' }}>{rec.reason}</p>
                        </div>
                        <div className="oa-ex-controls">
                          <button
                            type="button"
                            className="control accent"
                            onClick={() => {
                              setTab('curriculum')
                              void openConcept(rec.conceptSlug)
                            }}
                          >
                            Estudar lição
                          </button>
                          {rec.sampleGameIds.slice(0, 2).map((gid) => (
                            <button
                              key={gid}
                              type="button"
                              className="control subtle"
                              onClick={() => onOpenGameReview(gid)}
                            >
                              Revisar partida #{gid}
                            </button>
                          ))}
                          {rec.relatedEndgames.length > 0 && (
                            <button
                              type="button"
                              className="control subtle"
                              onClick={onOpenEndgames}
                            >
                              Ver final relacionado
                            </button>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </section>
  )
}
