import { Chess, type Square } from 'chess.js'
import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  canonicalPosKeyFromFen,
  checkOpeningTranspositionWithChessJs,
  validateOpeningFenWithChessJs,
  validateOpeningPgnWithChessJs,
} from '../domain/openingValidation'
import {
  previewEditorialItems,
  previewOpeningAcademyOverview,
  previewOpeningCourseDetail,
} from '../domain/openingAcademyPreview'
import type { Promotion } from '../domain/chess'
import {
  describeError,
  desktop,
  desktopAvailable,
  type OpeningAcademyOverview,
  type OpeningCourseDetail,
  type OpeningEditorialItem,
  type OpeningInteractiveExercise,
  type OpeningPracticePrompt,
  type RepertoireComparisonReport,
  type RepertoireSummary,
  type SubmitOpeningPracticeMoveResult,
} from '../infrastructure/desktop'
import { Board } from './Board'

type AcademyWorkspace = 'catalog' | 'practice' | 'repertoires' | 'editorial'
type GroupFilter = 'all' | 'open' | 'semi_open' | 'closed' | 'indian' | 'flank'
type PracticePolicy = 'observed_frequency' | 'repertoire_coverage' | 'pedagogical_objective'

type Props = {
  active: boolean
  revision: number
  onOpenFenInAnalysis: (fen: string) => void
  onOpenGameReview: (gameId: number, ply?: number) => void
}

const GROUP_FILTERS: Array<{ id: GroupFilter; label: string }> = [
  { id: 'all', label: 'Todas (37)' },
  { id: 'open', label: 'Abertas (8)' },
  { id: 'semi_open', label: 'Semiabertas (7)' },
  { id: 'closed', label: 'Fechadas (9)' },
  { id: 'indian', label: 'Índias e 1.d4 (8)' },
  { id: 'flank', label: 'Flanco (5)' },
]

const MODALITY_LABELS: Record<string, string> = {
  all: 'Todas as modalidades',
  blitz: 'Blitz',
  rapid: 'Rápidas',
  classical: 'Pensadas / Clássicas',
}

const STATUS_LABELS: Record<string, string> = {
  not_started: 'Não iniciado',
  studying: 'Em estudo',
  practicing: 'Em prática',
  needs_retention: 'Revisão FSRS-5 pendente',
  mastered: 'Dominado',
}

const EDITORIAL_STATUS_LABELS: Record<string, string> = {
  draft: 'Rascunho',
  auto_validated: 'Validado automaticamente',
  under_review: 'Em revisão pedagógica',
  published: 'Publicado',
  rejected: 'Rejeitado',
}

function safeChess(fen: string): Chess {
  try {
    return new Chess(fen)
  } catch {
    return new Chess()
  }
}

