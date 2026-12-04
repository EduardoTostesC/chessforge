import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Chess, type Square } from 'chess.js'
import {
  BookOpen,
  Bot,
  Brain,
  CheckCircle2,
  CloudDownload,
  ExternalLink,
  EyeOff,
  FileUp,
  Lightbulb,
  RefreshCw,
  RotateCcw,
  Shield,
  Sparkles,
  Swords,
  Target,
  Trophy,
} from 'lucide-react'
import type { Promotion } from '../domain/chess'
import { Board } from './Board'
import {
  desktop,
  desktopAvailable,
  describeError,
  type AcademyExercise,
  type AcademyOverview,
  type EnginePracticeMoveResponse,
  type EvaluateAttemptResult,
  type ExerciseGenerationAudit,
  type LichessImportReport,
} from '../infrastructure/desktop'

type AcademyTab = 'labs' | 'practice' | 'sources'

const LABS = [
  { key: 'all', label: 'Todos os exercícios', mode: 'tactics_lab' },
  { key: 'tactics', label: 'Laboratório de tática', mode: 'tactics_lab' },
  { key: 'calculation', label: 'Cálculo sem mover peças', mode: 'calculation_lab' },
  { key: 'endgame', label: 'Treino de finais', mode: 'endgame_lab' },
  { key: 'defense', label: 'Defesa', mode: 'defense_lab' },
  { key: 'advantage_conversion', label: 'Conversão de vantagens', mode: 'conversion_lab' },
  { key: 'own_game_review', label: 'Erros das próprias partidas', mode: 'own_games' },
  { key: 'spaced_review', label: 'Revisões espaçadas FSRS-5', mode: 'spaced_review' },
] as const

const CATEGORY_LABELS: Record<string, string> = {
  tactics: 'Tática',
  calculation: 'Cálculo sem mover',
  endgame: 'Finais',
  defense: 'Defesa',
  advantage_conversion: 'Conversão de vantagem',
  opening: 'Abertura',
  own_game_review: 'Partidas próprias',
}

const ENDGAME_LABELS: Record<string, string> = {
  '': 'Todos',
  pawn: 'Final de peões',
  rook: 'Final de torres',
  minor_piece: 'Peças menores',
  opposite_bishops: 'Bispos de cores opostas',
  queen: 'Final de damas',
  heavy_piece: 'Peças pesadas',
  mixed_endgame: 'Final misto',
}

const PATTERN_LABELS: Record<string, string> = {
  '': 'Todos os motivos',
  fork: 'Garfo',
  pin: 'Cravada',
  skewer: 'Espeto',
  discovered_attack: 'Ataque descoberto',
  hanging_piece: 'Peça pendurada',
  missed_mate: 'Mate perdido',
  material_loss: 'Perda de material',
  inferior_defense: 'Defesa inferior',
  advantage_conversion: 'Conversão de vantagem',
  endgame_error: 'Erro de final',
  opening_error: 'Erro de abertura',
  king_safety: 'Segurança do rei',
  passed_pawn: 'Peão passado',
}

function safeChess(fen: string) {
  try {
    return new Chess(fen)
  } catch {
    return new Chess()
  }
}

function parseSanLineToUci(startFen: string, rawInput: string): { uci: string[]; error: string | null } {
  const tokens = rawInput
    .replace(/\d+\.+/g, ' ')
    .trim()
    .split(/\s+/)
    .filter(Boolean)
  if (tokens.length === 0) {
    return { uci: [], error: 'Informe a sequência de lances calculada (ex.: Qxe8+ Rxe8 Rxe8# ou d7e8 c8e8 e1e8).' }
  }
  const board = safeChess(startFen)
  const out: string[] = []
  for (const tok of tokens) {
    // Tenta UCI primeiro (4 ou 5 caracteres como d7e8, e7e8q)
    let played = null
    if (/^[a-h][1-8][a-h][1-8][qrbn]?$/i.test(tok)) {
      try {
        played = board.move({
          from: tok.slice(0, 2).toLowerCase() as Square,
          to: tok.slice(2, 4).toLowerCase() as Square,
          promotion: (tok[4]?.toLowerCase() as Promotion | undefined) ?? undefined,
        })
      } catch {
        played = null
      }
    }
    if (!played) {
      // Suporta peças em português (D, T, B, C, R) convertendo para SAN internacional quando necessário
      const ptNorm = tok
        .replace(/^D/, 'Q')
        .replace(/^T/, 'R')
        .replace(/^C/, 'N')
        .replace(/^R/, 'K')
      try {
        played = board.move(tok)
      } catch {
        try {
          played = board.move(ptNorm)
        } catch {
          played = null
        }
      }
    }
    if (!played) {
      return { uci: [], error: `Lance inválido ou ilegal na sequência calculada: "${tok}".` }
    }
    out.push(`${played.from}${played.to}${played.promotion ?? ''}`)
  }
  return { uci: out, error: null }
}

type Props = {
  initialCategory?: string | null
  onOpenGameReview: (gameId: number, ply?: number) => void
  onOpenOpenings: () => void
  onOpenCoach: () => void
}

