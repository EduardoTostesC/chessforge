import { useCallback, useEffect, useMemo, useState } from 'react'
import { Chess, type Square } from 'chess.js'
import {
  AlertCircle,
  ArrowDownUp,
  ArrowLeft,
  BookMarked,
  BookOpenCheck,
  CheckCircle2,
  Clock,
  ExternalLink,
  GraduationCap,
  HelpCircle,
  Layers,
  LockOpen,
  Play,
  RefreshCw,
  Save,
  ShieldCheck,
  Sparkles,
} from 'lucide-react'
import { parseUciArrow, type Promotion } from '../domain/chess'
import {
  buildPreviewCourses,
  buildPreviewLessonDetail,
  EDU_ACTIVITY_KIND_LABELS,
  EDU_DOMAIN_LABELS,
  EDU_LEVEL_LABELS,
  MASTERY_STATUS_LABELS,
} from '../domain/educationPreview'
import {
  describeError,
  desktop,
  desktopAvailable,
  type EduActivity,
  type EduCourseOverview,
  type EduDomain,
  type EduLessonDetail,
  type EduLevel,
  type EduMasteryBreakdown,
} from '../infrastructure/desktop'
import { Board } from './Board'

const LEVEL_FILTERS: (EduLevel | 'all')[] = [
  'all',
  'basic',
  'intermediate',
  'advanced',
  'competitive',
  'specialist',
]

function safeChessFromFen(fen: string | null | undefined): Chess {
  try {
    return new Chess(fen || undefined)
  } catch {
    return new Chess()
  }
}

function statusTone(status: string): string {
  switch (status) {
    case 'mastered':
      return 'edu-badge mastered'
    case 'needs_retention':
      return 'edu-badge retention'
    case 'practicing':
      return 'edu-badge practicing'
    case 'reading':
      return 'edu-badge reading'
    default:
      return 'edu-badge'
  }
}