export function OpeningAcademyView({ active, revision, onOpenFenInAnalysis, onOpenGameReview }: Props) {
  const [workspace, setWorkspace] = useState<AcademyWorkspace>('catalog')
  const [overview, setOverview] = useState<OpeningAcademyOverview | null>(null)
  const [loadingOverview, setLoadingOverview] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [statusMsg, setStatusMsg] = useState<string | null>(null)

  // Catálogo & Curso
  const [groupFilter, setGroupFilter] = useState<GroupFilter>('all')
  const [searchQuery, setSearchQuery] = useState('')
  const [selectedSlug, setSelectedSlug] = useState<string | null>(null)
  const [courseDetail, setCourseDetail] = useState<OpeningCourseDetail | null>(null)
  const [loadingDetail, setLoadingDetail] = useState(false)
  const [activeBoardFen, setActiveBoardFen] = useState<string>(new Chess().fen())
  const [activeBoardLabel, setActiveBoardLabel] = useState<string>('Posição inicial')
  const [activePgnForCheck, setActivePgnForCheck] = useState<string>('')
  const [boardFlipped, setBoardFlipped] = useState(false)
  const [selectedLevelTab, setSelectedLevelTab] = useState<string>('basic')
  const [courseNotesDraft, setCourseNotesDraft] = useState<string>('')

  // Exercício interativo dentro do curso
  const [activeExerciseIdx, setActiveExerciseIdx] = useState(0)
  const [showExerciseHint, setShowExerciseHint] = useState(false)
  const [exerciseResult, setExerciseResult] = useState<SubmitOpeningPracticeMoveResult | null>(null)

  // Prática Adaptativa (3 políticas)
  const [practiceSlug, setPracticeSlug] = useState<string>('italian')
  const [practiceRepertoireId, setPracticeRepertoireId] = useState<number | null>(null)
  const [practicePolicy, setPracticePolicy] = useState<PracticePolicy>('pedagogical_objective')
  const [practicePrompt, setPracticePrompt] = useState<OpeningPracticePrompt | null>(null)
  const [practiceHintShown, setPracticeHintShown] = useState(false)
  const [practiceFeedback, setPracticeFeedback] = useState<SubmitOpeningPracticeMoveResult | null>(null)
  const [practiceLoading, setPracticeLoading] = useState(false)

  // Repertórios por modalidade & Lacunas reais
  const [repertoires, setRepertoires] = useState<RepertoireSummary[]>([])
  const [newRepName, setNewRepName] = useState('')
  const [newRepColor, setNewRepColor] = useState<'white' | 'black'>('white')
  const [newRepModality, setNewRepModality] = useState<'all' | 'blitz' | 'rapid' | 'classical'>('classical')
  const [newRepDesc, setNewRepDesc] = useState('')
  const [selectedRepId, setSelectedRepId] = useState<number | null>(null)
  const [generateSrsOnCompare, setGenerateSrsOnCompare] = useState(true)
  const [comparisonReport, setComparisonReport] = useState<RepertoireComparisonReport | null>(null)
  const [comparingRep, setComparingRep] = useState(false)

  // Pipeline Editorial
  const [editorialItems, setEditorialItems] = useState<OpeningEditorialItem[]>([])
  const [edSlug, setEdSlug] = useState('sicilian')
  const [edKind, setEdKind] = useState<'lesson' | 'model_game' | 'exercise' | 'variant_note'>('lesson')
  const [edLevel, setEdLevel] = useState<'basic' | 'intermediate' | 'advanced' | 'competitive'>('intermediate')
  const [edTitle, setEdTitle] = useState('')
  const [edPgn, setEdPgn] = useState('1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6')
  const [edFen, setEdFen] = useState('')
  const [edContent, setEdContent] = useState('')
  const [reviewerNoteDraft, setReviewerNoteDraft] = useState('Revisão pedagógica aprovada.')
  const [busyEditorialId, setBusyEditorialId] = useState<number | null>(null)

  const loadOverview = useCallback(async () => {
    setLoadingOverview(true)
    setError(null)
    try {
      if (!desktopAvailable) {
        setOverview(previewOpeningAcademyOverview())
        setRepertoires([])
        setEditorialItems(previewEditorialItems())
        return
      }
      const [ov, reps, eds] = await Promise.all([
        desktop.getOpeningAcademyOverview(),
        desktop.listRepertoires(),
        desktop.listOpeningEditorialItems(null),
      ])
      setOverview(ov)
      setRepertoires(reps)
      setEditorialItems(eds)
      if (reps.length > 0 && selectedRepId === null) {
        setSelectedRepId(reps[0].id)
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoadingOverview(false)
    }
  }, [selectedRepId])

  useEffect(() => {
    if (active) {
      void loadOverview()
    }
  }, [active, revision, loadOverview])

  const openCourse = useCallback(async (slug: string) => {
    setSelectedSlug(slug)
    setLoadingDetail(true)
    setError(null)
    setExerciseResult(null)
    setShowExerciseHint(false)
    setActiveExerciseIdx(0)
    try {
      const detail = desktopAvailable
        ? await desktop.getOpeningCourseDetail(slug)
        : previewOpeningCourseDetail(slug)
      setCourseDetail(detail)
      setActiveBoardFen(detail.resultingFen)
      setActiveBoardLabel(`${detail.name} (${detail.ecoRange}) · ${detail.initialPgn}`)
      setActivePgnForCheck(detail.initialPgn)
      setCourseNotesDraft(detail.progress.userNotes)
      setSelectedLevelTab('basic')
      setWorkspace('catalog')
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoadingDetail(false)
    }
  }, [])

  const filteredCourses = useMemo(() => {
    if (!overview) return []
    const q = searchQuery.trim().toLowerCase()
    return overview.courses.filter((c) => {
      if (groupFilter !== 'all' && c.group !== groupFilter) return false
      if (!q) return true
      return (
        c.name.toLowerCase().includes(q) ||
        c.ecoRange.toLowerCase().includes(q) ||
        c.initialPgn.toLowerCase().includes(q) ||
        c.subvariantNames.some((s) => s.toLowerCase().includes(q))
      )
    })
  }, [overview, groupFilter, searchQuery])

  // Validação independente em tempo real via chess.js para a linha selecionada no tabuleiro
  const activeChessJsCheck = useMemo(() => {
    if (!activePgnForCheck.trim()) return null
    return validateOpeningPgnWithChessJs(activePgnForCheck)
  }, [activePgnForCheck])

  // Validação independente em tempo real via chess.js para o formulário editorial
  const editorialChessJsCheck = useMemo(() => {
    const pgnCheck = edPgn.trim() ? validateOpeningPgnWithChessJs(edPgn) : null
    const fenCheck = edFen.trim() ? validateOpeningFenWithChessJs(edFen) : null
    return { pgnCheck, fenCheck }
  }, [edPgn, edFen])

  const activeCourseExercise: OpeningInteractiveExercise | null = useMemo(() => {
    if (!courseDetail || courseDetail.exercises.length === 0) return null
    return courseDetail.exercises[activeExerciseIdx % courseDetail.exercises.length] ?? null
  }, [courseDetail, activeExerciseIdx])

  const handleMarkLevelStudied = async (level: string) => {
    if (!courseDetail) return
    setError(null)
    try {
      if (desktopAvailable) {
        const updated = await desktop.markOpeningLevelStudied(courseDetail.slug, level)
        setCourseDetail({ ...courseDetail, progress: updated })
        setStatusMsg(`Nível '${level}' registrado como estudado em ${courseDetail.name}.`)
        void loadOverview()
      } else {
        const nextLevels = courseDetail.progress.studiedLevels.includes(level)
          ? courseDetail.progress.studiedLevels
          : [...courseDetail.progress.studiedLevels, level]
        setCourseDetail({
          ...courseDetail,
          progress: { ...courseDetail.progress, studiedLevels: nextLevels, masteryStatus: 'studying' },
        })
        setStatusMsg(`Nível '${level}' marcado (prévia local).`)
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleSaveNotes = async () => {
    if (!courseDetail) return
    setError(null)
    try {
      if (desktopAvailable) {
        const updated = await desktop.saveOpeningCourseNotes(courseDetail.slug, courseNotesDraft)
        setCourseDetail({ ...courseDetail, progress: updated })
      }
      setStatusMsg('Anotações pessoais da abertura salvas.')
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleCourseExerciseMove = async (from: Square, to: Square, promotion?: Promotion) => {
    if (!courseDetail || !activeCourseExercise) return
    const uci = `${from}${to}${promotion ?? ''}`
    setError(null)
    try {
      if (desktopAvailable) {
        const res = await desktop.submitOpeningPracticeMove({
          openingSlug: courseDetail.slug,
          posKey: canonicalPosKeyFromFen(activeCourseExercise.fen),
          fen: activeCourseExercise.fen,
          expectedMoveUci: activeCourseExercise.expectedMoveUci,
          expectedMoveSan: activeCourseExercise.expectedMoveSan,
          equivalentMovesUci: activeCourseExercise.equivalentMovesUci,
          playedMoveUci: uci,
          lineLabel: activeCourseExercise.title,
          policy: 'pedagogical_objective',
          usedHint: showExerciseHint,
          isMasteryExam: activeCourseExercise.isMasteryExam,
        })
        setExerciseResult(res)
        setCourseDetail({ ...courseDetail, progress: res.progress })
      } else {
        const passed = uci === activeCourseExercise.expectedMoveUci
        setExerciseResult({
          passed,
          usedEquivalentAlt: false,
          playedMoveSan: passed ? activeCourseExercise.expectedMoveSan : uci,
          feedback: passed
            ? `Correto! ${activeCourseExercise.expectedMoveSan} confirmado.`
            : `Esperado: ${activeCourseExercise.expectedMoveSan}. Tente novamente.`,
          srsState: passed ? 'review' : 'learning',
          srsStability: passed ? 3.2 : 0.4,
          srsScheduledDays: passed ? 3 : 0.01,
          progress: courseDetail.progress,
        })
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleFetchPracticePrompt = async () => {
    setPracticeLoading(true)
    setPracticeFeedback(null)
    setPracticeHintShown(false)
    setError(null)
    try {
      if (desktopAvailable) {
        const prompt = await desktop.nextOpeningPracticePrompt({
          openingSlug: practiceSlug,
          repertoireId: practiceRepertoireId,
          policy: practicePolicy,
        })
        setPracticePrompt(prompt)
      } else {
        const detail = previewOpeningCourseDetail(practiceSlug)
        const ex = detail.exercises[0]
        setPracticePrompt({
          openingSlug: detail.slug,
          openingName: detail.name,
          policy: practicePolicy,
          policyReason: `Prévia da política '${practicePolicy}' para ${detail.name}.`,
          posKey: canonicalPosKeyFromFen(ex.fen),
          fen: ex.fen,
          playerColor: 'white',
          opponentLastMoveSan: null,
          expectedMoveUci: ex.expectedMoveUci,
          expectedMoveSan: ex.expectedMoveSan,
          equivalentMovesUci: [],
          lineLabel: ex.title,
          hint: ex.hint,
          explanation: ex.explanation,
          srsState: 'new',
          srsReps: 0,
          srsStability: 0,
        })
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setPracticeLoading(false)
    }
  }

  const handlePracticeMove = async (from: Square, to: Square, promotion?: Promotion) => {
    if (!practicePrompt) return
    const uci = `${from}${to}${promotion ?? ''}`
    setError(null)
    try {
      if (desktopAvailable) {
        const res = await desktop.submitOpeningPracticeMove({
          openingSlug: practicePrompt.openingSlug,
          repertoireId: practiceRepertoireId,
          posKey: practicePrompt.posKey,
          fen: practicePrompt.fen,
          expectedMoveUci: practicePrompt.expectedMoveUci,
          expectedMoveSan: practicePrompt.expectedMoveSan,
          equivalentMovesUci: practicePrompt.equivalentMovesUci,
          playedMoveUci: uci,
          lineLabel: practicePrompt.lineLabel,
          policy: practicePrompt.policy,
          usedHint: practiceHintShown,
          isMasteryExam: false,
        })
        setPracticeFeedback(res)
        void loadOverview()
      } else {
        const passed = uci === practicePrompt.expectedMoveUci
        setPracticeFeedback({
          passed,
          usedEquivalentAlt: false,
          playedMoveSan: passed ? practicePrompt.expectedMoveSan : uci,
          feedback: passed
            ? `Correto! ${practicePrompt.expectedMoveSan} registrado no FSRS-5.`
            : `Lance esperado: ${practicePrompt.expectedMoveSan}.`,
          srsState: passed ? 'review' : 'learning',
          srsStability: passed ? 3.2 : 0.4,
          srsScheduledDays: passed ? 3 : 0.01,
          progress: previewOpeningCourseDetail(practicePrompt.openingSlug).progress,
        })
      }
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleCreateRepertoire = async () => {
    if (!newRepName.trim()) {
      setError('Informe o nome do repertório.')
      return
    }
    setError(null)
    try {
      if (!desktopAvailable) {
        setStatusMsg('Criação de repertórios requer o aplicativo nativo ChessForge (Windows/Android).')
        return
      }
      const created = await desktop.saveRepertoire({
        name: newRepName.trim(),
        color: newRepColor,
        modalityScope: newRepModality,
        description: newRepDesc.trim(),
      })
      setNewRepName('')
      setNewRepDesc('')
      setSelectedRepId(created.id)
      setStatusMsg(
        `Repertório '${created.name}' (${created.color === 'white' ? 'Brancas' : 'Pretas'} · ${MODALITY_LABELS[created.modalityScope ?? 'all']}) criado.`,
      )
      await loadOverview()
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleCompareRepertoire = async () => {
    if (selectedRepId === null) {
      setError('Selecione um repertório para comparar com suas partidas reais.')
      return
    }
    setComparingRep(true)
    setError(null)
    try {
      if (!desktopAvailable) {
        setStatusMsg('Comparação com SQLite local disponível no aplicativo desktop/Android.')
        return
      }
      const report = await desktop.analyzeRepertoireVsRealGames(selectedRepId, generateSrsOnCompare)
      setComparisonReport(report)
      if (report.generatedSrsCards > 0) {
        setStatusMsg(
          `Comparação concluída: ${report.generatedSrsCards} exercício(s) FSRS-5 criado(s) para desvios do repertório.`,
        )
        void loadOverview()
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setComparingRep(false)
    }
  }

  const handleCreateEditorial = async () => {
    if (!edTitle.trim() || edContent.trim().length < 12) {
      setError('Informe título e explicação pedagógica original em pt-BR (mín. 12 caracteres).')
      return
    }
    setError(null)
    try {
      if (!desktopAvailable) {
        const fake: OpeningEditorialItem = {
          id: Date.now(),
          openingSlug: edSlug,
          itemKind: edKind,
          title: edTitle.trim(),
          level: edLevel,
          pgn: edPgn.trim(),
          fen: edFen.trim(),
          contentMd: edContent.trim(),
          status: 'draft',
          validationNotes: 'Rascunho criado em modo prévia.',
          stockfishChecked: false,
          stockfishEvalNote: '',
          reviewerNote: '',
          theoryReviewedOn: '2026-12-02',
          createdAtMs: Date.now(),
          updatedAtMs: Date.now(),
        }
        setEditorialItems((prev) => [fake, ...prev])
        setEdTitle('')
        setEdContent('')
        setStatusMsg('Rascunho editorial criado (modo prévia).')
        return
      }
      const created = await desktop.createOpeningEditorialItem({
        openingSlug: edSlug,
        itemKind: edKind,
        title: edTitle.trim(),
        level: edLevel,
        pgn: edPgn.trim(),
        fen: edFen.trim(),
        contentMd: edContent.trim(),
      })
      setEditorialItems((prev) => [created, ...prev])
      setEdTitle('')
      setEdContent('')
      setStatusMsg(`Rascunho #${created.id} criado. Execute a validação automática antes de revisar e publicar.`)
      void loadOverview()
    } catch (err) {
      setError(describeError(err))
    }
  }

  const handleAutoValidateEditorial = async (id: number) => {
    setBusyEditorialId(id)
    setError(null)
    try {
      if (!desktopAvailable) return
      const updated = await desktop.autoValidateOpeningEditorialItem(id)
      setEditorialItems((prev) => prev.map((it) => (it.id === id ? updated : it)))
      setStatusMsg(`Item #${id}: ${updated.validationNotes}`)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusyEditorialId(null)
    }
  }

  const handleStockfishEditorial = async (id: number) => {
    setBusyEditorialId(id)
    setError(null)
    try {
      if (!desktopAvailable) return
      const updated = await desktop.checkOpeningEditorialItemWithStockfish(id)
      setEditorialItems((prev) => prev.map((it) => (it.id === id ? updated : it)))
      setStatusMsg(`Checagem Stockfish concluída no item #${id}: ${updated.stockfishEvalNote}`)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusyEditorialId(null)
    }
  }

  const handleTransitionEditorial = async (id: number, nextStatus: string) => {
    setBusyEditorialId(id)
    setError(null)
    try {
      if (!desktopAvailable) return
      const updated = await desktop.transitionOpeningEditorialStatus(id, nextStatus, reviewerNoteDraft)
      setEditorialItems((prev) => prev.map((it) => (it.id === id ? updated : it)))
      setStatusMsg(`Item #${id} movido para '${EDITORIAL_STATUS_LABELS[updated.status] ?? updated.status}'.`)
      void loadOverview()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusyEditorialId(null)
    }
  }

  return (
    <section className="opening-academy" aria-label="ChessForge Opening Academy">
      {/* Cabeçalho com proveniência Lichess CC0-1.0 e indicadores */}
      <div className="panel oa-hero">
        <div className="oa-hero-top">
          <div>
            <p className="eyebrow">Academia Profissional de Aberturas · Windows &amp; Android</p>
            <h2>ChessForge Opening Academy</h2>
            <p className="muted">
              {overview
                ? `${overview.totalFamilies} famílias obrigatórias · ${overview.totalSubvariants} variantes estruturadas · Base aberta lichess-org/chess-openings (${overview.lichessBookEntries} linhas ECO, licença ${overview.lichessBookLicense}, commit ${overview.lichessBookCommit.slice(0, 7)}).`
                : 'Carregando catálogo completo de aberturas...'}
            </p>
          </div>
          <div className="oa-kpi-strip">
            <div className="oa-kpi">
              <strong>{overview?.totalFamilies ?? 37}</strong>
              <span>Famílias</span>
            </div>
            <div className="oa-kpi">
              <strong>{overview?.totalSubvariants ?? 0}</strong>
              <span>Variantes</span>
            </div>
            <div className="oa-kpi">
              <strong>{overview?.dueLineReviewsCount ?? 0}</strong>
              <span>Revisões FSRS-5</span>
            </div>
            <div className="oa-kpi">
              <strong>{overview?.editorialPublishedCount ?? 0}</strong>
              <span>Publicados</span>
            </div>
          </div>
        </div>

        <div className="edu-subtabs oa-mode-tabs" role="tablist" aria-label="Áreas da Opening Academy">
          <button
            type="button"
            role="tab"
            aria-selected={workspace === 'catalog'}
            className={workspace === 'catalog' ? 'control accent' : 'control subtle'}
            onClick={() => setWorkspace('catalog')}
          >
            Catálogo &amp; Cursos (37 Famílias)
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={workspace === 'practice'}
            className={workspace === 'practice' ? 'control accent' : 'control subtle'}
            onClick={() => setWorkspace('practice')}
          >
            Prática Adaptativa (FSRS-5)
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={workspace === 'repertoires'}
            className={workspace === 'repertoires' ? 'control accent' : 'control subtle'}
            onClick={() => setWorkspace('repertoires')}
          >
            Repertórios por Modalidade &amp; Lacunas
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={workspace === 'editorial'}
            className={workspace === 'editorial' ? 'control accent' : 'control subtle'}
            onClick={() => setWorkspace('editorial')}
          >
            Pipeline Editorial &amp; Validação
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

      {/* ================================================================
          MODO 1: CATÁLOGO 37 FAMÍLIAS & CURSO COMPLETO
         ================================================================ */}
      {workspace === 'catalog' && (
        <div className="oa-catalog-shell">
          {!selectedSlug ? (
            <>
              <div className="panel oa-filter-bar">
                <div className="oa-group-pills" role="group" aria-label="Grupos de aberturas">
                  {GROUP_FILTERS.map((g) => (
                    <button
                      key={g.id}
                      type="button"
                      className={groupFilter === g.id ? 'control accent' : 'control subtle'}
                      onClick={() => setGroupFilter(g.id)}
                    >
                      {g.label}
                    </button>
                  ))}
                </div>
                <input
                  type="search"
                  className="oa-search-input"
                  placeholder="Buscar família, ECO ou subvariante (ex.: Najdorf, Marshall, Evans, Panov, Catalã)..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  aria-label="Buscar aberturas e subvariantes"
                />
              </div>

              {loadingOverview && !overview ? (
                <p className="muted">Carregando as 37 famílias...</p>
              ) : (
                <div className="oa-family-grid">
                  {filteredCourses.map((course) => (
                    <article key={course.slug} className="panel oa-family-card">
                      <div className="oa-card-head">
                        <span className="pill">{course.ecoRange}</span>
                        <span className="muted">{course.groupLabel}</span>
                      </div>
                      <h3>{course.name}</h3>
                      <p className="oa-pgn-chip">{course.initialPgn}</p>
                      <p className="muted oa-card-summary">{course.summary}</p>
                      <div className="oa-subvariant-tags">
                        {course.subvariantNames.slice(0, 6).map((sv) => (
                          <span key={sv} className="tag-chip">
                            {sv}
                          </span>
                        ))}
                        {course.subvariantNames.length > 6 && (
                          <span className="tag-chip">+{course.subvariantNames.length - 6} mais</span>
                        )}
                      </div>
                      <div className="oa-card-meta">
                        <span>{course.subvariantsCount} variantes · {course.exercisesCount} exercícios</span>
                        <span>Lichess CC0: {course.lichessBookEntriesCount}</span>
                      </div>
                      <div className="oa-card-footer">
                        <span className="pill subtle">
                          {STATUS_LABELS[course.masteryStatus] ?? course.masteryStatus} ({course.masteryScore.toFixed(0)}%)
                        </span>
                        <button
                          type="button"
                          className="control accent"
                          onClick={() => void openCourse(course.slug)}
                        >
                          Abrir curso
                        </button>
                      </div>
                    </article>
                  ))}
                </div>
              )}

              {overview && (
                <div className="panel oa-expansion-note">
                  <strong>Expansão contínua do currículo:</strong> {overview.curriculumExpansionNote}
                </div>
              )}
            </>
          ) : loadingDetail || !courseDetail ? (
            <div className="panel">
              <p className="muted">Carregando curso completo da abertura...</p>
            </div>
          ) : (
            <div className="oa-course-view">
              <div className="oa-course-topbar">
                <button
                  type="button"
                  className="control subtle"
                  onClick={() => {
                    setSelectedSlug(null)
                    setCourseDetail(null)
                  }}
                >
                  ← Voltar às 37 famílias
                </button>
                <div className="oa-course-actions">
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => setBoardFlipped((f) => !f)}
                  >
                    Inverter tabuleiro ({boardFlipped ? 'Pretas' : 'Brancas'})
                  </button>
                  <button
                    type="button"
                    className="control accent"
                    onClick={() => onOpenFenInAnalysis(activeBoardFen)}
                  >
                    Praticar contra engine (Análise)
                  </button>
                </div>
              </div>

              {/* Aviso de revisão teórica, metodologia e incerteza */}
              <div className="panel oa-theory-banner">
                <div className="oa-theory-meta">
                  <span className="pill">{courseDetail.ecoRange}</span>
                  <span className="pill subtle">{courseDetail.groupLabel}</span>
                  <span className="pill subtle">Revisão teórica: {courseDetail.theoryReviewedOn}</span>
                  <span className="pill subtle">Base Lichess CC0: {courseDetail.lichessBookEntriesCount} entradas</span>
                </div>
                <h3>{courseDetail.name}</h3>
                <p>{courseDetail.introAndPurpose}</p>
                <p className="muted">
                  <strong>Metodologia:</strong> {courseDetail.theoryMethodology}
                </p>
                <p className="oa-uncertainty-note">
                  <strong>Nota de atualização e incerteza teórica:</strong> {courseDetail.evaluationUncertaintyNote}
                </p>
              </div>

              {/* Tabuleiro interativo + variantes clicáveis */}
              <div className="oa-course-main-grid">
                <div className="panel oa-board-col">
                  <p className="eyebrow">Posição em estudo</p>
                  <p className="oa-board-caption">{activeBoardLabel}</p>
                  <div className="oa-board-frame">
                    <Board
                      position={safeChess(activeBoardFen)}
                      flipped={boardFlipped}
                      editable={false}
                      onMove={() => undefined}
                    />
                  </div>
                  {activeChessJsCheck && (
                    <p className={activeChessJsCheck.valid ? 'oa-check-ok' : 'oa-check-err'}>
                      {activeChessJsCheck.valid
                        ? `✓ Dupla validação confirmada (cozy-chess + chess.js): ${activeChessJsCheck.movesSan.join(' ')}`
                        : `✗ Erro chess.js: ${activeChessJsCheck.error}`}
                    </p>
                  )}

                  {/* 4 níveis progressivos */}
                  <div className="oa-levels-box">
                    <h4>Trilha em 4 Níveis Progressivos</h4>
                    <div className="oa-level-tabs">
                      {courseDetail.levelGuides.map((lg) => {
                        const studied = courseDetail.progress.studiedLevels.includes(lg.level)
                        return (
                          <button
                            key={lg.level}
                            type="button"
                            className={selectedLevelTab === lg.level ? 'control accent' : 'control subtle'}
                            onClick={() => setSelectedLevelTab(lg.level)}
                          >
                            {studied ? '✓ ' : ''}{lg.label}
                          </button>
                        )
                      })}
                    </div>
                    {courseDetail.levelGuides
                      .filter((lg) => lg.level === selectedLevelTab)
                      .map((lg) => (
                        <div key={lg.level} className="oa-level-card">
                          <p><strong>Foco ({lg.label}):</strong> {lg.focus}</p>
                          <ul>
                            {lg.keyGoals.map((goal) => (
                              <li key={goal}>{goal}</li>
                            ))}
                          </ul>
                          <button
                            type="button"
                            className="control"
                            onClick={() => void handleMarkLevelStudied(lg.level)}
                          >
                            Marcar nível {lg.label} como estudado
                          </button>
                        </div>
                      ))}
                  </div>
                </div>

                <div className="oa-content-col">
                  {/* Variantes Principais & Secundárias */}
                  <div className="panel">
                    <h4>Variantes Principais ({courseDetail.mainVariants.length})</h4>
                    <div className="oa-variant-list">
                      {courseDetail.mainVariants.map((sv) => (
                        <div key={sv.slug} className="oa-variant-row">
                          <div>
                            <strong>{sv.name}</strong> <span className="pill subtle">{sv.eco}</span>{' '}
                            <span className="pill subtle">{sv.level}</span>
                            <p className="oa-pgn-chip">{sv.pgn}</p>
                            <p className="muted">{sv.summary}</p>
                            <p className="muted"><em>Avaliação:</em> {sv.evaluationNote}</p>
                          </div>
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() => {
                              setActiveBoardFen(sv.fen)
                              setActiveBoardLabel(`${sv.name} (${sv.eco})`)
                              setActivePgnForCheck(sv.pgn)
                            }}
                          >
                            Ver no tabuleiro
                          </button>
                        </div>
                      ))}
                    </div>

                    {courseDetail.secondaryVariants.length > 0 && (
                      <>
                        <h4 className="oa-subheading">Variantes Secundárias e Antissistemas ({courseDetail.secondaryVariants.length})</h4>
                        <div className="oa-variant-list">
                          {courseDetail.secondaryVariants.map((sv) => (
                            <div key={sv.slug} className="oa-variant-row">
                              <div>
                                <strong>{sv.name}</strong> <span className="pill subtle">{sv.eco}</span>
                                <p className="oa-pgn-chip">{sv.pgn}</p>
                                <p className="muted">{sv.summary}</p>
                                <p className="muted"><em>Avaliação:</em> {sv.evaluationNote}</p>
                              </div>
                              <button
                                type="button"
                                className="control subtle"
                                onClick={() => {
                                  setActiveBoardFen(sv.fen)
                                  setActiveBoardLabel(`${sv.name} (${sv.eco})`)
                                  setActivePgnForCheck(sv.pgn)
                                }}
                              >
                                Ver no tabuleiro
                              </button>
                            </div>
                          ))}
                        </div>
                      </>
                    )}
                  </div>

                  {/* Estrutura pedagógica completa */}
                  <div className="panel oa-pedagogy-grid">
                    <div>
                      <h4>Objetivos Estratégicos</h4>
                      <ul>
                        {courseDetail.strategicObjectives.map((item) => (
                          <li key={item}>{item}</li>
                        ))}
                      </ul>
                    </div>
                    <div>
                      <h4>Estruturas de Peões</h4>
                      <ul>
                        {courseDetail.pawnStructures.map((item) => (
                          <li key={item}>{item}</li>
                        ))}
                      </ul>
                    </div>
                    <div>
                      <h4>Controle do Centro</h4>
                      <p>{courseDetail.centerControl}</p>
                    </div>
                    <div>
                      <h4>Desenvolvimento</h4>
                      <p>{courseDetail.development}</p>
                    </div>
                    <div>
                      <h4>Segurança do Rei</h4>
                      <p>{courseDetail.kingSafety}</p>
                    </div>
                    <div>
                      <h4>Posicionamento das Peças</h4>
                      <p>{courseDetail.piecePlacement}</p>
                    </div>
                    <div>
                      <h4>Planos para as Brancas</h4>
                      <ul>
                        {courseDetail.whitePlans.map((p) => (
                          <li key={p}>{p}</li>
                        ))}
                      </ul>
                    </div>
                    <div>
                      <h4>Planos para as Pretas</h4>
                      <ul>
                        {courseDetail.blackPlans.map((p) => (
                          <li key={p}>{p}</li>
                        ))}
                      </ul>
                    </div>
                  </div>

                  {/* Transposições, Motivos Táticos, Armadilhas e Erros Frequentes */}
                  <div className="panel">
                    <h4>Transposições Reconhecidas</h4>
                    {courseDetail.transpositions.map((tr) => {
                      const check = checkOpeningTranspositionWithChessJs(tr.pgnOrderA, tr.pgnOrderB)
                      return (
                        <div key={tr.fromOpening} className="oa-transposition-box">
                          <strong>{tr.fromOpening}</strong>
                          <p className="oa-pgn-chip">Ordem A: {tr.pgnOrderA}</p>
                          <p className="oa-pgn-chip">Ordem B: {tr.pgnOrderB}</p>
                          <p className="muted">{tr.note}</p>
                          <p className="oa-check-ok">
                            {check.validBoth
                              ? check.transposesToSamePosition
                                ? '✓ Transposição exata confirmada por chess.js e cozy-chess.'
                                : '✓ Ambas ordens legais confirmadas por chess.js (convergência estrutural relacionada).'
                              : `⚠ ${check.error}`}
                          </p>
                        </div>
                      )
                    })}

                    <h4 className="oa-subheading">Motivos Táticos &amp; Armadilhas com Refutações</h4>
                    <div className="oa-subvariant-tags">
                      {courseDetail.tacticalMotifs.map((m) => (
                        <span key={m} className="tag-chip">{m}</span>
                      ))}
                    </div>
                    {courseDetail.trapsAndRefutations.map((trap) => (
                      <div key={trap.title} className="oa-trap-box">
                        <strong>{trap.title}</strong>
                        <p className="oa-pgn-chip">{trap.trapPgn}</p>
                        <p><strong>Lance chave / Refutação:</strong> {trap.refutationSan} — {trap.explanation}</p>
                      </div>
                    ))}

                    <h4 className="oa-subheading">Erros Frequentes &amp; Finais Típicos</h4>
                    <div className="oa-two-col">
                      <div>
                        <strong>Erros frequentes</strong>
                        <ul>
                          {courseDetail.commonMistakes.map((m) => (
                            <li key={m}>{m}</li>
                          ))}
                        </ul>
                      </div>
                      <div>
                        <strong>Finais típicos</strong>
                        <ul>
                          {courseDetail.typicalEndgames.map((e) => (
                            <li key={e}>{e}</li>
                          ))}
                        </ul>
                      </div>
                    </div>
                  </div>

                  {/* Partidas modelo comentadas + Referências pedagógicas + Metas editoriais */}
                  <div className="panel">
                    <h4>Partidas de Referência Comentadas ({courseDetail.modelGames.length})</h4>
                    {courseDetail.modelGames.map((g) => (
                      <div key={g.title} className="oa-model-game">
                        <strong>{g.title}</strong> · <span className="muted">{g.players} ({g.year}) · {g.eco}</span>
                        <p className="oa-pgn-chip">{g.pgn}</p>
                        <p>{g.commentary}</p>
                        <p className="muted"><small>Proveniência: {g.provenance}</small></p>
                      </div>
                    ))}

                    <h4 className="oa-subheading">Referências Pedagógicas &amp; Metas Editoriais</h4>
                    <ul>
                      {courseDetail.references.map((ref) => (
                        <li key={ref.title}>
                          <strong>{ref.title}</strong> ({ref.author}) — {ref.note}
                        </li>
                      ))}
                    </ul>
                    <div className="oa-goals-box">
                      <span>
                        Lições: <strong>{courseDetail.editorialGoals.currentLessons}/{courseDetail.editorialGoals.targetLessons}</strong>
                      </span>
                      <span>
                        Partidas modelo: <strong>{courseDetail.editorialGoals.currentModelGames}/{courseDetail.editorialGoals.targetModelGames}</strong>
                      </span>
                      <span>
                        Exercícios: <strong>{courseDetail.editorialGoals.currentExercises}/{courseDetail.editorialGoals.targetExercises}</strong>
                      </span>
                    </div>
                    <p className="muted"><small>{courseDetail.editorialGoals.qualityNotice}</small></p>
                  </div>
                </div>
              </div>

              {/* Exercícios Interativos & Prova de Domínio + Anotações */}
              <div className="oa-course-bottom-grid">
                <div className="panel">
                  <div className="oa-ex-header">
                    <div>
                      <p className="eyebrow">
                        {activeCourseExercise?.isMasteryExam ? 'Prova de Domínio da Abertura' : 'Exercício Interativo'}
                      </p>
                      <h4>{activeCourseExercise?.title ?? 'Exercícios'}</h4>
                    </div>
                    <span className="pill subtle">
                      {activeExerciseIdx + 1} / {courseDetail.exercises.length}
                    </span>
                  </div>
                  {activeCourseExercise && (
                    <>
                      <p>{activeCourseExercise.prompt}</p>
                      <div className="oa-board-frame oa-board-sm">
                        <Board
                          position={safeChess(activeCourseExercise.fen)}
                          flipped={safeChess(activeCourseExercise.fen).turn() === 'b'}
                          editable={true}
                          onMove={(from, to, promo) => void handleCourseExerciseMove(from, to, promo)}
                        />
                      </div>
                      <div className="oa-ex-controls">
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => setShowExerciseHint((v) => !v)}
                        >
                          {showExerciseHint ? 'Ocultar dica' : 'Mostrar dica'}
                        </button>
                        <button
                          type="button"
                          className="control subtle"
                          onClick={() => {
                            setActiveExerciseIdx((i) => (i + 1) % courseDetail.exercises.length)
                            setExerciseResult(null)
                            setShowExerciseHint(false)
                          }}
                        >
                          Próximo exercício →
                        </button>
                      </div>
                      {showExerciseHint && <p className="banner info">Dica: {activeCourseExercise.hint}</p>}
                      {exerciseResult && (
                        <div className={exerciseResult.passed ? 'banner info' : 'banner danger'}>
                          <strong>{exerciseResult.passed ? 'Acertou!' : 'Reforço necessário'}</strong>{' '}
                          {exerciseResult.feedback}
                          <p className="muted">{activeCourseExercise.explanation}</p>
                        </div>
                      )}
                    </>
                  )}
                </div>

                <div className="panel">
                  <h4>Domínio, Retenção FSRS-5 &amp; Anotações</h4>
                  <p>
                    Status: <strong>{STATUS_LABELS[courseDetail.progress.masteryStatus] ?? courseDetail.progress.masteryStatus}</strong>{' '}
                    ({courseDetail.progress.masteryScore.toFixed(0)}%)
                  </p>
                  <p className="muted">
                    Exercícios concluídos: {courseDetail.progress.exercisesPassed}/{courseDetail.progress.exercisesAttempted} ·
                    Prova de domínio: {courseDetail.progress.masteryExamPassed ? 'Aprovada' : 'Pendente'} ·
                    FSRS-5: estado {courseDetail.progress.srsState} (estabilidade {courseDetail.progress.srsStability.toFixed(1)}d, {courseDetail.progress.srsReps} revisões)
                  </p>
                  <label className="oa-notes-label">
                    Suas anotações pessoais para {courseDetail.name}
                    <textarea
                      rows={6}
                      value={courseNotesDraft}
                      onChange={(e) => setCourseNotesDraft(e.target.value)}
                      placeholder="Registre suas escolhas de variante, novidades checadas no Stockfish e lembretes para torneios..."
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

      {/* ================================================================
          MODO 2: PRÁTICA ADAPTATIVA COM 3 POLÍTICAS + FSRS-5
         ================================================================ */}
      {workspace === 'practice' && (
        <div className="panel oa-practice-panel">
          <h3>Prática Adaptativa de Aberturas com Retenção FSRS-5</h3>
          <p className="muted">
            O treinador escolhe continuações conforme a política selecionada e agenda a retenção de cada posição via FSRS-5.
          </p>

          <div className="oa-form-row">
            <label>
              Família da Academia
              <select value={practiceSlug} onChange={(e) => setPracticeSlug(e.target.value)}>
                {(overview?.courses ?? []).map((c) => (
                  <option key={c.slug} value={c.slug}>
                    {c.name} ({c.ecoRange})
                  </option>
                ))}
              </select>
            </label>

            <label>
              Repertório pessoal (opcional)
              <select
                value={practiceRepertoireId ?? ''}
                onChange={(e) => setPracticeRepertoireId(e.target.value ? Number(e.target.value) : null)}
              >
                <option value="">Usar exercícios da família selecionada</option>
                {repertoires.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.name} ({r.color === 'white' ? 'Brancas' : 'Pretas'} · {MODALITY_LABELS[r.modalityScope ?? 'all']})
                  </option>
                ))}
              </select>
            </label>

            <label>
              Política de seleção de continuações
              <select
                value={practicePolicy}
                onChange={(e) => setPracticePolicy(e.target.value as PracticePolicy)}
              >
                <option value="observed_frequency">Frequência observada nas suas partidas</option>
                <option value="repertoire_coverage">Cobertura do repertório (menos revisadas)</option>
                <option value="pedagogical_objective">Objetivo pedagógico progressivo</option>
              </select>
            </label>

            <button
              type="button"
              className="control accent"
              disabled={practiceLoading}
              onClick={() => void handleFetchPracticePrompt()}
            >
              {practiceLoading ? 'Selecionando...' : 'Gerar posição de prática'}
            </button>
          </div>

          {practicePrompt && (
            <div className="oa-practice-stage">
              <div className="oa-board-frame oa-board-sm">
                <Board
                  position={safeChess(practicePrompt.fen)}
                  flipped={practicePrompt.playerColor === 'black'}
                  editable={true}
                  onMove={(from, to, promo) => void handlePracticeMove(from, to, promo)}
                />
              </div>
              <div className="oa-practice-info">
                <span className="pill">{practicePrompt.openingName}</span>
                <h4>{practicePrompt.lineLabel}</h4>
                <p className="muted">{practicePrompt.policyReason}</p>
                <p>
                  <strong>Retenção FSRS-5 da linha:</strong> estado <code>{practicePrompt.srsState}</code> ·{' '}
                  {practicePrompt.srsReps} revisão(ões) · estabilidade {practicePrompt.srsStability.toFixed(1)} dias
                </p>
                <div className="oa-ex-controls">
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => setPracticeHintShown((v) => !v)}
                  >
                    {practiceHintShown ? 'Ocultar dica' : 'Ver dica'}
                  </button>
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => onOpenFenInAnalysis(practicePrompt.fen)}
                  >
                    Abrir no Stockfish (Análise)
                  </button>
                  <button
                    type="button"
                    className="control"
                    onClick={() => void handleFetchPracticePrompt()}
                  >
                    Próxima posição →
                  </button>
                </div>
                {practiceHintShown && <p className="banner info">Dica: {practicePrompt.hint}</p>}
                {practiceFeedback && (
                  <div className={practiceFeedback.passed ? 'banner info' : 'banner danger'}>
                    <strong>{practiceFeedback.passed ? 'Correto!' : 'Revise esta linha'}</strong>{' '}
                    {practiceFeedback.feedback}
                    <p className="muted">{practicePrompt.explanation}</p>
                  </div>
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {/* ================================================================
          MODO 3: REPERTÓRIOS POR MODALIDADE & LACUNAS VS PARTIDAS REAIS
         ================================================================ */}
      {workspace === 'repertoires' && (
        <div className="oa-repertoires-stack">
          <div className="panel">
            <h3>Criar Repertório por Cor e Modalidade</h3>
            <p className="muted">
              Mantenha versões separadas do seu repertório para Blitz, Rápidas e Pensadas (Clássicas), preservando árvores por posição com transposições.
            </p>
            <div className="oa-form-row">
              <label>
                Nome do repertório
                <input
                  type="text"
                  value={newRepName}
                  onChange={(e) => setNewRepName(e.target.value)}
                  placeholder="Ex.: Brancas Pensadas 1.e4"
                />
              </label>
              <label>
                Cor
                <select value={newRepColor} onChange={(e) => setNewRepColor(e.target.value as 'white' | 'black')}>
                  <option value="white">Brancas</option>
                  <option value="black">Pretas</option>
                </select>
              </label>
              <label>
                Modalidade
                <select
                  value={newRepModality}
                  onChange={(e) => setNewRepModality(e.target.value as 'all' | 'blitz' | 'rapid' | 'classical')}
                >
                  <option value="all">Todas</option>
                  <option value="blitz">Blitz</option>
                  <option value="rapid">Rápidas</option>
                  <option value="classical">Pensadas / Clássicas</option>
                </select>
              </label>
              <label>
                Descrição (opcional)
                <input
                  type="text"
                  value={newRepDesc}
                  onChange={(e) => setNewRepDesc(e.target.value)}
                  placeholder="Ex.: Italiana + Ruy López sólida"
                />
              </label>
              <button type="button" className="control accent" onClick={() => void handleCreateRepertoire()}>
                Salvar repertório
              </button>
            </div>
          </div>

          <div className="panel">
            <h3>Comparar Repertório Planejado vs. Partidas Reais</h3>
            <div className="oa-form-row">
              <label>
                Repertório para auditoria
                <select
                  value={selectedRepId ?? ''}
                  onChange={(e) => setSelectedRepId(e.target.value ? Number(e.target.value) : null)}
                >
                  {repertoires.length === 0 && <option value="">Nenhum repertório cadastrado</option>}
                  {repertoires.map((r) => (
                    <option key={r.id} value={r.id}>
                      {r.name} · {r.color === 'white' ? 'Brancas' : 'Pretas'} · {MODALITY_LABELS[r.modalityScope ?? 'all']} ({r.edgeCount} lances)
                    </option>
                  ))}
                </select>
              </label>
              <label className="oa-checkbox-inline">
                <input
                  type="checkbox"
                  checked={generateSrsOnCompare}
                  onChange={(e) => setGenerateSrsOnCompare(e.target.checked)}
                />
                Gerar automaticamente exercícios FSRS-5 para desvios
              </label>
              <button
                type="button"
                className="control accent"
                disabled={comparingRep || selectedRepId === null}
                onClick={() => void handleCompareRepertoire()}
              >
                {comparingRep ? 'Analisando...' : 'Detectar lacunas e desvios'}
              </button>
            </div>

            {comparisonReport && (
              <div className="oa-comparison-results">
                <div className="oa-kpi-strip">
                  <div className="oa-kpi">
                    <strong>{comparisonReport.totalRealGamesInScope}</strong>
                    <span>Partidas reais ({MODALITY_LABELS[comparisonReport.modalityScope]})</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{comparisonReport.coveredPositionsCount}</strong>
                    <span>Posições cobertas</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{comparisonReport.gapsCount}</strong>
                    <span>Lacunas sem estudo</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{comparisonReport.deviationsCount}</strong>
                    <span>Desvios do repertório</span>
                  </div>
                  <div className="oa-kpi">
                    <strong>{comparisonReport.recurrentErrorsCount}</strong>
                    <span>Erros recorrentes</span>
                  </div>
                </div>

                <h4>O que você realmente joga neste recorte</h4>
                {comparisonReport.realOpeningsPlayed.length === 0 ? (
                  <p className="muted">Nenhuma partida real encontrada para esta cor e modalidade no banco local.</p>
                ) : (
                  <div className="oa-table-wrap">
                    <table className="oa-table">
                      <thead>
                        <tr>
                          <th>ECO</th>
                          <th>Abertura real</th>
                          <th>Ritmo</th>
                          <th>Partidas</th>
                          <th>Pontuação</th>
                          <th>Cobertura</th>
                          <th>Ação</th>
                        </tr>
                      </thead>
                      <tbody>
                        {comparisonReport.realOpeningsPlayed.map((row) => (
                          <tr key={`${row.eco}-${row.openingName}-${row.modality}`}>
                            <td>{row.eco}</td>
                            <td>{row.openingName}</td>
                            <td>{row.modality}</td>
                            <td>{row.games}</td>
                            <td>{row.scorePct.toFixed(1)}%</td>
                            <td>
                              <span className={row.coveredByRepertoire ? 'pill' : 'pill subtle'}>
                                {row.coveredByRepertoire ? 'No repertório' : 'Fora do repertório'}
                              </span>
                            </td>
                            <td>
                              {row.academySlug ? (
                                <button
                                  type="button"
                                  className="control subtle"
                                  onClick={() => void openCourse(row.academySlug!)}
                                >
                                  Estudar curso
                                </button>
                              ) : (
                                '—'
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}

                <h4 className="oa-subheading">Alertas de Lacunas, Desvios e Erros Recorrentes</h4>
                {comparisonReport.gapsAndAlerts.length === 0 ? (
                  <p className="muted">Nenhuma lacuna ou desvio detectado nas partidas comparadas.</p>
                ) : (
                  <div className="oa-variant-list">
                    {comparisonReport.gapsAndAlerts.map((gap, idx) => (
                      <div key={`${gap.posKey}-${gap.opponentMoveUci}-${idx}`} className="oa-variant-row">
                        <div>
                          <span className="pill subtle">{gap.gapKind}</span>{' '}
                          <strong>{gap.openingName}</strong> {gap.eco && `(${gap.eco})`}
                          <p>{gap.severityNote}</p>
                          {gap.userRealReplies.length > 0 && (
                            <p className="muted">Respostas reais jogadas: {gap.userRealReplies.join(', ')}</p>
                          )}
                        </div>
                        <div className="oa-ex-controls">
                          <button
                            type="button"
                            className="control subtle"
                            onClick={() => onOpenFenInAnalysis(gap.fen)}
                          >
                            Analisar posição
                          </button>
                          {gap.sampleGameIds[0] !== undefined && (
                            <button
                              type="button"
                              className="control subtle"
                              onClick={() => onOpenGameReview(gap.sampleGameIds[0])}
                            >
                              Abrir partida
                            </button>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ================================================================
          MODO 4: PIPELINE EDITORIAL & VALIDAÇÃO DUPLA (cozy-chess + chess.js + Stockfish)
         ================================================================ */}
      {workspace === 'editorial' && (
        <div className="oa-repertoires-stack">
          <div className="panel">
            <h3>Pipeline Editorial de Conteúdo Original em Português</h3>
            <p className="muted">
              Fluxo obrigatório: <strong>Rascunho</strong> → <strong>Validação Automática</strong> (<code>chess.js</code> + <code>cozy-chess</code> e checagem opcional no Stockfish) → <strong>Revisão Pedagógica</strong> → <strong>Publicado</strong>.
              Metas numéricas iniciais (5 lições, 5 partidas modelo e 20 exercícios por abertura) nunca substituem revisão técnica nem pedagógica.
            </p>

            <div className="oa-form-row">
              <label>
                Família de abertura
                <select value={edSlug} onChange={(e) => setEdSlug(e.target.value)}>
                  {(overview?.courses ?? []).map((c) => (
                    <option key={c.slug} value={c.slug}>{c.name}</option>
                  ))}
                </select>
              </label>
              <label>
                Tipo de conteúdo
                <select value={edKind} onChange={(e) => setEdKind(e.target.value as 'lesson' | 'model_game' | 'exercise' | 'variant_note')}>
                  <option value="lesson">Lição estruturada</option>
                  <option value="model_game">Partida modelo comentada</option>
                  <option value="exercise">Exercício interativo</option>
                  <option value="variant_note">Nota de variante / atualização teórica</option>
                </select>
              </label>
              <label>
                Nível
                <select value={edLevel} onChange={(e) => setEdLevel(e.target.value as 'basic' | 'intermediate' | 'advanced' | 'competitive')}>
                  <option value="basic">Básico</option>
                  <option value="intermediate">Intermediário</option>
                  <option value="advanced">Avançado</option>
                  <option value="competitive">Competitivo</option>
                </select>
              </label>
            </div>

            <div className="oa-editorial-inputs">
              <label>
                Título editorial
                <input
                  type="text"
                  value={edTitle}
                  onChange={(e) => setEdTitle(e.target.value)}
                  placeholder="Ex.: Siciliana Najdorf — Controle da casa d5 com 6...e5"
                />
              </label>
              <label>
                Sequência PGN (validada ao vivo em chess.js)
                <input
                  type="text"
                  value={edPgn}
                  onChange={(e) => setEdPgn(e.target.value)}
                  placeholder="1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6"
                />
              </label>
              {editorialChessJsCheck.pgnCheck && (
                <p className={editorialChessJsCheck.pgnCheck.valid ? 'oa-check-ok' : 'oa-check-err'}>
                  {editorialChessJsCheck.pgnCheck.valid
                    ? `✓ Pré-validação chess.js OK (${editorialChessJsCheck.pgnCheck.movesSan.length} lances)`
                    : `✗ Pré-validação chess.js falhou: ${editorialChessJsCheck.pgnCheck.error}`}
                </p>
              )}
              <label>
                FEN crítico (opcional — derivado do PGN se vazio)
                <input
                  type="text"
                  value={edFen}
                  onChange={(e) => setEdFen(e.target.value)}
                  placeholder="Opcional"
                />
              </label>
              <label>
                Explicação pedagógica original (pt-BR)
                <textarea
                  rows={4}
                  value={edContent}
                  onChange={(e) => setEdContent(e.target.value)}
                  placeholder="Escreva explicação original sobre planos, estruturas, motivos táticos e critérios de avaliação..."
                />
              </label>
              <button type="button" className="control accent" onClick={() => void handleCreateEditorial()}>
                Criar rascunho editorial
              </button>
            </div>
          </div>

          <div className="panel">
            <div className="oa-ex-header">
              <h4>Fila Editorial ({editorialItems.length} itens)</h4>
              <label className="oa-reviewer-note">
                Nota do revisor:
                <input
                  type="text"
                  value={reviewerNoteDraft}
                  onChange={(e) => setReviewerNoteDraft(e.target.value)}
                />
              </label>
            </div>

            {editorialItems.length === 0 ? (
              <p className="muted">Nenhum item editorial cadastrado ainda. Crie um rascunho acima para iniciar o fluxo.</p>
            ) : (
              <div className="oa-variant-list">
                {editorialItems.map((item) => (
                  <div key={item.id} className="oa-variant-row">
                    <div>
                      <span className="pill">{EDITORIAL_STATUS_LABELS[item.status] ?? item.status}</span>{' '}
                      <span className="pill subtle">{item.openingSlug}</span>{' '}
                      <span className="pill subtle">{item.itemKind}</span>{' '}
                      <strong>{item.title}</strong>
                      {item.pgn && <p className="oa-pgn-chip">{item.pgn}</p>}
                      <p className="muted">{item.contentMd}</p>
                      <p className="muted"><small>Validação: {item.validationNotes}</small></p>
                      {item.stockfishChecked && (
                        <p className="oa-check-ok"><small>Stockfish: {item.stockfishEvalNote}</small></p>
                      )}
                      {item.reviewerNote && (
                        <p className="muted"><small>Revisor: {item.reviewerNote}</small></p>
                      )}
                    </div>
                    <div className="oa-editorial-actions">
                      {(item.status === 'draft' || item.status === 'rejected') && (
                        <button
                          type="button"
                          className="control"
                          disabled={busyEditorialId === item.id}
                          onClick={() => void handleAutoValidateEditorial(item.id)}
                        >
                          Validar (cozy-chess)
                        </button>
                      )}
                      <button
                        type="button"
                        className="control subtle"
                        disabled={busyEditorialId === item.id}
                        onClick={() => void handleStockfishEditorial(item.id)}
                      >
                        Checar Stockfish
                      </button>
                      {item.status === 'auto_validated' && (
                        <button
                          type="button"
                          className="control accent"
                          disabled={busyEditorialId === item.id}
                          onClick={() => void handleTransitionEditorial(item.id, 'under_review')}
                        >
                          Enviar p/ revisão
                        </button>
                      )}
                      {item.status === 'under_review' && (
                        <>
                          <button
                            type="button"
                            className="control accent"
                            disabled={busyEditorialId === item.id}
                            onClick={() => void handleTransitionEditorial(item.id, 'published')}
                          >
                            Publicar
                          </button>
                          <button
                            type="button"
                            className="control subtle"
                            disabled={busyEditorialId === item.id}
                            onClick={() => void handleTransitionEditorial(item.id, 'rejected')}
                          >
                            Rejeitar
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  )
}