export function AcademyView({
  initialCategory,
  onOpenGameReview,
  onOpenOpenings,
  onOpenCoach,
}: Props) {
  const native = desktopAvailable
  const [tab, setTab] = useState<AcademyTab>('labs')
  const [overview, setOverview] = useState<AcademyOverview | null>(null)
  const [exercises, setExercises] = useState<AcademyExercise[]>([])
  const [selectedId, setSelectedId] = useState<number | null>(null)
  const [loading, setLoading] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)

  // Filtros dos laboratórios
  const [activeLab, setActiveLab] = useState<string>(initialCategory || 'all')
  const [themeFilter, setThemeFilter] = useState('')
  const [phaseFilter, setPhaseFilter] = useState('all')
  const [patternFilter, setPatternFilter] = useState('')
  const [endgameFilter, setEndgameFilter] = useState('')
  const [openingFilter, setOpeningFilter] = useState('')
  const [minRating, setMinRating] = useState('')
  const [maxRating, setMaxRating] = useState('')
  const [sourceFilter, setSourceFilter] = useState('all')
  const [sortBy, setSortBy] = useState('priority')

  // Estado de resolução do exercício ativo
  const [liveFen, setLiveFen] = useState('')
  const [playedLineUci, setPlayedLineUci] = useState<string[]>([])
  const [stepIndex, setStepIndex] = useState(0)
  const [showHint, setShowHint] = useState(false)
  const [hintsUsed, setHintsUsed] = useState(0)
  const [attemptsCount, setAttemptsCount] = useState(0)
  const [evalResult, setEvalResult] = useState<EvaluateAttemptResult | null>(null)
  const [calcInput, setCalcInput] = useState('')
  const startedAtRef = useRef<number>(Date.now())

  // Estado da prática contra engine
  const [practiceStartFen, setPracticeStartFen] = useState(
    '8/3rkp2/8/3RPP2/5K2/8/8/8 w - - 0 1',
  )
  const [practiceFen, setPracticeFen] = useState('8/3rkp2/8/3RPP2/5K2/8/8/8 w - - 0 1')
  const [practiceHistory, setPracticeHistory] = useState<string[]>([])
  const [practiceLevel, setPracticeLevel] = useState(2)
  const [practiceFlipped, setPracticeFlipped] = useState(false)
  const [practiceStatus, setPracticeStatus] = useState<EnginePracticeMoveResponse | null>(null)
  const [practiceBusy, setPracticeBusy] = useState(false)

  // Estado da importação streaming Lichess CC0 & gerador de exercícios próprios
  const [importMinRating, setImportMinRating] = useState('1100')
  const [importMaxRating, setImportMaxRating] = useState('1900')
  const [importTheme, setImportTheme] = useState('')
  const [importMaxPuzzles, setImportMaxPuzzles] = useState('250')
  const [importReport, setImportReport] = useState<LichessImportReport | null>(null)
  const [genAudit, setGenAudit] = useState<ExerciseGenerationAudit | null>(null)
  const [importBusy, setImportBusy] = useState(false)

  useEffect(() => {
    if (initialCategory) {
      setActiveLab(initialCategory)
      setTab('labs')
    }
  }, [initialCategory])

  const loadData = useCallback(async () => {
    if (!native) return
    setLoading(true)
    setError(null)
    try {
      const ov = await desktop.getAcademyOverview()
      setOverview(ov)
      const list = await desktop.listAcademyExercises({
        category:
          activeLab === 'all' || activeLab === 'spaced_review' ? null : activeLab,
        onlyDue: activeLab === 'spaced_review' ? true : null,
        theme: themeFilter.trim() || null,
        phase: phaseFilter === 'all' ? null : phaseFilter,
        errorPattern: patternFilter || null,
        endgameType: endgameFilter || null,
        openingQuery: openingFilter.trim() || null,
        minRating: minRating ? Number(minRating) : null,
        maxRating: maxRating ? Number(maxRating) : null,
        sourceKind: sourceFilter === 'all' ? null : sourceFilter,
        sortBy,
        limit: 80,
      })
      setExercises(list)
      setSelectedId((prev) =>
        prev && list.some((e) => e.id === prev) ? prev : list[0]?.id ?? null,
      )
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoading(false)
    }
  }, [
    native,
    activeLab,
    themeFilter,
    phaseFilter,
    patternFilter,
    endgameFilter,
    openingFilter,
    minRating,
    maxRating,
    sourceFilter,
    sortBy,
  ])

  useEffect(() => {
    void loadData()
  }, [loadData])

  const selectedExercise = useMemo(
    () => exercises.find((e) => e.id === selectedId) ?? exercises[0] ?? null,
    [exercises, selectedId],
  )

  const resetExerciseState = useCallback((ex: AcademyExercise | null) => {
    setLiveFen(ex?.promptFen ?? '')
    setPlayedLineUci([])
    setStepIndex(0)
    setShowHint(false)
    setHintsUsed(0)
    setAttemptsCount(0)
    setEvalResult(null)
    setCalcInput('')
    startedAtRef.current = Date.now()
  }, [])

  useEffect(() => {
    resetExerciseState(selectedExercise)
  }, [selectedExercise, resetExerciseState])

  const isBlindCalc =
    activeLab === 'calculation' || selectedExercise?.category === 'calculation'

  const labPosition = useMemo(
    () => safeChess(liveFen || selectedExercise?.promptFen || ''),
    [liveFen, selectedExercise],
  )

  const practicePosition = useMemo(() => safeChess(practiceFen), [practiceFen])

  async function submitEvaluation(
    ex: AcademyExercise,
    movesUci: string[],
    nextAttempts: number,
    explicitRating?: number,
  ) {
    const mode = LABS.find((l) => l.key === activeLab)?.mode ?? 'tactics_lab'
    const res = await desktop.evaluateAcademyAttempt({
      exerciseId: ex.id,
      mode: isBlindCalc ? 'calculation_lab' : mode,
      playedMovesUci: movesUci,
      hintsUsed,
      attemptsCount: nextAttempts,
      elapsedMs: Math.max(500, Date.now() - startedAtRef.current),
      explicitRating: explicitRating ?? null,
    })
    setEvalResult(res)
    const ov = await desktop.getAcademyOverview()
    setOverview(ov)
  }

  async function handleBoardMove(from: Square, to: Square, promotion?: Promotion) {
    if (!selectedExercise || !native || isBlindCalc || evalResult?.solved) return
    setError(null)
    const board = safeChess(liveFen || selectedExercise.promptFen)
    const mv = board.move({ from, to, promotion })
    if (!mv) return

    const playedUci = `${mv.from}${mv.to}${mv.promotion ?? ''}`
    const nextLine = [...playedLineUci, playedUci]
    const nextAttempts = attemptsCount + 1
    setAttemptsCount(nextAttempts)

    const expectedAtStep = selectedExercise.solutionUci[stepIndex]
    const isAltAtStart =
      stepIndex === 0 &&
      selectedExercise.equivalentFirstMoves.some(
        (a) => a.moveUci.toLowerCase() === playedUci.toLowerCase(),
      )
    const isImmediateMate = board.isCheckmate()

    // Se acertou alternativa equivalente no lance 1 ou deu mate imediato, conclui e avalia!
    if (isAltAtStart || isImmediateMate) {
      setLiveFen(board.fen())
      setPlayedLineUci(nextLine)
      await submitEvaluation(selectedExercise, nextLine, nextAttempts)
      return
    }

    // Se acertou o lance esperado deste passo:
    if (expectedAtStep && playedUci.toLowerCase() === expectedAtStep.toLowerCase()) {
      const nextIdx = stepIndex + 1
      if (nextIdx >= selectedExercise.solutionUci.length) {
        setLiveFen(board.fen())
        setPlayedLineUci(nextLine)
        setStepIndex(nextIdx)
        await submitEvaluation(selectedExercise, nextLine, nextAttempts)
        return
      }
      // Aplica resposta automática do adversário da solução
      const oppUci = selectedExercise.solutionUci[nextIdx]
      const oppMv = board.move({
        from: oppUci.slice(0, 2) as Square,
        to: oppUci.slice(2, 4) as Square,
        promotion: (oppUci[4] as Promotion | undefined) ?? undefined,
      })
      if (oppMv) {
        setLiveFen(board.fen())
        setPlayedLineUci([...nextLine, oppUci])
        setStepIndex(nextIdx + 1)
        setNotice(`Boa jogada (${mv.san})! O adversário respondeu ${oppMv.san} — continue a sequência.`)
        return
      }
      setLiveFen(board.fen())
      setPlayedLineUci(nextLine)
      await submitEvaluation(selectedExercise, nextLine, nextAttempts)
      return
    }

    // Errou o lance: registra avaliação no backend (FSRS-5 -> Again) e mantém posição para nova tentativa ou revisão.
    await submitEvaluation(selectedExercise, [playedUci], nextAttempts)
  }

  async function handleSubmitBlindCalculation() {
    if (!selectedExercise || !native) return
    setError(null)
    const parsed = parseSanLineToUci(selectedExercise.promptFen, calcInput)
    if (parsed.error) {
      setError(parsed.error)
      return
    }
    const nextAttempts = attemptsCount + 1
    setAttemptsCount(nextAttempts)
    try {
      await submitEvaluation(selectedExercise, parsed.uci, nextAttempts)
    } catch (err) {
      setError(describeError(err))
    }
  }

  const safInputRef = useRef<HTMLInputElement>(null)

  async function handleSafCsvSelected(file: File | undefined) {
    if (!file || !native) return
    setError(null)
    setNotice(null)
    setImportBusy(true)
    try {
      const text = await file.text()
      const rep = await desktop.importLichessPuzzlesText(text, file.name, {
        minRating: importMinRating ? Number(importMinRating) : null,
        maxRating: importMaxRating ? Number(importMaxRating) : null,
        themes: importTheme.trim() ? [importTheme.trim()] : [],
        maxPuzzles: Number(importMaxPuzzles) || 250,
      })
      setImportReport(rep)
      setNotice(
        `Importação SAF concluída (${file.name}): ${rep.importedRows} puzzles Lichess CC0 adicionados.`,
      )
      await loadData()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setImportBusy(false)
    }
  }

  async function handleImportLocalFile() {
    if (!native) return
    setError(null)
    setNotice(null)
    try {
      const picked = await desktop.choosePuzzleFile()
      if (!picked || typeof picked !== 'string') return
      setImportBusy(true)
      const rep = await desktop.importLichessPuzzlesFile(picked, {
        minRating: importMinRating ? Number(importMinRating) : null,
        maxRating: importMaxRating ? Number(importMaxRating) : null,
        themes: importTheme.trim() ? [importTheme.trim()] : [],
        maxPuzzles: Number(importMaxPuzzles) || 250,
      })
      setImportReport(rep)
      setNotice(
        `Importação streaming concluída: ${rep.importedRows} puzzles Lichess CC0 adicionados (${rep.scannedRows} linhas varridas).`,
      )
      await loadData()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setImportBusy(false)
    }
  }

  async function handleImportRemoteSubset() {
    if (!native) return
    setError(null)
    setNotice(null)
    setImportBusy(true)
    try {
      const rep = await desktop.importLichessPuzzlesSubset({
        minRating: importMinRating ? Number(importMinRating) : null,
        maxRating: importMaxRating ? Number(importMaxRating) : null,
        themes: importTheme.trim() ? [importTheme.trim()] : [],
        maxPuzzles: Number(importMaxPuzzles) || 250,
      })
      setImportReport(rep)
      setNotice(
        `Subconjunto Lichess CC0 baixado via streaming: ${rep.importedRows} puzzles salvos localmente para uso offline.`,
      )
      await loadData()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setImportBusy(false)
    }
  }

  async function handleGenerateOwnExercises() {
    if (!native) return
    setError(null)
    setNotice(null)
    setImportBusy(true)
    try {
      const audit = await desktop.generateOwnGameExercises(120)
      setGenAudit(audit)
      setNotice(
        `Gerador concluído: ${audit.generatedOrUpdated} exercício(s) validado(s) das suas partidas próprias (${audit.candidatesScanned} candidatos auditados).`,
      )
      await loadData()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setImportBusy(false)
    }
  }

  function startPracticeFromExercise(ex: AcademyExercise) {
    setPracticeStartFen(ex.promptFen)
    setPracticeFen(ex.promptFen)
    setPracticeHistory([])
    setPracticeFlipped(ex.playerColor === 'black')
    setPracticeStatus(null)
    setTab('practice')
    setNotice(`Prática contra engine iniciada a partir de: ${ex.title}`)
  }

  async function handlePracticeMove(from: Square, to: Square, promotion?: Promotion) {
    if (!native || practiceBusy) return
    const checkBoard = safeChess(practiceFen)
    const mv = checkBoard.move({ from, to, promotion })
    if (!mv) return
    const uci = `${mv.from}${mv.to}${mv.promotion ?? ''}`
    setPracticeBusy(true)
    setError(null)
    try {
      const res = await desktop.playEnginePracticeMove({
        startFen: practiceStartFen,
        historyUci: practiceHistory,
        userMoveUci: uci,
        level: practiceLevel,
      })
      setPracticeStatus(res)
      setPracticeFen(res.fenAfterEngine)
      setPracticeHistory(res.historyUci)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setPracticeBusy(false)
    }
  }

  if (!native) {
    return (
      <section className="page-shell">
        <header className="page-header">
          <div>
            <h1>ChessForge Academy</h1>
            <p className="muted">
              A Academia local (importação streaming Lichess CC0, gerador de exercícios próprios,
              FSRS-5 e prática contra Stockfish) exige o runtime nativo Tauri/SQLite.
            </p>
          </div>
        </header>
      </section>
    )
  }

  return (
    <section className="page-shell academy-shell">
      <header className="page-header">
        <div>
          <h1>ChessForge Academy</h1>
          <p className="muted">
            Treinamento baseado em evidências reais: laboratórios táticos, cálculo sem mover peças,
            finais, defesa, conversão de vantagens, prática contra engine e revisões espaçadas FSRS-5.
          </p>
        </div>
        <div className="action-row">
          <button type="button" className="btn-secondary" onClick={onOpenOpenings}>
            <BookOpen size={15} /> Repertório FSRS-5
          </button>
          <button type="button" className="btn-primary" onClick={onOpenCoach}>
            <Sparkles size={15} /> Treinador adaptativo
          </button>
        </div>
      </header>

      <div className="tab-bar" role="tablist" aria-label="Seções da ChessForge Academy">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'labs'}
          className={tab === 'labs' ? 'tab-btn active' : 'tab-btn'}
          onClick={() => setTab('labs')}
        >
          <Target size={15} /> Laboratórios e FSRS-5
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'practice'}
          className={tab === 'practice' ? 'tab-btn active' : 'tab-btn'}
          onClick={() => setTab('practice')}
        >
          <Bot size={15} /> Prática vs. Engine
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'sources'}
          className={tab === 'sources' ? 'tab-btn active' : 'tab-btn'}
          onClick={() => setTab('sources')}
        >
          <CloudDownload size={15} /> Base Lichess CC0, Gerador e Guias
        </button>
      </div>

      {notice && (
        <div className="banner banner-info" role="status">
          <span>{notice}</span>
          <button type="button" className="btn-ghost" onClick={() => setNotice(null)}>
            Fechar
          </button>
        </div>
      )}
      {error && (
        <div className="banner banner-error" role="alert">
          <span>{error}</span>
          <button type="button" className="btn-ghost" onClick={() => setError(null)}>
            Fechar
          </button>
        </div>
      )}

      {overview && (
        <div className="kpi-grid">
          <article className="kpi-card">
            <span className="kpi-label">Exercícios offline</span>
            <strong>{overview.totalExercises}</strong>
            <small>
              {overview.dataset.localLichessCount} Lichess CC0 · {overview.dataset.localOwnGameCount}{' '}
              próprios · {overview.dataset.localCurriculumCount} autorais
            </small>
          </article>
          <article className="kpi-card">
            <span className="kpi-label">Revisões vencidas (FSRS-5)</span>
            <strong>{overview.dataset.dueReviewsCount}</strong>
            <small>Agendamento fsrs-5-v1 local</small>
          </article>
          <article className="kpi-card">
            <span className="kpi-label">Taxa de acerto</span>
            <strong>
              {overview.solveRatePct != null ? `${overview.solveRatePct.toFixed(1)}%` : '—'}
            </strong>
            <small>
              {overview.solvedAttempts}/{overview.totalAttempts} tentativas registradas
            </small>
          </article>
          <article className="kpi-card">
            <span className="kpi-label">Retenção média estimada</span>
            <strong>
              {overview.avgRetentionPct != null ? `${overview.avgRetentionPct.toFixed(1)}%` : '—'}
            </strong>
            <small>
              Tempo médio: {overview.avgElapsedSec != null ? `${overview.avgElapsedSec}s` : '—'}
            </small>
          </article>
        </div>
      )}

      {tab === 'labs' && (
        <div className="academy-layout">
          <div className="panel">
            <div className="pill-row" role="group" aria-label="Escolha o laboratório">
              {LABS.map((lab) => (
                <button
                  key={lab.key}
                  type="button"
                  className={activeLab === lab.key ? 'cat-pill tone-good' : 'cat-pill'}
                  onClick={() => setActiveLab(lab.key)}
                >
                  {lab.label}
                </button>
              ))}
            </div>

            <div className="filter-grid" style={{ marginTop: '0.75rem' }}>
              <label>
                <span>Tema tático</span>
                <input
                  value={themeFilter}
                  onChange={(e) => setThemeFilter(e.target.value)}
                  placeholder="ex.: fork, pin, mateIn2"
                />
              </label>
              <label>
                <span>Fase</span>
                <select value={phaseFilter} onChange={(e) => setPhaseFilter(e.target.value)}>
                  <option value="all">Todas</option>
                  <option value="Opening">Abertura</option>
                  <option value="Middlegame">Meio-jogo</option>
                  <option value="Endgame">Final</option>
                </select>
              </label>
              <label>
                <span>Motivo de erro</span>
                <select value={patternFilter} onChange={(e) => setPatternFilter(e.target.value)}>
                  {Object.entries(PATTERN_LABELS).map(([k, lbl]) => (
                    <option key={k} value={k}>
                      {lbl}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                <span>Tipo de final</span>
                <select value={endgameFilter} onChange={(e) => setEndgameFilter(e.target.value)}>
                  {Object.entries(ENDGAME_LABELS).map(([k, lbl]) => (
                    <option key={k} value={k}>
                      {lbl}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                <span>Abertura / ECO</span>
                <input
                  value={openingFilter}
                  onChange={(e) => setOpeningFilter(e.target.value)}
                  placeholder="ex.: B20, Sicilian"
                />
              </label>
              <label>
                <span>Dificuldade mín.</span>
                <input
                  type="number"
                  value={minRating}
                  onChange={(e) => setMinRating(e.target.value)}
                  placeholder="1000"
                />
              </label>
              <label>
                <span>Dificuldade máx.</span>
                <input
                  type="number"
                  value={maxRating}
                  onChange={(e) => setMaxRating(e.target.value)}
                  placeholder="2200"
                />
              </label>
              <label>
                <span>Origem</span>
                <select value={sourceFilter} onChange={(e) => setSourceFilter(e.target.value)}>
                  <option value="all">Todas as origens</option>
                  <option value="own_game">Partidas próprias</option>
                  <option value="lichess_cc0">Lichess CC0</option>
                  <option value="original_curriculum">Currículo original ChessForge</option>
                </select>
              </label>
              <label>
                <span>Ordenação</span>
                <select value={sortBy} onChange={(e) => setSortBy(e.target.value)}>
                  <option value="priority">Prioridade de treinamento</option>
                  <option value="due">Mais atrasados (FSRS-5)</option>
                  <option value="difficulty_asc">Dificuldade crescente</option>
                  <option value="difficulty_desc">Dificuldade decrescente</option>
                  <option value="recent">Mais recentes</option>
                </select>
              </label>
            </div>
          </div>

          <div className="academy-split">
            <aside className="panel academy-list">
              <div className="panel-head">
                <h2>Fila de exercícios ({exercises.length})</h2>
                <button
                  type="button"
                  className="btn-ghost"
                  onClick={() => void loadData()}
                  disabled={loading}
                >
                  <RefreshCw size={14} /> Atualizar
                </button>
              </div>
              {exercises.length === 0 ? (
                <p className="muted">
                  Nenhum exercício corresponde aos filtros atuais. Ajuste os filtros ou importe um
                  subconjunto Lichess CC0 / gere exercícios das suas partidas.
                </p>
              ) : (
                <ul className="exercise-items">
                  {exercises.map((ex) => (
                    <li key={ex.id}>
                      <button
                        type="button"
                        className={
                          selectedExercise?.id === ex.id
                            ? 'exercise-item active'
                            : 'exercise-item'
                        }
                        onClick={() => setSelectedId(ex.id)}
                      >
                        <div className="exercise-item-top">
                          <strong>{ex.title}</strong>
                          <span className="cat-pill">
                            {CATEGORY_LABELS[ex.category] ?? ex.category}
                          </span>
                        </div>
                        <div className="exercise-item-meta">
                          <span>Dif. {ex.difficultyRating}</span>
                          <span>Prior. {ex.priorityScore.toFixed(0)}</span>
                          <span>{ex.isDue ? 'Vencido' : `FSRS: ${ex.srsState}`}</span>
                        </div>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </aside>

            <div className="panel academy-stage">
              {!selectedExercise ? (
                <p className="muted">Selecione um exercício na lista ao lado para praticar.</p>
              ) : (
                <>
                  <div className="panel-head">
                    <div>
                      <h2>{selectedExercise.title}</h2>
                      <p className="muted">
                        <strong>Objetivo:</strong> {selectedExercise.objective}
                      </p>
                    </div>
                    <div className="pill-row">
                      <span className="cat-pill">
                        Jogue com as {selectedExercise.playerColor === 'white' ? 'Brancas' : 'Pretas'}
                      </span>
                      <span className="cat-pill">Dif. {selectedExercise.difficultyRating}</span>
                      <span className="cat-pill">{selectedExercise.sourceAttribution}</span>
                    </div>
                  </div>

                  {selectedExercise.setupMoveSan && (
                    <p className="muted">
                      Último lance aplicado do registro antes da posição:{' '}
                      <strong>{selectedExercise.setupMoveSan}</strong> (<code>{selectedExercise.setupMoveUci}</code>).
                    </p>
                  )}

                  {isBlindCalc && (
                    <div className="banner banner-info">
                      <EyeOff size={16} />
                      <span>
                        <strong>Laboratório de Cálculo sem mover peças:</strong> o tabuleiro
                        permanece fixo na posição inicial. Calcule toda a sequência mentalmente e
                        envie os lances abaixo.
                      </span>
                    </div>
                  )}

                  <div className="academy-board-wrap">
                    <Board
                      position={labPosition}
                      flipped={selectedExercise.playerColor === 'black'}
                      editable={!isBlindCalc && !evalResult?.solved}
                      onMove={(from, to, promotion) => void handleBoardMove(from, to, promotion)}
                    />
                  </div>

                  {isBlindCalc && (
                    <div className="calc-box">
                      <label>
                        <span>Sequência calculada (SAN ou UCI — ex.: Dxe8+ Txe8 Txe8# ou d7e8 c8e8 e1e8)</span>
                        <div className="action-row">
                          <input
                            value={calcInput}
                            onChange={(e) => setCalcInput(e.target.value)}
                            placeholder="Digite a sequência completa sem mover as peças..."
                            aria-label="Sequência calculada sem mover peças"
                          />
                          <button
                            type="button"
                            className="btn-primary"
                            onClick={() => void handleSubmitBlindCalculation()}
                          >
                            <Brain size={15} /> Validar cálculo
                          </button>
                        </div>
                      </label>
                    </div>
                  )}

                  <div className="action-row" style={{ marginTop: '0.75rem' }}>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => {
                        setShowHint(true)
                        setHintsUsed((h) => h + 1)
                      }}
                    >
                      <Lightbulb size={15} /> Pedir dica ({hintsUsed})
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => resetExerciseState(selectedExercise)}
                    >
                      <RotateCcw size={15} /> Reiniciar posição
                    </button>
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => startPracticeFromExercise(selectedExercise)}
                    >
                      <Bot size={15} /> Praticar contra engine
                    </button>
                    {selectedExercise.sourceGameId != null && (
                      <button
                        type="button"
                        className="btn-secondary"
                        onClick={() =>
                          onOpenGameReview(
                            selectedExercise.sourceGameId!,
                            selectedExercise.sourcePly ?? undefined,
                          )
                        }
                      >
                        <ExternalLink size={15} /> Abrir partida na Revisão
                      </button>
                    )}
                  </div>

                  {showHint && (
                    <div className="banner banner-info" style={{ marginTop: '0.75rem' }}>
                      <span>
                        <strong>Dica:</strong> {selectedExercise.hintText}
                      </span>
                    </div>
                  )}

                  {evalResult && (
                    <div
                      className={
                        evalResult.solved
                          ? 'banner banner-success'
                          : 'banner banner-error'
                      }
                      style={{ marginTop: '0.75rem', flexDirection: 'column', alignItems: 'flex-start' }}
                    >
                      <strong>
                        {evalResult.solved ? (
                          <>
                            <CheckCircle2 size={16} /> {evalResult.feedback}
                          </>
                        ) : (
                          evalResult.feedback
                        )}
                      </strong>
                      <p>{selectedExercise.explanation}</p>
                      <small>
                        FSRS-5 ({evalResult.algoVersion}): estado <strong>{evalResult.nextState}</strong> ·
                        estabilidade <strong>{evalResult.nextStability.toFixed(2)}d</strong> ·
                        dificuldade <strong>{evalResult.nextDifficulty.toFixed(2)}</strong> ·
                        próxima revisão em <strong>{evalResult.scheduledDays.toFixed(1)} dia(s)</strong>.
                      </small>
                      {evalResult.equivalentAlternatives.length > 0 && (
                        <small>
                          Alternativas equivalentes aceitas:{' '}
                          {evalResult.equivalentAlternatives.map((a) => a.moveSan).join(', ')}.
                        </small>
                      )}
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
        </div>
      )}

      {tab === 'practice' && (
        <div className="academy-split">
          <div className="panel">
            <h2>
              <Swords size={18} /> Prática contra Stockfish em posição específica
            </h2>
            <p className="muted">
              Treine finais técnicos, defesa sob pressão ou conversão de vantagens jogando
              diretamente contra a sessão UCI persistente do Stockfish.
            </p>
            <div className="filter-grid">
              <label style={{ gridColumn: '1 / -1' }}>
                <span>Posição inicial (FEN)</span>
                <input
                  value={practiceStartFen}
                  onChange={(e) => setPracticeStartFen(e.target.value)}
                />
              </label>
              <label>
                <span>Nível de resposta da engine</span>
                <select
                  value={practiceLevel}
                  onChange={(e) => setPracticeLevel(Number(e.target.value))}
                >
                  <option value={1}>1 · Clube (prof. 4 / 150ms)</option>
                  <option value={2}>2 · Intermediário (prof. 8 / 400ms)</option>
                  <option value={3}>3 · Forte (prof. 12 / 900ms)</option>
                  <option value={4}>4 · Máximo local (prof. 16 / 1800ms)</option>
                </select>
              </label>
            </div>
            <div className="action-row" style={{ marginTop: '0.75rem' }}>
              <button
                type="button"
                className="btn-primary"
                onClick={() => {
                  setPracticeFen(practiceStartFen)
                  setPracticeHistory([])
                  setPracticeStatus(null)
                }}
              >
                Carregar FEN
              </button>
              <button
                type="button"
                className="btn-secondary"
                onClick={() => setPracticeFlipped((f) => !f)}
              >
                Inverter lado
              </button>
            </div>
            {practiceStatus && (
              <div className="banner banner-info" style={{ marginTop: '0.75rem' }}>
                <span>
                  {practiceStatus.feedback}{' '}
                  {practiceStatus.evalCp != null &&
                    `(Eval: ${(practiceStatus.evalCp / 100).toFixed(2)})`}
                  {practiceStatus.evalMate != null && `(Mate em ${practiceStatus.evalMate})`}
                </span>
              </div>
            )}
            <p className="muted" style={{ marginTop: '0.5rem' }}>
              Lances executados ({practiceHistory.length}): {practiceHistory.join(' ') || 'Nenhum ainda.'}
            </p>
          </div>
          <div className="panel academy-stage">
            <div className="academy-board-wrap">
              <Board
                position={practicePosition}
                flipped={practiceFlipped}
                editable={!practiceBusy && practiceStatus?.gameStatus !== 'checkmate_user_won' && practiceStatus?.gameStatus !== 'checkmate_engine_won'}
                onMove={(from, to, promotion) => void handlePracticeMove(from, to, promotion)}
              />
            </div>
          </div>
        </div>
      )}

      {tab === 'sources' && (
        <div className="academy-sources-grid">
          <section className="panel">
            <h2>
              <CloudDownload size={18} /> Base aberta Lichess Puzzles (CC0-1.0 · Streaming)
            </h2>
            <p className="muted">
              Origem: <strong>{overview?.dataset.sourceUrl ?? 'https://database.lichess.org/#puzzles'}</strong> ·
              Licença: <strong>CC0-1.0 (Domínio Público)</strong> · Formato: <code>.csv</code> e{' '}
              <code>.csv.zst</code>. A importação lê linha por linha em memória constante e aplica o
              primeiro lance do registro ao FEN antes de salvar o exercício — permitindo baixar
              subconjuntos enxutos sem exigir um arquivo gigante no Windows ou Android.
            </p>
            <div className="filter-grid">
              <label>
                <span>Rating mínimo</span>
                <input
                  type="number"
                  value={importMinRating}
                  onChange={(e) => setImportMinRating(e.target.value)}
                />
              </label>
              <label>
                <span>Rating máximo</span>
                <input
                  type="number"
                  value={importMaxRating}
                  onChange={(e) => setImportMaxRating(e.target.value)}
                />
              </label>
              <label>
                <span>Tema opcional</span>
                <input
                  value={importTheme}
                  onChange={(e) => setImportTheme(e.target.value)}
                  placeholder="fork, endgame, defensiveMove..."
                />
              </label>
              <label>
                <span>Limite de puzzles no subconjunto</span>
                <input
                  type="number"
                  value={importMaxPuzzles}
                  onChange={(e) => setImportMaxPuzzles(e.target.value)}
                />
              </label>
            </div>
            <div className="action-row" style={{ marginTop: '0.75rem' }}>
              <input
                ref={safInputRef}
                type="file"
                accept=".csv,.txt"
                hidden
                onChange={(e) => {
                  const f = e.target.files?.[0]
                  e.target.value = ''
                  void handleSafCsvSelected(f)
                }}
              />
              <button
                type="button"
                className="btn-primary"
                disabled={importBusy}
                onClick={() => void handleImportLocalFile()}
              >
                <FileUp size={15} /> Importar arquivo local (.csv / .csv.zst)
              </button>
              <button
                type="button"
                className="btn-secondary"
                disabled={importBusy}
                onClick={() => safInputRef.current?.click()}
              >
                <FileUp size={15} /> Selecionar CSV (Android SAF)
              </button>
              <button
                type="button"
                className="btn-secondary"
                disabled={importBusy}
                onClick={() => void handleImportRemoteSubset()}
              >
                <CloudDownload size={15} /> Baixar subconjunto via streaming
              </button>
            </div>
            {importReport && (
              <div className="banner banner-success" style={{ marginTop: '0.75rem' }}>
                <span>
                  Importados: <strong>{importReport.importedRows}</strong> · Varridos:{' '}
                  {importReport.scannedRows} · Filtrados: {importReport.skippedRows} · Inválidos:{' '}
                  {importReport.invalidRows} · Licença: {importReport.license}
                </span>
              </div>
            )}
          </section>

          <section className="panel">
            <h2>
              <Trophy size={18} /> Gerador de exercícios das próprias partidas (7 critérios)
            </h2>
            <p className="muted">
              Transforma erros reais analisados pelo Stockfish em exercícios verificados, auditando:
              (1) legalidade, (2) qualidade/profundidade Stockfish, (3) relevância da solução, (4)
              alternativas equivalentes MultiPV, (5) clareza do objetivo, (6) valor pedagógico e (7)
              ausência de soluções incorretamente rejeitadas (incluindo mates imediatos).
            </p>
            <button
              type="button"
              className="btn-primary"
              disabled={importBusy}
              onClick={() => void handleGenerateOwnExercises()}
            >
              <Sparkles size={15} /> Gerar exercícios das minhas partidas analisadas
            </button>
            {genAudit && (
              <div className="audit-grid" style={{ marginTop: '0.75rem' }}>
                <div>
                  <span className="muted">Candidatos analisados</span>
                  <strong>{genAudit.candidatesScanned}</strong>
                </div>
                <div>
                  <span className="muted">Gerados / atualizados</span>
                  <strong>{genAudit.generatedOrUpdated}</strong>
                </div>
                <div>
                  <span className="muted">Rejeitados (baixa qualidade Stockfish)</span>
                  <strong>{genAudit.rejectedLowStockfishQuality}</strong>
                </div>
                <div>
                  <span className="muted">Rejeitados (sem solução relevante)</span>
                  <strong>{genAudit.rejectedNoRelevantSolution}</strong>
                </div>
                <div>
                  <span className="muted">Rejeitados (objetivo ambíguo)</span>
                  <strong>{genAudit.rejectedAmbiguousObjective}</strong>
                </div>
                <div>
                  <span className="muted">Rejeitados (baixo valor pedagógico)</span>
                  <strong>{genAudit.rejectedLowPedagogicalValue}</strong>
                </div>
              </div>
            )}
          </section>

          <section className="panel" style={{ gridColumn: '1 / -1' }}>
            <h2>
              <Shield size={18} /> Conteúdo didático original ChessForge (sem cópia comercial)
            </h2>
            <div className="guides-grid">
              {(overview?.guides ?? []).map((g) => (
                <article key={g.slug} className="guide-card">
                  <div className="exercise-item-top">
                    <strong>{g.title}</strong>
                    <span className="cat-pill">{g.attribution}</span>
                  </div>
                  <p className="muted">{g.summary}</p>
                  <ul>
                    {g.checklist.map((item) => (
                      <li key={item}>{item}</li>
                    ))}
                  </ul>
                </article>
              ))}
            </div>
          </section>
        </div>
      )}
    </section>
  )
}