export function EducationCourseHub({
  domain,
  recommendedLevel,
  initialLessonId,
  revision = 0,
  onOpenFenInAnalysis,
  onOpenPgnInAnalysis,
  onOpenLibrary,
}: {
  domain: EduDomain
  recommendedLevel?: string | null
  initialLessonId?: string | null
  revision?: number
  onOpenFenInAnalysis?: (fen: string) => void
  onOpenPgnInAnalysis?: (pgn: string) => void
  onOpenLibrary?: () => void
}) {
  const [levelFilter, setLevelFilter] = useState<EduLevel | 'all'>('all')
  const [courses, setCourses] = useState<EduCourseOverview[]>([])
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [selectedLessonId, setSelectedLessonId] = useState<string | null>(initialLessonId ?? null)
  const [lessonDetail, setLessonDetail] = useState<EduLessonDetail | null>(null)
  const [lessonBusy, setLessonBusy] = useState(false)

  // Estado interativo do Player de Lição
  const [activeDiagramIdx, setActiveDiagramIdx] = useState(0)
  const [diagramFlipped, setDiagramFlipped] = useState(false)
  const [activeActivityIdx, setActiveActivityIdx] = useState(0)
  const [activityBoard, setActivityBoard] = useState<Chess>(() => new Chess())
  const [playedSequence, setPlayedSequence] = useState<string[]>([])
  const [selectedOption, setSelectedOption] = useState<string>('')
  const [hintShown, setHintShown] = useState(false)
  const [activityFeedback, setActivityFeedback] = useState<{
    passed: boolean
    text: string
    explanation: string
  } | null>(null)
  const [attemptStartedMs, setAttemptStartedMs] = useState<number>(() => Date.now())
  const [notesDraft, setNotesDraft] = useState('')
  const [notesSavedNotice, setNotesSavedNotice] = useState('')

  useEffect(() => {
    if (initialLessonId) {
      setSelectedLessonId(initialLessonId)
    }
  }, [initialLessonId])

  const loadCourses = useCallback(async () => {
    setLoading(true)
    setError('')
    try {
      if (desktopAvailable) {
        const list = await desktop.listEduCourses(domain, levelFilter)
        setCourses(Array.isArray(list) ? list : [])
      } else {
        const preview = buildPreviewCourses(domain, false)
        setCourses(levelFilter === 'all' ? preview : preview.filter((c) => c.level === levelFilter))
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoading(false)
    }
  }, [domain, levelFilter])

  useEffect(() => {
    void loadCourses()
  }, [loadCourses, revision])

  const openLesson = useCallback(
    async (lessonId: string, fallbackTitle?: string, fallbackLevel?: string) => {
      setSelectedLessonId(lessonId)
      setLessonBusy(true)
      setError('')
      setActivityFeedback(null)
      setHintShown(false)
      setPlayedSequence([])
      setSelectedOption('')
      setActiveDiagramIdx(0)
      setActiveActivityIdx(0)
      setNotesSavedNotice('')
      try {
        if (desktopAvailable) {
          const detail = await desktop.getEduLessonDetail(lessonId)
          setLessonDetail(detail)
          setNotesDraft(detail.progress.userNotes ?? '')
          const firstAct = detail.lesson.activities[0]
          setActivityBoard(safeChessFromFen(firstAct?.fen))
          setAttemptStartedMs(Date.now())
        } else {
          const preview = buildPreviewLessonDetail(
            lessonId,
            domain,
            fallbackTitle ?? 'Lição da Academia ChessForge',
            fallbackLevel ?? 'basic',
          )
          setLessonDetail(preview)
          setNotesDraft('')
          setActivityBoard(safeChessFromFen(preview.lesson.activities[0]?.fen))
          setAttemptStartedMs(Date.now())
        }
      } catch (err) {
        setError(describeError(err))
      } finally {
        setLessonBusy(false)
      }
    },
    [domain],
  )

  useEffect(() => {
    if (initialLessonId) {
      void openLesson(initialLessonId)
    }
  }, [initialLessonId, openLesson])

  const activeActivity: EduActivity | null = useMemo(() => {
    if (!lessonDetail) return null
    return lessonDetail.lesson.activities[activeActivityIdx] ?? null
  }, [lessonDetail, activeActivityIdx])

  const selectActivity = useCallback(
    (idx: number) => {
      if (!lessonDetail) return
      const act = lessonDetail.lesson.activities[idx]
      setActiveActivityIdx(idx)
      setActivityBoard(safeChessFromFen(act?.fen))
      setPlayedSequence([])
      setSelectedOption('')
      setHintShown(false)
      setActivityFeedback(null)
      setAttemptStartedMs(Date.now())
    },
    [lessonDetail],
  )

  const handleMarkRead = useCallback(async () => {
    if (!lessonDetail) return
    setLessonBusy(true)
    setError('')
    try {
      if (desktopAvailable) {
        const updated = await desktop.markEduLessonRead(lessonDetail.lesson.lessonId)
        setLessonDetail((prev) => (prev ? { ...prev, progress: updated } : prev))
        void loadCourses()
      } else {
        setLessonDetail((prev) => {
          if (!prev) return prev
          const p: EduMasteryBreakdown = {
            ...prev.progress,
            readCompleted: true,
            masteryStatus: prev.progress.masteryStatus === 'not_started' ? 'reading' : prev.progress.masteryStatus,
            masteryScore: prev.progress.masteryScore === 0 ? 15 : prev.progress.masteryScore,
          }
          return { ...prev, progress: p }
        })
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLessonBusy(false)
    }
  }, [lessonDetail, loadCourses])

  const handleSaveNotes = useCallback(async () => {
    if (!lessonDetail) return
    setLessonBusy(true)
    setError('')
    try {
      if (desktopAvailable) {
        const updated = await desktop.saveEduLessonNotes(lessonDetail.lesson.lessonId, notesDraft)
        setLessonDetail((prev) => (prev ? { ...prev, progress: updated } : prev))
      } else {
        setLessonDetail((prev) =>
          prev ? { ...prev, progress: { ...prev.progress, userNotes: notesDraft } } : prev,
        )
      }
      setNotesSavedNotice('Anotações salvas localmente.')
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLessonBusy(false)
    }
  }, [lessonDetail, notesDraft])

  const submitAttempt = useCallback(
    async (payload: { playedMovesUci?: string[]; selectedOptionId?: string | null; isSpacedReview?: boolean }) => {
      if (!lessonDetail || !activeActivity) return
      setLessonBusy(true)
      setError('')
      const elapsedMs = Math.max(200, Date.now() - attemptStartedMs)
      try {
        if (desktopAvailable) {
          const res = await desktop.submitEduActivityAttempt({
            lessonId: lessonDetail.lesson.lessonId,
            activityId: activeActivity.activityId,
            playedMovesUci: payload.playedMovesUci ?? [],
            selectedOptionId: payload.selectedOptionId ?? null,
            usedHint: activeActivity.allowHint ? hintShown : false,
            elapsedMs,
            isSpacedReview: Boolean(payload.isSpacedReview),
          })
          setActivityFeedback({
            passed: res.passed,
            text: res.feedback,
            explanation: res.explanation,
          })
          const refreshed = await desktop.getEduLessonDetail(lessonDetail.lesson.lessonId)
          setLessonDetail(refreshed)
          void loadCourses()
        } else {
          // Avaliação determinística de prévia no navegador (mesma regra estrita de domínio).
          let passed = false
          if (activeActivity.expectedMovesUci.length > 0) {
            const first = (payload.playedMovesUci?.[0] ?? '').toLowerCase()
            passed =
              first === activeActivity.expectedMovesUci[0]?.toLowerCase() ||
              activeActivity.equivalentFirstMovesUci.map((m) => m.toLowerCase()).includes(first)
          } else if (activeActivity.correctOptionId) {
            passed = payload.selectedOptionId === activeActivity.correctOptionId
          }
          setActivityFeedback({
            passed,
            text: passed
              ? 'Correto! Progresso atualizado na prévia do navegador.'
              : 'Resposta incorreta. Revise o conceito e tente novamente.',
            explanation: activeActivity.explanation,
          })
          setLessonDetail((prev) => {
            if (!prev) return prev
            const cur = prev.progress
            const nextExAtt = activeActivity.isUnseen ? cur.exercisesAttempted : cur.exercisesAttempted + 1
            const nextExPass =
              !activeActivity.isUnseen && passed ? cur.exercisesPassed + 1 : cur.exercisesPassed
            const nextNoHint =
              !activeActivity.isUnseen && passed && !hintShown
                ? cur.exercisesNoHintPassed + 1
                : cur.exercisesNoHintPassed
            const nextUnAtt = activeActivity.isUnseen ? cur.unseenAttempted + 1 : cur.unseenAttempted
            const nextUnPass = activeActivity.isUnseen && passed ? cur.unseenPassed + 1 : cur.unseenPassed
            const nextReps = passed ? cur.srsReps + 1 : cur.srsReps
            const exAcc = nextExAtt > 0 ? Math.round((nextExPass / nextExAtt) * 1000) / 10 : 0
            const hintInd = nextExPass > 0 ? Math.round((nextNoHint / nextExPass) * 1000) / 10 : 0
            const unAcc = nextUnAtt > 0 ? Math.round((nextUnPass / nextUnAtt) * 1000) / 10 : 0
            const retScore = nextReps >= 2 ? 100 : nextReps >= 1 ? 50 : 0
            const allOk = exAcc >= 80 && hintInd >= 75 && unAcc >= 75 && nextReps >= 2
            const status = allOk
              ? 'mastered'
              : exAcc >= 80 && hintInd >= 75 && unAcc >= 75
                ? 'needs_retention'
                : 'practicing'
            return {
              ...prev,
              progress: {
                ...cur,
                exercisesAttempted: nextExAtt,
                exercisesPassed: nextExPass,
                exercisesNoHintPassed: nextNoHint,
                unseenAttempted: nextUnAtt,
                unseenPassed: nextUnPass,
                exerciseAccuracyPct: exAcc,
                hintIndependencePct: hintInd,
                unseenAccuracyPct: unAcc,
                retentionScorePct: retScore,
                srsReps: nextReps,
                masteryStatus: status,
                masteryScore: Math.round((0.35 * exAcc + 0.2 * hintInd + 0.25 * unAcc + 0.2 * retScore) * 10) / 10,
                blockingCriteria: allOk
                  ? []
                  : cur.blockingCriteria.filter((c) => !(exAcc >= 80 && c.includes('80%'))),
              },
            }
          })
        }
      } catch (err) {
        setError(describeError(err))
      } finally {
        setLessonBusy(false)
      }
    },
    [activeActivity, attemptStartedMs, hintShown, lessonDetail, loadCourses],
  )

  const handleActivityBoardMove = useCallback(
    (from: Square, to: Square, promotion?: Promotion) => {
      if (!activeActivity || activeActivity.expectedMovesUci.length === 0) return
      const clone = safeChessFromFen(activityBoard.fen())
      const moved = clone.move({ from, to, promotion })
      if (!moved) return
      const uci = `${from}${to}${promotion ?? ''}`
      const nextSeq = [...playedSequence, uci]
      setActivityBoard(clone)
      setPlayedSequence(nextSeq)

      // Se a atividade exige 1 lance do jogador (ou completou toda a linha), avalia imediatamente.
      const expected = activeActivity.expectedMovesUci
      if (expected.length <= 1 || nextSeq.length >= expected.length) {
        void submitAttempt({ playedMovesUci: nextSeq })
        return
      }
      // Para sequências multi-lances, aplica resposta automática do oponente se o lance do jogador bateu.
      const expectedIdx = nextSeq.length - 1
      const isRightStep =
        expected[expectedIdx]?.toLowerCase() === uci.toLowerCase() ||
        (expectedIdx === 0 &&
          activeActivity.equivalentFirstMovesUci.map((m) => m.toLowerCase()).includes(uci.toLowerCase()))
      if (!isRightStep) {
        void submitAttempt({ playedMovesUci: nextSeq })
        return
      }
      const replyUci = expected[nextSeq.length]
      if (replyUci && replyUci.length >= 4) {
        const reply = clone.move({
          from: replyUci.slice(0, 2) as Square,
          to: replyUci.slice(2, 4) as Square,
          promotion: replyUci.length === 5 ? (replyUci[4] as Promotion) : undefined,
        })
        if (reply) {
          const withReply = [...nextSeq, replyUci]
          setActivityBoard(clone)
          setPlayedSequence(withReply)
          if (withReply.length >= expected.length) {
            void submitAttempt({ playedMovesUci: withReply })
          }
        }
      }
    },
    [activeActivity, activityBoard, playedSequence, submitAttempt],
  )

  const activeDiagram = lessonDetail?.lesson.diagrams[activeDiagramIdx] ?? null
  const diagramChess = useMemo(
    () => safeChessFromFen(activeDiagram?.fen),
    [activeDiagram?.fen],
  )

  // Visão de lição aberta
  if (selectedLessonId && lessonDetail) {
    const { lesson, progress } = lessonDetail
    const diagramArrow = parseUciArrow(activeDiagram?.arrows[0])

    return (
      <section className="edu-lesson-shell" aria-label={`Lição: ${lesson.title}`}>
        <div className="edu-lesson-topbar">
          <button
            type="button"
            className="control subtle"
            onClick={() => {
              setSelectedLessonId(null)
              setLessonDetail(null)
            }}
          >
            <ArrowLeft size={15} /> Voltar aos cursos de {EDU_DOMAIN_LABELS[domain]}
          </button>
          <div className="row wrap">
            <span className="edu-pill">{EDU_LEVEL_LABELS[(lessonDetail.level as EduLevel) || 'basic'] ?? lessonDetail.level}</span>
            <span className="edu-pill">
              <Clock size={13} /> ~{lesson.estimatedMinutes} min
            </span>
            <span className="edu-pill verified">
              <ShieldCheck size={13} /> Revisão: {lesson.reviewStatus}
            </span>
            <span className={statusTone(progress.masteryStatus)}>
              {MASTERY_STATUS_LABELS[progress.masteryStatus] ?? progress.masteryStatus} ({progress.masteryScore}%)
            </span>
          </div>
        </div>

        {error && (
          <p className="feedback error" role="alert">
            {error}
          </p>
        )}

        {lessonDetail.prerequisiteNotes.length > 0 && (
          <div className="edu-advisory-banner" role="status">
            <LockOpen size={16} />
            <div>
              <strong>Pré-requisito orientativo (acesso livre mantido):</strong>{' '}
              {lessonDetail.prerequisiteNotes.join(' ')}
            </div>
          </div>
        )}

        <div className="edu-lesson-grid">
          <article className="panel edu-theory-panel">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol">
                  <BookOpenCheck size={18} />
                </span>
                <div>
                  <h2>{lesson.title}</h2>
                  <p>Objetivos pedagógicos, explicação verificada e exemplos práticos</p>
                </div>
              </div>
              <button
                type="button"
                className={progress.readCompleted ? 'control subtle' : 'control accent'}
                disabled={lessonBusy || progress.readCompleted}
                onClick={handleMarkRead}
              >
                <CheckCircle2 size={15} />
                {progress.readCompleted ? 'Leitura registrada (15% máx.)' : 'Registrar leitura concluída'}
              </button>
            </header>

            <div className="panel-body edu-body-stack">
              <div className="edu-section">
                <h3>Objetivos pedagógicos</h3>
                <ul className="edu-bullet-list">
                  {lesson.objectives.map((obj, idx) => (
                    <li key={idx}>{obj}</li>
                  ))}
                </ul>
              </div>

              <div className="edu-section">
                <h3>Explicação conceitual</h3>
                <div className="edu-prose">
                  {lesson.explanationMd.split('\n\n').map((para, idx) =>
                    para.startsWith('## ') ? (
                      <h4 key={idx}>{para.replace(/^##\s+/, '')}</h4>
                    ) : (
                      <p key={idx}>{para.replace(/\*\*/g, '')}</p>
                    ),
                  )}
                </div>
              </div>

              {activeDiagram && (
                <div className="edu-section">
                  <div className="edu-section-head">
                    <h3>Diagramas interativos ({lesson.diagrams.length})</h3>
                    <div className="row wrap">
                      {lesson.diagrams.map((d, idx) => (
                        <button
                          key={idx}
                          type="button"
                          className={idx === activeDiagramIdx ? 'control accent compact' : 'control subtle compact'}
                          onClick={() => setActiveDiagramIdx(idx)}
                        >
                          Diagrama {idx + 1}
                        </button>
                      ))}
                      <button
                        type="button"
                        className="control subtle compact"
                        onClick={() => setDiagramFlipped((v) => !v)}
                      >
                        <ArrowDownUp size={13} /> Inverter
                      </button>
                      {onOpenFenInAnalysis && (
                        <button
                          type="button"
                          className="control subtle compact"
                          onClick={() => onOpenFenInAnalysis(activeDiagram.fen)}
                        >
                          <ExternalLink size={13} /> Analisar no estúdio
                        </button>
                      )}
                    </div>
                  </div>
                  <div className="edu-diagram-box">
                    <div className="edu-mini-board">
                      <Board
                        position={diagramChess}
                        flipped={diagramFlipped}
                        editable={false}
                        engineArrow={diagramArrow}
                        onMove={() => {}}
                      />
                    </div>
                    <div className="edu-diagram-caption">
                      <strong>{activeDiagram.title}</strong>
                      <p>{activeDiagram.caption}</p>
                      <code className="edu-fen-code">{activeDiagram.fen}</code>
                    </div>
                  </div>
                </div>
              )}

              {lesson.variantTree.length > 0 && (
                <div className="edu-section">
                  <h3>Árvore de variantes comentada</h3>
                  <div className="edu-variant-list">
                    {lesson.variantTree.map((node, idx) => (
                      <div key={idx} className="edu-variant-card">
                        <div className="row wrap">
                          <strong>{node.label}</strong>
                          <span className="edu-pill">{node.moveSan}</span>
                          {onOpenFenInAnalysis && (
                            <button
                              type="button"
                              className="control subtle compact"
                              onClick={() => onOpenFenInAnalysis(node.fen)}
                            >
                              Abrir posição
                            </button>
                          )}
                        </div>
                        <p className="muted">{node.note}</p>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {lesson.examples.length > 0 && (
                <div className="edu-section">
                  <h3>Partidas e exemplos PGN</h3>
                  {lesson.examples.map((ex, idx) => (
                    <div key={idx} className="edu-example-card">
                      <div className="row wrap">
                        <strong>{ex.title}</strong>
                        {onOpenPgnInAnalysis && (
                          <button
                            type="button"
                            className="control subtle compact"
                            onClick={() => onOpenPgnInAnalysis(ex.pgn)}
                          >
                            <Play size={13} /> Estudar PGN na Análise
                          </button>
                        )}
                      </div>
                      <code className="edu-pgn-code">{ex.pgn}</code>
                      <p>{ex.commentary}</p>
                      {ex.sourceNote && <small className="muted">Procedência: {ex.sourceNote}</small>}
                    </div>
                  ))}
                </div>
              )}

              <div className="edu-section">
                <h3>Anotações pessoais da lição</h3>
                <textarea
                  className="edu-notes-input"
                  rows={3}
                  value={notesDraft}
                  onChange={(e) => {
                    setNotesDraft(e.target.value)
                    setNotesSavedNotice('')
                  }}
                  placeholder="Registre observações, planos ou erros recorrentes relacionados a esta lição…"
                />
                <div className="row wrap">
                  <button type="button" className="control subtle" disabled={lessonBusy} onClick={handleSaveNotes}>
                    <Save size={14} /> Salvar anotações
                  </button>
                  {notesSavedNotice && <span className="muted">{notesSavedNotice}</span>}
                </div>
              </div>

              {lesson.references.length > 0 && (
                <div className="edu-section">
                  <h3>Referências bibliográficas e procedência</h3>
                  <ul className="edu-ref-list">
                    {lesson.references.map((ref, idx) => (
                      <li key={idx}>
                        <strong>{ref.title}</strong> — {ref.author}
                        {ref.year ? ` (${ref.year})` : ''}
                        {ref.note ? ` · ${ref.note}` : ''}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
          </article>

          <aside className="edu-practice-column">
            <section className="panel edu-mastery-panel" aria-label="Critérios de domínio pedagógico">
              <header className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol">
                    <GraduationCap size={18} />
                  </span>
                  <div>
                    <h2>Domínio real (4 pilares)</h2>
                    <p>Ler a lição não concede domínio automático</p>
                  </div>
                </div>
              </header>
              <div className="panel-body edu-mastery-grid">
                <div className="edu-pillar">
                  <span>1. Exercícios práticos (≥ 80%)</span>
                  <strong>{progress.exerciseAccuracyPct}%</strong>
                  <small>
                    {progress.exercisesPassed}/{progress.exercisesAttempted} corretos
                  </small>
                </div>
                <div className="edu-pillar">
                  <span>2. Independência de dicas (≥ 75%)</span>
                  <strong>{progress.hintIndependencePct}%</strong>
                  <small>{progress.exercisesNoHintPassed} sem dica</small>
                </div>
                <div className="edu-pillar">
                  <span>3. Posição inédita / Prova (≥ 75%)</span>
                  <strong>{progress.unseenAccuracyPct}%</strong>
                  <small>
                    {progress.unseenPassed}/{progress.unseenAttempted} inéditas
                  </small>
                </div>
                <div className="edu-pillar">
                  <span>4. Retenção FSRS-5 (≥ 2 revisões)</span>
                  <strong>{progress.retentionScorePct}%</strong>
                  <small>
                    {progress.srsReps} rev. · est. {progress.srsStability}d
                  </small>
                </div>

                {progress.blockingCriteria.length > 0 ? (
                  <div className="edu-blocking-box">
                    <strong>Critérios pendentes para domínio:</strong>
                    <ul>
                      {progress.blockingCriteria.map((c, idx) => (
                        <li key={idx}>{c}</li>
                      ))}
                    </ul>
                  </div>
                ) : (
                  <p className="feedback" role="status">
                    Domínio completo comprovado nos 4 pilares pedagógicos!
                  </p>
                )}
              </div>
            </section>

            {activeActivity && (
              <section className="panel edu-activity-panel" aria-label="Atividades avaliativas">
                <header className="panel-heading">
                  <div className="panel-title">
                    <span className="panel-symbol">
                      <Sparkles size={18} />
                    </span>
                    <div>
                      <h2>Atividades da lição ({lesson.activities.length})</h2>
                      <p>{EDU_ACTIVITY_KIND_LABELS[activeActivity.kind] ?? activeActivity.kind}</p>
                    </div>
                  </div>
                </header>

                <div className="panel-body edu-body-stack">
                  <div className="row wrap">
                    {lesson.activities.map((act, idx) => (
                      <button
                        key={act.activityId}
                        type="button"
                        className={idx === activeActivityIdx ? 'control accent compact' : 'control subtle compact'}
                        onClick={() => selectActivity(idx)}
                      >
                        {act.isUnseen ? 'Prova inédita' : `Atividade ${idx + 1}`}
                      </button>
                    ))}
                  </div>

                  <div className="edu-activity-head">
                    <h3>{activeActivity.title}</h3>
                    <div className="row wrap">
                      <span className="edu-pill">{EDU_ACTIVITY_KIND_LABELS[activeActivity.kind]}</span>
                      {activeActivity.isUnseen && <span className="edu-pill retention">Posição inédita</span>}
                      {!activeActivity.allowHint && <span className="edu-pill">Sem dicas</span>}
                    </div>
                    <p>{activeActivity.prompt}</p>
                  </div>

                  {activeActivity.fen && (
                    <div className="edu-activity-board-wrap">
                      <div className="edu-mini-board">
                        <Board
                          position={activityBoard}
                          flipped={false}
                          editable={activeActivity.expectedMovesUci.length > 0 && !lessonBusy}
                          onMove={handleActivityBoardMove}
                        />
                      </div>
                      {activeActivity.expectedMovesUci.length > 0 && (
                        <div className="row wrap">
                          <span className="muted">Execute o lance diretamente no tabuleiro acima.</span>
                          <button
                            type="button"
                            className="control subtle compact"
                            onClick={() => {
                              setActivityBoard(safeChessFromFen(activeActivity.fen))
                              setPlayedSequence([])
                              setActivityFeedback(null)
                            }}
                          >
                            <RefreshCw size={13} /> Reiniciar posição
                          </button>
                        </div>
                      )}
                    </div>
                  )}

                  {activeActivity.options.length > 0 && (
                    <div className="edu-options-list" role="radiogroup" aria-label="Alternativas da atividade">
                      {activeActivity.options.map((opt) => (
                        <label
                          key={opt.id}
                          className={
                            selectedOption === opt.id ? 'edu-option-card selected' : 'edu-option-card'
                          }
                        >
                          <input
                            type="radio"
                            name={`edu-opt-${activeActivity.activityId}`}
                            value={opt.id}
                            checked={selectedOption === opt.id}
                            onChange={() => setSelectedOption(opt.id)}
                          />
                          <span>{opt.label}</span>
                        </label>
                      ))}
                      <div className="row wrap">
                        <button
                          type="button"
                          className="control accent"
                          disabled={lessonBusy || !selectedOption}
                          onClick={() =>
                            void submitAttempt({
                              selectedOptionId: selectedOption,
                              isSpacedReview: progress.masteryStatus === 'needs_retention',
                            })
                          }
                        >
                          Confirmar resposta
                        </button>
                        {progress.srsReps >= 1 && (
                          <button
                            type="button"
                            className="control subtle"
                            disabled={lessonBusy || !selectedOption}
                            onClick={() =>
                              void submitAttempt({
                                selectedOptionId: selectedOption,
                                isSpacedReview: true,
                              })
                            }
                          >
                            Confirmar revisão FSRS-5
                          </button>
                        )}
                      </div>
                    </div>
                  )}

                  {activeActivity.allowHint && activeActivity.hint && (
                    <div className="edu-hint-row">
                      {!hintShown ? (
                        <button
                          type="button"
                          className="control subtle compact"
                          onClick={() => setHintShown(true)}
                        >
                          <HelpCircle size={14} /> Mostrar dica (impacta independência de dicas)
                        </button>
                      ) : (
                        <p className="edu-hint-box">
                          <strong>Dica:</strong> {activeActivity.hint}
                        </p>
                      )}
                    </div>
                  )}

                  {activityFeedback && (
                    <div
                      className={activityFeedback.passed ? 'feedback' : 'feedback error'}
                      role={activityFeedback.passed ? 'status' : 'alert'}
                    >
                      <strong>{activityFeedback.text}</strong>
                      <p>{activityFeedback.explanation}</p>
                    </div>
                  )}
                </div>
              </section>
            )}
          </aside>
        </div>
      </section>
    )
  }

  return (
    <section className="edu-hub" aria-label={`Currículo de ${EDU_DOMAIN_LABELS[domain]}`}>
      <div className="edu-hub-header">
        <div className="row wrap">
          {LEVEL_FILTERS.map((lv) => (
            <button
              key={lv}
              type="button"
              className={levelFilter === lv ? 'control accent compact' : 'control subtle compact'}
              onClick={() => setLevelFilter(lv)}
            >
              {EDU_LEVEL_LABELS[lv]}
              {recommendedLevel && lv === recommendedLevel ? ' ★' : ''}
            </button>
          ))}
        </div>
        <div className="row wrap">
          {recommendedLevel && (
            <span className="edu-pill verified">
              Recomendado no diagnóstico: {EDU_LEVEL_LABELS[(recommendedLevel as EduLevel) || 'basic'] ?? recommendedLevel}
            </span>
          )}
          {onOpenLibrary && (
            <button type="button" className="control subtle compact" onClick={onOpenLibrary}>
              <BookMarked size={14} /> Pacotes & Diagnóstico
            </button>
          )}
        </div>
      </div>

      {!desktopAvailable && (
        <p className="edu-preview-note">
          Prévia interativa no navegador: todos os 4 níveis e a regra estrita de domínio estão visíveis; a persistência SQLite v12 completa opera no aplicativo Windows/Android.
        </p>
      )}

      {error && (
        <p className="feedback error" role="alert">
          {error}
        </p>
      )}

      {loading ? (
        <p className="muted">Carregando cursos de {EDU_DOMAIN_LABELS[domain]}…</p>
      ) : courses.length === 0 ? (
        <div className="panel">
          <div className="panel-body edu-empty">
            <AlertCircle size={18} />
            <div>
              <strong>Nenhum curso instalado para este filtro de nível.</strong>
              <p className="muted">
                Pacotes de nível Especialista podem ser instalados sob demanda na aba Biblioteca.
              </p>
              {onOpenLibrary && (
                <button type="button" className="control accent compact" onClick={onOpenLibrary}>
                  Abrir Biblioteca de pacotes
                </button>
              )}
            </div>
          </div>
        </div>
      ) : (
        <div className="edu-course-grid">
          {courses.map((course) => (
            <article key={course.courseId} className="panel edu-course-card">
              <header className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol">
                    <Layers size={18} />
                  </span>
                  <div>
                    <div className="row wrap">
                      <span className="edu-pill">{course.levelLabel}</span>
                      {course.prerequisites.length > 0 && !course.prerequisitesMet && (
                        <span className="edu-pill">Pré-requisito sugerido · acesso livre</span>
                      )}
                    </div>
                    <h3>{course.title}</h3>
                  </div>
                </div>
                <div className="edu-course-stat">
                  <strong>{Math.round(course.avgMasteryScore)}%</strong>
                  <small>
                    {course.masteredLessons}/{course.totalLessons} dominadas
                  </small>
                </div>
              </header>

              <div className="panel-body edu-body-stack">
                <p className="muted">{course.summary}</p>
                {course.objectives.length > 0 && (
                  <ul className="edu-bullet-list compact">
                    {course.objectives.slice(0, 2).map((obj, idx) => (
                      <li key={idx}>{obj}</li>
                    ))}
                  </ul>
                )}
                <div className="edu-lesson-list">
                  {course.lessons.map((lesson) => (
                    <button
                      key={lesson.lessonId}
                      type="button"
                      className="edu-lesson-row"
                      onClick={() => void openLesson(lesson.lessonId, lesson.title, lesson.level)}
                    >
                      <div className="edu-lesson-row-main">
                        <strong>{lesson.title}</strong>
                        <small className="muted">
                          {lesson.moduleTitle} · {lesson.chapterTitle} · ~{lesson.estimatedMinutes} min ·{' '}
                          {lesson.activitiesCount} atividades ({lesson.unseenActivitiesCount} inédita)
                        </small>
                      </div>
                      <span className={statusTone(lesson.masteryStatus)}>
                        {MASTERY_STATUS_LABELS[lesson.masteryStatus] ?? lesson.masteryStatus}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            </article>
          ))}
        </div>
      )}
    </section>
  )
}
