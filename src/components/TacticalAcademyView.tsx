import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Chess, type Square } from 'chess.js'
import {
  Activity,
  BookOpen,
  CheckCircle2,
  Clock,
  CloudDownload,
  Cpu,
  ExternalLink,
  EyeOff,
  FileUp,
  Flame,
  Heart,
  HelpCircle,
  Layers,
  PackageCheck,
  PackagePlus,
  Pause,
  Play,
  RefreshCw,
  Repeat,
  Shield,
  Sparkles,
  Square as StopIcon,
  Swords,
  Target,
  Trash2,
} from 'lucide-react'
import { useExperiencePreferences } from '../context/PreferencesContext'
import { parseUciArrow, type Promotion } from '../domain/chess'
import { formatBytes } from '../domain/educationPreview'
import { formatSpacedReviewsLabel, formatTacticalRating } from '../domain/terminology'
import {
  buildPreviewTacticalOverview,
  buildPreviewTacticalSession,
  REPETITION_SIZE_PRESETS,
  TACTICAL_TRAINING_MODES,
} from '../domain/tacticalPreview'
import {
  describeError,
  desktop,
  desktopAvailable,
  type AcademyExercise,
  type RepetitionCycleDetail,
  type TacticalAcademyOverview,
  type TacticalSessionDetail,
  type TacticalThemeTrack,
  type TacticalTrainingMode,
} from '../infrastructure/desktop'
import { Board } from './Board'

type TacTab = 'modes' | 'tracks' | 'cycles' | 'priorities' | 'sources'

function safeChess(fen?: string | null): Chess {
  try {
    return new Chess(fen || undefined)
  } catch {
    return new Chess()
  }
}

function formatSeconds(sec: number): string {
  const s = Math.max(0, Math.floor(sec))
  const m = Math.floor(s / 60)
  const r = s % 60
  return `${String(m).padStart(2, '0')}:${String(r).padStart(2, '0')}`
}

export function TacticalAcademyView({
  onOpenGameReview,
  onOpenGameBoard,
}: {
  onOpenGameReview?: (gameId: number, ply?: number | null) => void
  onOpenGameBoard?: (gameId: number, ply?: number | null) => void
}) {
  const prefs = useExperiencePreferences()
  const [tab, setTab] = useState<TacTab>('modes')
  const [modality, setModality] = useState<string>('All')
  const [overview, setOverview] = useState<TacticalAcademyOverview | null>(null)
  const [busy, setBusy] = useState(false)
  const [importing, setImporting] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')

  // Trilhas (31 temas)
  const [trackFilter, setTrackFilter] = useState('')
  const [groupFilter, setGroupFilter] = useState('Todos')
  const [selectedTrackSlug, setSelectedTrackSlug] = useState<string>('hanging_piece')

  // Sessão ativa (12 modos)
  const [activeSession, setActiveSession] = useState<TacticalSessionDetail | null>(null)
  const [sessionBoard, setSessionBoard] = useState<Chess>(() => new Chess())
  const [blindInput, setBlindInput] = useState('')
  const [hintShown, setHintShown] = useState(false)
  const [sessionFeedback, setSessionFeedback] = useState<{
    solved: boolean
    text: string
    source: string
    expected: string[]
  } | null>(null)
  const [altVerifyInput, setAltVerifyInput] = useState('')
  const [altVerifyNotice, setAltVerifyNotice] = useState('')
  const [puzzleStartedMs, setPuzzleStartedMs] = useState<number>(() => Date.now())
  const [sessionClockSec, setSessionClockSec] = useState(0)

  // Ciclos de repetição (original)
  const [setName, setSetName] = useState('Meu conjunto tático intensivo')
  const [setRequestedSize, setSetRequestedSize] = useState<number>(50)
  const [setMinRating, setSetMinRating] = useState(800)
  const [setMaxRating, setSetMaxRating] = useState(1900)
  const [setDailyBudget, setSetDailyBudget] = useState(25)
  const [setSources, setSetSources] = useState<string[]>([
    'original_curriculum',
    'lichess_cc0',
    'own_game',
  ])
  const [activeCycle, setActiveCycle] = useState<RepetitionCycleDetail | null>(null)
  const [cycleBoard, setCycleBoard] = useState<Chess>(() => new Chess())
  const [cycleFeedback, setCycleFeedback] = useState<{ solved: boolean; text: string } | null>(null)
  const [cycleHintShown, setCycleHintShown] = useState(false)
  const [cyclePuzzleStartMs, setCyclePuzzleStartMs] = useState<number>(() => Date.now())

  // Importação Lichess CC0 cancelável
  const [lichessMaxPuzzles, setLichessMaxPuzzles] = useState(250)
  const [lichessMinRating, setLichessMinRating] = useState(900)
  const [lichessMaxRating, setLichessMaxRating] = useState(2100)
  const [lichessThemeFilter, setLichessThemeFilter] = useState('')
  const [lichessFilePath, setLichessFilePath] = useState('')

  const timerRef = useRef<number | null>(null)

  const loadOverview = useCallback(async () => {
    setBusy(true)
    setError('')
    try {
      if (desktopAvailable) {
        const data = await desktop.getTacticalAcademyOverview(modality)
        if (data && Array.isArray(data.tracks)) {
          setOverview(data)
        } else {
          setOverview(buildPreviewTacticalOverview())
        }
      } else {
        setOverview((prev) => prev ?? buildPreviewTacticalOverview())
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }, [modality])

  useEffect(() => {
    void loadOverview()
  }, [loadOverview])

  // Cronômetro em tempo real para sessões cronometradas / velocidade
  useEffect(() => {
    if (timerRef.current != null) {
      window.clearInterval(timerRef.current)
      timerRef.current = null
    }
    if (activeSession?.session.status === 'active') {
      timerRef.current = window.setInterval(() => {
        setSessionClockSec((s) => s + 1)
      }, 1000)
    }
    return () => {
      if (timerRef.current != null) {
        window.clearInterval(timerRef.current)
        timerRef.current = null
      }
    }
  }, [activeSession?.session.id, activeSession?.session.status])

  const selectedTrack: TacticalThemeTrack | null = useMemo(() => {
    if (!overview) return null
    return (
      overview.tracks.find((t) => t.slug === selectedTrackSlug) ??
      overview.tracks[0] ??
      null
    )
  }, [overview, selectedTrackSlug])

  const demoBoard = useMemo(
    () => safeChess(selectedTrack?.demoFen),
    [selectedTrack?.demoFen],
  )
  const demoArrow = useMemo(
    () => parseUciArrow(selectedTrack?.demoMoveUci),
    [selectedTrack?.demoMoveUci],
  )

  const trackGroups = useMemo(() => {
    if (!overview) return ['Todos']
    const set = new Set<string>(['Todos'])
    for (const t of overview.tracks) set.add(t.group)
    return Array.from(set)
  }, [overview])

  const filteredTracks = useMemo(() => {
    if (!overview) return []
    const needle = trackFilter.trim().toLowerCase()
    return overview.tracks.filter((t) => {
      if (groupFilter !== 'Todos' && t.group !== groupFilter) return false
      if (!needle) return true
      return (
        t.name.toLowerCase().includes(needle) ||
        t.slug.toLowerCase().includes(needle) ||
        t.group.toLowerCase().includes(needle)
      )
    })
  }, [overview, trackFilter, groupFilter])

  const launchMode = async (mode: TacticalTrainingMode, themeSlug?: string) => {
    if (mode === 'repetition_cycles') {
      setTab('cycles')
      return
    }
    setBusy(true)
    setError('')
    setNotice('')
    setSessionFeedback(null)
    setAltVerifyNotice('')
    setHintShown(false)
    setBlindInput('')
    setSessionClockSec(0)
    try {
      const detail = desktopAvailable
        ? await desktop.startTacticalSession({
            mode,
            themeSlug: themeSlug ?? (mode === 'by_theme' ? selectedTrackSlug : null),
          })
        : buildPreviewTacticalSession(mode, themeSlug)
      setActiveSession(detail)
      setSessionBoard(safeChess(detail.currentExercise?.promptFen))
      setPuzzleStartedMs(Date.now())
      setTab('modes')
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const submitSessionMoves = async (movesUci: string[]) => {
    if (!activeSession || !activeSession.currentExercise || movesUci.length === 0) return
    const ex: AcademyExercise = activeSession.currentExercise
    setBusy(true)
    setError('')
    setAltVerifyNotice('')
    const elapsedMs = Math.max(250, Date.now() - puzzleStartedMs)
    try {
      if (desktopAvailable) {
        const res = await desktop.submitTacticalSessionMove({
          sessionId: activeSession.session.id,
          exerciseId: ex.id,
          playedMovesUci: movesUci,
          hintsUsed: hintShown && activeSession.session.allowHints ? 1 : 0,
          elapsedMs,
          verifyWithSyzygy: true,
        })
        setSessionFeedback({
          solved: res.solved,
          text: res.feedback,
          source: res.validationSource,
          expected: res.expectedLineSan,
        })
        setActiveSession(res.sessionDetail)
        setSessionBoard(safeChess(res.sessionDetail.currentExercise?.promptFen))
        setHintShown(false)
        setBlindInput('')
        setPuzzleStartedMs(Date.now())
        void loadOverview()
      } else {
        const first = movesUci[0]?.toLowerCase() ?? ''
        const solved =
          first === ex.solutionUci[0]?.toLowerCase() ||
          ex.equivalentFirstMoves.some((m) => m.moveUci.toLowerCase() === first)
        setSessionFeedback({
          solved,
          text: solved
            ? 'Correto! Solução confirmada na prévia local.'
            : `Incorreto. Solução esperada: ${ex.solutionSan.join(' ')}`,
          source: solved ? 'primary_solution' : 'rejected',
          expected: ex.solutionSan,
        })
        setActiveSession((prev) =>
          prev
            ? {
                ...prev,
                session: {
                  ...prev.session,
                  completedCount: prev.session.completedCount + 1,
                  solvedCount: prev.session.solvedCount + (solved ? 1 : 0),
                  wrongCount: prev.session.wrongCount + (solved ? 0 : 1),
                  accuracyPct: solved ? 100 : 0,
                  status: 'completed',
                },
                currentExercise: null,
                remainingCount: 0,
                passedMasteryExam: prev.session.mode === 'mastery_exam' ? solved : null,
              }
            : null,
        )
        setOverview((prev) =>
          prev
            ? {
                ...prev,
                profile: {
                  ...prev.profile,
                  novelAttempts: prev.profile.novelAttempts + 1,
                  novelSolved: prev.profile.novelSolved + (solved ? 1 : 0),
                  novelAccuracyPct: solved ? 100 : 0,
                },
              }
            : prev,
        )
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleSessionBoardMove = (from: Square, to: Square, promotion?: Promotion) => {
    if (!activeSession?.currentExercise || activeSession.session.status !== 'active') return
    if (activeSession.session.mode === 'blind_calculation') return
    const uci = `${from}${to}${promotion ?? ''}`
    void submitSessionMoves([uci])
  }

  const handleSessionStatusChange = async (status: 'active' | 'paused' | 'cancelled') => {
    if (!activeSession) return
    if (!desktopAvailable) {
      setActiveSession({
        ...activeSession,
        session: { ...activeSession.session, status },
      })
      return
    }
    setBusy(true)
    try {
      const updated = await desktop.updateTacticalSessionStatus(activeSession.session.id, status)
      setActiveSession(updated)
      void loadOverview()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleVerifyAlternative = async () => {
    if (!activeSession?.currentExercise || !altVerifyInput.trim()) return
    setBusy(true)
    setAltVerifyNotice('')
    try {
      if (desktopAvailable) {
        const res = await desktop.verifyTacticalAlternativeWithEngine(
          activeSession.currentExercise.id,
          altVerifyInput.trim(),
        )
        setAltVerifyNotice(res.explanation)
      } else {
        setAltVerifyNotice(
          prefs.showAdvancedTechnical
            ? 'Auditoria de alternativas equivalentes por Stockfish MultiPV e Tablebases Syzygy executa no aplicativo instalado (Windows/Android).'
            : 'A verificação de lances alternativos com Stockfish funciona no aplicativo instalado para Windows e Android.',
        )
      }
    } catch (err) {
      setAltVerifyNotice(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleCreateRepetitionSet = async () => {
    setBusy(true)
    setError('')
    setNotice('')
    try {
      if (desktopAvailable) {
        const created = await desktop.createRepetitionSet({
          name: setName,
          sourceKinds: setSources,
          minRating: setMinRating,
          maxRating: setMaxRating,
          requestedSize: setRequestedSize,
          dailyBudgetExercises: setDailyBudget,
        })
        setNotice(created.availabilityNote)
        await loadOverview()
        if (created.cycles[0]) {
          const det = await desktop.getRepetitionCycleDetail(created.cycles[0].id)
          setActiveCycle(det)
          setCycleBoard(safeChess(det.currentExercise?.promptFen))
          setCyclePuzzleStartMs(Date.now())
        }
      } else {
        const actual = Math.min(setRequestedSize, 33)
        const previewSet = {
          id: Date.now(),
          name: setName,
          description: 'Conjunto original local',
          sourceKinds: setSources,
          themes: [],
          minRating: setMinRating,
          maxRating: setMaxRating,
          requestedSize: setRequestedSize,
          actualSize: actual,
          dailyBudgetExercises: setDailyBudget,
          availabilityNote:
            actual < setRequestedSize
              ? `Solicitados ${setRequestedSize} exercícios; base local de prévia possui ${actual} posições elegíveis.`
              : `Conjunto criado com ${actual} posições.`,
          cycles: [
            {
              id: 101,
              setId: 1,
              cycleNumber: 1,
              targetDays: Math.max(1, Math.ceil(actual / Math.max(5, setDailyBudget))),
              targetDurationSec: actual * 35,
              status: 'active',
              currentIndex: 0,
              totalExercises: actual,
              solvedCount: 0,
              wrongCount: 0,
              attemptsTotal: 0,
              hintsUsed: 0,
              totalElapsedMs: 0,
              accuracyPct: 0,
              avgSecPerPuzzle: 0,
              retentionDeltaPct: null,
              adaptationNote: `Ciclo 1 calibrado para ${actual} exercícios (~${setDailyBudget}/dia).`,
              startedAtMs: Date.now(),
              finishedAtMs: null,
            },
          ],
          createdAtMs: Date.now(),
        }
        setOverview((prev) =>
          prev ? { ...prev, repetitionSets: [previewSet, ...prev.repetitionSets] } : prev,
        )
        setNotice(previewSet.availabilityNote)
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleOpenCycle = async (cycleId: number) => {
    if (!desktopAvailable) return
    setBusy(true)
    setError('')
    setCycleFeedback(null)
    setCycleHintShown(false)
    try {
      const det = await desktop.getRepetitionCycleDetail(cycleId)
      setActiveCycle(det)
      setCycleBoard(safeChess(det.currentExercise?.promptFen))
      setCyclePuzzleStartMs(Date.now())
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleStartNextCycle = async (setId: number) => {
    if (!desktopAvailable) return
    setBusy(true)
    setError('')
    setCycleFeedback(null)
    try {
      const det = await desktop.startNextRepetitionCycle(setId)
      setActiveCycle(det)
      setCycleBoard(safeChess(det.currentExercise?.promptFen))
      setCyclePuzzleStartMs(Date.now())
      void loadOverview()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleCycleBoardMove = async (from: Square, to: Square, promotion?: Promotion) => {
    if (!activeCycle?.currentExercise || activeCycle.cycle.status !== 'active' || !desktopAvailable) {
      return
    }
    const uci = `${from}${to}${promotion ?? ''}`
    const elapsedMs = Math.max(250, Date.now() - cyclePuzzleStartMs)
    setBusy(true)
    setError('')
    try {
      const res = await desktop.submitRepetitionCycleAttempt({
        cycleId: activeCycle.cycle.id,
        exerciseId: activeCycle.currentExercise.id,
        playedMovesUci: [uci],
        hintsUsed: cycleHintShown ? 1 : 0,
        elapsedMs,
      })
      setCycleFeedback({ solved: res.solved, text: res.feedback })
      setActiveCycle(res.detail)
      setCycleBoard(safeChess(res.detail.currentExercise?.promptFen))
      setCycleHintShown(false)
      setCyclePuzzleStartMs(Date.now())
      void loadOverview()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleToggleOfflinePack = async (packId: string, installed: boolean) => {
    setBusy(true)
    setError('')
    setNotice('')
    try {
      if (desktopAvailable) {
        if (installed) {
          const removed = await desktop.uninstallOfflineTacticalPack(packId)
          setNotice(`Pacote '${packId}' removido (${removed} exercícios liberados do armazenamento).`)
        } else {
          const added = await desktop.installOfflineTacticalPack(packId)
          setNotice(`Pacote '${packId}' instalado offline (${added} exercícios verificados adicionados).`)
        }
        await loadOverview()
      } else {
        setOverview((prev) =>
          prev
            ? {
                ...prev,
                offlinePacks: prev.offlinePacks.map((p) =>
                  p.packId === packId ? { ...p, isInstalled: !installed } : p,
                ),
              }
            : prev,
        )
        setNotice(`Pacote '${packId}' ${installed ? 'removido' : 'instalado'} na prévia local.`)
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleImportLichessSubset = async () => {
    if (!desktopAvailable) {
      setNotice('Importação streaming da base Lichess CC0 (.csv / .csv.zst) requer o aplicativo nativo Windows ou Android.')
      return
    }
    setImporting(true)
    setError('')
    setNotice('')
    try {
      const themes = lichessThemeFilter
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean)
      const rep = await desktop.importTacticalLichessSubsetCancelable({
        minRating: lichessMinRating,
        maxRating: lichessMaxRating,
        themes,
        maxPuzzles: lichessMaxPuzzles,
        maxScanRows: Math.max(25_000, lichessMaxPuzzles * 250),
      })
      setNotice(
        `Importação Lichess CC0 (${rep.status}): ${rep.importedRows} puzzles importados e indexados (de ${rep.scannedRows} linhas lidas em streaming).`,
      )
      await loadOverview()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setImporting(false)
    }
  }

  const handleImportLichessFile = async () => {
    if (!desktopAvailable || !lichessFilePath.trim()) return
    setImporting(true)
    setError('')
    setNotice('')
    try {
      const themes = lichessThemeFilter
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean)
      const rep = await desktop.importTacticalLichessFileCancelable(lichessFilePath.trim(), {
        minRating: lichessMinRating,
        maxRating: lichessMaxRating,
        themes,
        maxPuzzles: lichessMaxPuzzles,
        maxScanRows: Math.max(50_000, lichessMaxPuzzles * 300),
      })
      setNotice(
        `Arquivo local (${rep.status}): ${rep.importedRows} puzzles CC0 importados e indexados (${rep.invalidRows} inválidos isolados).`,
      )
      await loadOverview()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setImporting(false)
    }
  }

  const handleGenerateOwnGameTactics = async () => {
    if (!desktopAvailable) {
      setNotice('A geração de exercícios das suas próprias partidas analisadas funciona no aplicativo instalado.')
      return
    }
    setBusy(true)
    setError('')
    setNotice('')
    try {
      const audit = await desktop.generateOwnGameExercises(120)
      setNotice(
        `Gerador 7 critérios: ${audit.generatedOrUpdated} exercício(s) válido(s) extraído(s) de ${audit.candidatesScanned} erros analisados.`,
      )
      await loadOverview()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const profile = overview?.profile
  const totalTacticalAttempts = (profile?.novelAttempts ?? 0) + (profile?.knownAttempts ?? 0)
  const ratingView = formatTacticalRating(
    profile?.tacticalRating,
    profile?.ratingRd,
    totalTacticalAttempts,
    prefs.showAdvancedTechnical,
  )

  return (
    <div className="edu-body-stack" aria-label="Academia de Táticas">
      {/* Faixa de indicadores táticos (Modo Simples vs. Modo Avançado) */}
      <section className="panel" aria-label="Indicadores de desempenho tático">
        <div className="panel-body tac-kpi-grid">
          <div className="edu-pillar">
            <span>{ratingView.label}</span>
            <strong>{ratingView.valueText}</strong>
            <small>{ratingView.subtitle}</small>
          </div>
          <div className="edu-pillar">
            <span>Posições inéditas</span>
            <strong>
              {profile?.novelAccuracyPct != null ? `${profile.novelAccuracyPct}%` : '—'}
            </strong>
            <small>
              {profile ? `${profile.novelSolved}/${profile.novelAttempts}` : '0/0'} ·{' '}
              {profile?.novelAvgSec != null ? `${profile.novelAvgSec}s/pos` : 'sem amostras'}
            </small>
          </div>
          <div className="edu-pillar">
            <span>Posições já vistas</span>
            <strong>
              {profile?.knownAccuracyPct != null ? `${profile.knownAccuracyPct}%` : '—'}
            </strong>
            <small>
              {profile ? `${profile.knownSolved}/${profile.knownAttempts}` : '0/0'} ·{' '}
              {profile?.knownAvgSec != null ? `${profile.knownAvgSec}s/pos` : 'revisões e ciclos'}
            </small>
          </div>
          <div className="edu-pillar">
            <span>Melhor sequência sem dicas</span>
            <strong>{profile ? `${profile.bestNoHintStreak}` : '0'}</strong>
            <small>
              {overview
                ? `${overview.totalExercises} exercícios · ${formatSpacedReviewsLabel(overview.dueReviewsCount, prefs.showAdvancedTechnical)}`
                : '—'}
            </small>
          </div>
        </div>
        {profile && prefs.showAdvancedTechnical && (
          <p className="tac-separation-note">{profile.separationNote}</p>
        )}
      </section>

      {/* Navegação interna da Academia de Táticas */}
      <div className="edu-tabbar" role="tablist" aria-label="Seções de Táticas">
        <button type="button" role="tab" aria-selected={tab === 'modes'} className={tab === 'modes' ? 'control accent' : 'control subtle'} onClick={() => setTab('modes')}>
          <Swords size={15} /> Treinar agora
        </button>
        <button type="button" role="tab" aria-selected={tab === 'tracks'} className={tab === 'tracks' ? 'control accent' : 'control subtle'} onClick={() => setTab('tracks')}>
          <BookOpen size={15} /> Aprender por tema ({overview?.tracks.length ?? 31})
        </button>
        <button type="button" role="tab" aria-selected={tab === 'cycles'} className={tab === 'cycles' ? 'control accent' : 'control subtle'} onClick={() => setTab('cycles')}>
          <Repeat size={15} /> Ciclos de repetição ({overview?.repetitionSets.length ?? 0})
        </button>
        <button type="button" role="tab" aria-selected={tab === 'priorities'} className={tab === 'priorities' ? 'control accent' : 'control subtle'} onClick={() => setTab('priorities')}>
          <Target size={15} /> Meus erros
        </button>
        <button type="button" role="tab" aria-selected={tab === 'sources'} className={tab === 'sources' ? 'control accent' : 'control subtle'} onClick={() => setTab('sources')}>
          <CloudDownload size={15} /> Pacotes offline e Lichess
        </button>
      </div>

      {error && <p className="feedback error" role="alert">{error}</p>}
      {notice && <p className="feedback" role="status">{notice}</p>}

      {/* ABA 1: 12 MODOS + PLAYER DE SESSÃO */}
      {tab === 'modes' && (
        <section className="edu-body-stack" aria-label="Modos de treinamento tático">
          {activeSession ? (
            <div className="edu-lesson-grid">
              <section className="panel">
                <header className="panel-heading">
                  <div className="panel-title">
                    <span className="panel-symbol"><Flame size={18} /></span>
                    <div>
                      <h2>{activeSession.session.title}</h2>
                      <p>
                        Progresso: {activeSession.session.completedCount}/{activeSession.session.targetCount} ·
                        Precisão: {activeSession.session.accuracyPct}% ·
                        {activeSession.session.allowHints ? ' Dicas liberadas' : ' Sem dicas'}
                        {activeSession.session.onlyUnseen ? ' · Somente inéditas' : ''}
                      </p>
                    </div>
                  </div>
                  <div className="row wrap">
                    {activeSession.session.timeLimitSec > 0 && (
                      <span className="edu-pill retention">
                        <Clock size={13} />{' '}
                        {formatSeconds(activeSession.session.timeLimitSec - sessionClockSec)}
                      </span>
                    )}
                    {activeSession.session.livesLimit > 0 && (
                      <span className="edu-pill">
                        <Heart size={13} /> {activeSession.session.livesRemaining}/{activeSession.session.livesLimit}
                      </span>
                    )}
                    {activeSession.session.status === 'active' ? (
                      <button type="button" className="control subtle compact" onClick={() => void handleSessionStatusChange('paused')}>
                        <Pause size={13} /> Pausar
                      </button>
                    ) : activeSession.session.status === 'paused' ? (
                      <button type="button" className="control accent compact" onClick={() => void handleSessionStatusChange('active')}>
                        <Play size={13} /> Retomar
                      </button>
                    ) : null}
                    <button type="button" className="control subtle compact" onClick={() => setActiveSession(null)}>
                      Trocar modo
                    </button>
                  </div>
                </header>

                <div className="panel-body edu-body-stack">
                  {activeSession.currentExercise && activeSession.session.status === 'active' ? (
                    <>
                      <div className="row wrap">
                        <strong>{activeSession.currentExercise.title}</strong>
                        <span className="edu-pill">Rating {activeSession.currentExercise.difficultyRating}</span>
                        <span className="edu-pill">{activeSession.currentExercise.sourceLicense}</span>
                        {activeSession.currentExercise.sourceGameId != null && (
                          <button
                            type="button"
                            className="control accent compact"
                            onClick={() =>
                              (onOpenGameReview ?? onOpenGameBoard)?.(
                                activeSession.currentExercise!.sourceGameId!,
                                activeSession.currentExercise!.sourcePly,
                              )
                            }
                          >
                            <ExternalLink size={13} /> Abrir partida original (lance {activeSession.currentExercise.sourcePly ?? 1})
                          </button>
                        )}
                      </div>
                      <p className="muted">{activeSession.currentExercise.objective}</p>

                      <div className="tac-board-wrap">
                        <Board
                          position={sessionBoard}
                          flipped={activeSession.currentExercise.playerColor === 'black'}
                          editable={activeSession.session.mode !== 'blind_calculation' && !busy}
                          onMove={handleSessionBoardMove}
                        />
                      </div>

                      {activeSession.session.mode === 'blind_calculation' ? (
                        <div className="edu-body-stack">
                          <label className="muted" htmlFor="tac-blind-seq">
                            <EyeOff size={14} /> Cálculo profundo sem mover peças — informe a sequência UCI completa (ex.: <code>e2e8 c8e8 e1e8</code>):
                          </label>
                          <div className="row wrap">
                            <input
                              id="tac-blind-seq"
                              className="tac-text-input"
                              value={blindInput}
                              onChange={(e) => setBlindInput(e.target.value)}
                              placeholder="Ex.: e2e8 c8e8 e1e8"
                            />
                            <button
                              type="button"
                              className="control accent"
                              disabled={busy || !blindInput.trim()}
                              onClick={() =>
                                void submitSessionMoves(
                                  blindInput.trim().split(/\s+/).filter(Boolean),
                                )
                              }
                            >
                              Validar cálculo
                            </button>
                          </div>
                        </div>
                      ) : (
                        <p className="muted">
                          Jogue diretamente no tabuleiro ({activeSession.currentExercise.playerColor === 'white' ? 'Brancas' : 'Pretas'}). Alternativas equivalentes, mates em 1 legais e tablebases Syzygy são aceitos automaticamente.
                        </p>
                      )}

                      {activeSession.session.allowHints && activeSession.currentExercise.hintText && (
                        <div>
                          {!hintShown ? (
                            <button type="button" className="control subtle compact" onClick={() => setHintShown(true)}>
                              <HelpCircle size={14} /> Ver dica
                            </button>
                          ) : (
                            <p className="edu-hint-box"><strong>Dica:</strong> {activeSession.currentExercise.hintText}</p>
                          )}
                        </div>
                      )}
                    </>
                  ) : activeSession.session.status === 'paused' ? (
                    <div className="edu-empty">
                      <Pause size={18} />
                      <div>
                        <strong>Sessão pausada com segurança.</strong>
                        <p className="muted">Seu progresso foi persistido no SQLite; retome quando quiser.</p>
                      </div>
                    </div>
                  ) : (
                    <div className="edu-body-stack">
                      <div className="feedback" role="status">
                        <CheckCircle2 size={16} />{' '}
                        <strong>
                          Sessão concluída! {activeSession.session.solvedCount}/{activeSession.session.completedCount} acertos ({activeSession.session.accuracyPct}%).
                        </strong>
                        {activeSession.passedMasteryExam != null && (
                          <p>
                            Resultado da Prova de Domínio (posições inéditas, sem dicas):{' '}
                            <strong>{activeSession.passedMasteryExam ? 'APROVADO (>= 80%)' : 'NÃO APROVADO (< 80%)'}</strong>
                          </p>
                        )}
                      </div>
                      <button
                        type="button"
                        className="control accent"
                        onClick={() =>
                          void launchMode(
                            activeSession.session.mode as TacticalTrainingMode,
                            activeSession.session.themeSlug || undefined,
                          )
                        }
                      >
                        <RefreshCw size={14} /> Nova sessão neste modo
                      </button>
                    </div>
                  )}
                </div>
              </section>

              <aside className="edu-practice-column">
                {sessionFeedback && (
                  <section className={sessionFeedback.solved ? 'panel' : 'panel'}>
                    <div className="panel-body edu-body-stack">
                      <div className={sessionFeedback.solved ? 'feedback' : 'feedback error'}>
                        <strong>{sessionFeedback.text}</strong>
                        <p>
                          Origem da validação: <code>{sessionFeedback.source}</code> · Linha principal:{' '}
                          <strong>{sessionFeedback.expected.join(' ')}</strong>
                        </p>
                      </div>
                    </div>
                  </section>
                )}

                {activeSession.currentExercise && (
                  <section className="panel" aria-label="Auditoria de lance alternativo">
                    <header className="panel-heading">
                      <div className="panel-title">
                        <span className="panel-symbol"><Cpu size={17} /></span>
                        <div>
                          <h3>Auditar alternativa equivalente</h3>
                          <p>Verifica por regras, Syzygy e Stockfish MultiPV (ΔW ≤ 2%)</p>
                        </div>
                      </div>
                    </header>
                    <div className="panel-body edu-body-stack">
                      <div className="row wrap">
                        <input
                          className="tac-text-input"
                          value={altVerifyInput}
                          onChange={(e) => setAltVerifyInput(e.target.value)}
                          placeholder="Lance UCI (ex.: e6f6)"
                          aria-label="Lance alternativo UCI"
                        />
                        <button
                          type="button"
                          className="control subtle compact"
                          disabled={busy || !altVerifyInput.trim()}
                          onClick={handleVerifyAlternative}
                        >
                          Verificar
                        </button>
                      </div>
                      {altVerifyNotice && <p className="muted">{altVerifyNotice}</p>}
                    </div>
                  </section>
                )}
              </aside>
            </div>
          ) : (
            <div className="tac-modes-grid">
              {TACTICAL_TRAINING_MODES.map((m) => (
                <article key={m.mode} className="panel tac-mode-card">
                  <header className="panel-heading">
                    <div>
                      <span className="edu-pill">{m.badge}</span>
                      <h3>{m.label}</h3>
                    </div>
                  </header>
                  <div className="panel-body edu-body-stack">
                    <p className="muted">{m.description}</p>
                    <button
                      type="button"
                      className="control accent compact"
                      disabled={busy}
                      onClick={() => void launchMode(m.mode)}
                    >
                      <Play size={14} /> Iniciar modo
                    </button>
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>
      )}

      {/* ABA 2: TRILHAS TÁTICAS (31 TEMAS) */}
      {tab === 'tracks' && (
        <section className="tac-tracks-layout" aria-label="Currículo tático de 31 trilhas">
          <div className="panel tac-track-sidebar">
            <div className="panel-body edu-body-stack">
              <input
                className="tac-text-input"
                value={trackFilter}
                onChange={(e) => setTrackFilter(e.target.value)}
                placeholder="Buscar tema (ex.: garfo, zugzwang, mate)…"
                aria-label="Filtrar temas táticos"
              />
              <div className="row wrap">
                {trackGroups.map((g) => (
                  <button
                    key={g}
                    type="button"
                    className={groupFilter === g ? 'control accent compact' : 'control subtle compact'}
                    onClick={() => setGroupFilter(g)}
                  >
                    {g}
                  </button>
                ))}
              </div>
              <div className="tac-track-list">
                {filteredTracks.map((t) => (
                  <button
                    key={t.slug}
                    type="button"
                    className={selectedTrack?.slug === t.slug ? 'edu-lesson-row active-track' : 'edu-lesson-row'}
                    onClick={() => setSelectedTrackSlug(t.slug)}
                  >
                    <div className="edu-lesson-row-main">
                      <strong>{t.name}</strong>
                      <small className="muted">
                        {t.group} · {t.difficultyTier} · {t.totalExercises} ex.
                      </small>
                    </div>
                    {t.solvedRatePct != null && (
                      <span className="edu-pill verified">{t.solvedRatePct}%</span>
                    )}
                  </button>
                ))}
              </div>
            </div>
          </div>

          {selectedTrack && (
            <article className="panel">
              <header className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol"><Layers size={18} /></span>
                  <div>
                    <div className="row wrap">
                      <span className="edu-pill">{selectedTrack.group}</span>
                      <span className="edu-pill">{selectedTrack.difficultyTier}</span>
                      <span className="edu-pill verified">{selectedTrack.totalExercises} exercícios locais</span>
                    </div>
                    <h2>{selectedTrack.name}</h2>
                  </div>
                </div>
                <button
                  type="button"
                  className="control accent"
                  disabled={busy}
                  onClick={() => void launchMode('by_theme', selectedTrack.slug)}
                >
                  <Play size={15} /> Treinar este tema
                </button>
              </header>

              <div className="panel-body edu-body-stack">
                <div className="edu-prose">
                  {selectedTrack.introLessonMd.split('\n\n').map((p, i) =>
                    p.startsWith('## ') ? (
                      <h4 key={i}>{p.replace(/^##\s+/, '')}</h4>
                    ) : (
                      <p key={i}>{p.replace(/\*\*/g, '')}</p>
                    ),
                  )}
                </div>

                <div>
                  <h3>Checklist prático</h3>
                  <ul className="edu-bullet-list">
                    {selectedTrack.checklist.map((item, idx) => (
                      <li key={idx}>{item}</li>
                    ))}
                  </ul>
                </div>

                <div>
                  <h3>Demonstração interativa verificada ({selectedTrack.demoMoveSan})</h3>
                  <div className="edu-diagram-box">
                    <div className="edu-mini-board">
                      <Board
                        position={demoBoard}
                        flipped={false}
                        editable={false}
                        engineArrow={demoArrow}
                        onMove={() => {}}
                      />
                    </div>
                    <div className="edu-diagram-caption">
                      <strong>Lance modelo: {selectedTrack.demoMoveSan}</strong>
                      <p>{selectedTrack.demoCaption}</p>
                      <small className="muted">
                        Tags Lichess CC0 mapeadas: {selectedTrack.lichessTags.join(', ')}
                      </small>
                    </div>
                  </div>
                </div>

                <div className="edu-mastery-grid">
                  <div className="edu-pillar"><span>Básico (&lt;1200)</span><strong>{selectedTrack.basicCount}</strong></div>
                  <div className="edu-pillar"><span>Intermediário</span><strong>{selectedTrack.intermediateCount}</strong></div>
                  <div className="edu-pillar"><span>Avançado</span><strong>{selectedTrack.advancedCount}</strong></div>
                  <div className="edu-pillar"><span>Competitivo (1850+)</span><strong>{selectedTrack.competitiveCount}</strong></div>
                </div>
              </div>
            </article>
          )}
        </section>
      )}

      {/* ABA 3: CICLOS DE REPETIÇÃO INTENSIVA (ORIGINAL) */}
      {tab === 'cycles' && (
        <section className="edu-body-stack" aria-label="Ciclos de repetição intensiva">
          <div className="edu-advisory-banner" role="note">
            <Repeat size={16} />
            <div>
              <strong>Ciclos de Repetição Intensiva (Original ChessForge):</strong> inspirado no princípio pedagógico de repetição em ciclos progressivamente mais rápidos, utilizando apenas conjuntos criados pelo usuário com posições abertas (Lichess CC0), autorais ChessForge ou extraídas das próprias partidas — nunca copiando seleções comerciais protegidas.
            </div>
          </div>

          {activeCycle ? (
            <section className="panel">
              <header className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol"><Repeat size={18} /></span>
                  <div>
                    <h2>
                      {activeCycle.set.name} · Ciclo {activeCycle.cycle.cycleNumber}
                    </h2>
                    <p>
                      {activeCycle.cycle.currentIndex}/{activeCycle.cycle.totalExercises} concluídos ·
                      Meta: {activeCycle.cycle.targetDays} dia(s) ·
                      Precisão: {activeCycle.cycle.accuracyPct}% ·
                      Média: {activeCycle.cycle.avgSecPerPuzzle}s/ex.
                      {activeCycle.cycle.retentionDeltaPct != null &&
                        ` · Delta retenção: ${activeCycle.cycle.retentionDeltaPct >= 0 ? '+' : ''}${activeCycle.cycle.retentionDeltaPct}%`}
                    </p>
                  </div>
                </div>
                <button type="button" className="control subtle compact" onClick={() => setActiveCycle(null)}>
                  Voltar aos conjuntos
                </button>
              </header>

              <div className="panel-body edu-body-stack">
                <p className="muted">{activeCycle.cycle.adaptationNote}</p>
                {activeCycle.currentExercise && activeCycle.cycle.status === 'active' ? (
                  <>
                    <div className="row wrap">
                      <strong>{activeCycle.currentExercise.title}</strong>
                      <span className={activeCycle.isKnownPosition ? 'edu-pill retention' : 'edu-pill verified'}>
                        {activeCycle.isKnownPosition
                          ? 'Posição conhecida (reconhecimento)'
                          : 'Posição inédita (1ª tentativa)'}
                      </span>
                    </div>
                    <div className="tac-board-wrap">
                      <Board
                        position={cycleBoard}
                        flipped={activeCycle.currentExercise.playerColor === 'black'}
                        editable={!busy}
                        onMove={(f, t, p) => void handleCycleBoardMove(f, t, p)}
                      />
                    </div>
                    {activeCycle.currentExercise.hintText && (
                      <div>
                        {!cycleHintShown ? (
                          <button type="button" className="control subtle compact" onClick={() => setCycleHintShown(true)}>
                            <HelpCircle size={14} /> Mostrar dica
                          </button>
                        ) : (
                          <p className="edu-hint-box">{activeCycle.currentExercise.hintText}</p>
                        )}
                      </div>
                    )}
                    {cycleFeedback && (
                      <p className={cycleFeedback.solved ? 'feedback' : 'feedback error'}>
                        {cycleFeedback.text}
                      </p>
                    )}
                  </>
                ) : (
                  <div className="edu-body-stack">
                    <p className="feedback">
                      Ciclo {activeCycle.cycle.cycleNumber} concluído com {activeCycle.cycle.accuracyPct}% de precisão ({activeCycle.cycle.solvedCount}/{activeCycle.cycle.totalExercises})!
                    </p>
                    <button
                      type="button"
                      className="control accent"
                      disabled={busy}
                      onClick={() => void handleStartNextCycle(activeCycle.set.id)}
                    >
                      <Play size={15} /> Iniciar Ciclo {activeCycle.cycle.cycleNumber + 1} (adaptado mais rápido)
                    </button>
                  </div>
                )}
              </div>
            </section>
          ) : (
            <>
              <section className="panel" aria-label="Criar conjunto de repetição intensiva">
                <header className="panel-heading">
                  <div>
                    <h3>Criar conjunto próprio de repetição</h3>
                    <p>Configure tamanho (50, 100, 200, 300, 500+), origens e orçamento diário realista</p>
                  </div>
                </header>
                <div className="panel-body edu-body-stack">
                  <div className="tac-form-grid">
                    <label>
                      Nome do conjunto
                      <input className="tac-text-input" value={setName} onChange={(e) => setSetName(e.target.value)} />
                    </label>
                    <label>
                      Rating mínimo
                      <input type="number" className="tac-text-input" value={setMinRating} onChange={(e) => setSetMinRating(Number(e.target.value) || 600)} />
                    </label>
                    <label>
                      Rating máximo
                      <input type="number" className="tac-text-input" value={setMaxRating} onChange={(e) => setSetMaxRating(Number(e.target.value) || 2600)} />
                    </label>
                    <label>
                      Orçamento diário (ex./dia)
                      <input type="number" className="tac-text-input" value={setDailyBudget} onChange={(e) => setSetDailyBudget(Number(e.target.value) || 25)} />
                    </label>
                  </div>

                  <div className="row wrap">
                    <span className="muted">Tamanho do conjunto:</span>
                    {REPETITION_SIZE_PRESETS.map((sz) => (
                      <button
                        key={sz}
                        type="button"
                        className={setRequestedSize === sz ? 'control accent compact' : 'control subtle compact'}
                        onClick={() => setSetRequestedSize(sz)}
                      >
                        {sz} exercícios
                      </button>
                    ))}
                  </div>

                  <div className="row wrap">
                    <span className="muted">Origens permitidas:</span>
                    {[
                      { id: 'original_curriculum', label: 'Autorais ChessForge' },
                      { id: 'lichess_cc0', label: 'Base Lichess CC0' },
                      { id: 'own_game', label: 'Próprias partidas' },
                    ].map((s) => (
                      <label key={s.id} className="tac-check-pill">
                        <input
                          type="checkbox"
                          checked={setSources.includes(s.id)}
                          onChange={(e) =>
                            setSetSources((prev) =>
                              e.target.checked
                                ? [...prev, s.id]
                                : prev.filter((x) => x !== s.id),
                            )
                          }
                        />
                        {s.label}
                      </label>
                    ))}
                  </div>

                  <div>
                    <button
                      type="button"
                      className="control accent"
                      disabled={busy || !setName.trim() || setSources.length === 0}
                      onClick={handleCreateRepetitionSet}
                    >
                      <Repeat size={15} /> Criar conjunto e iniciar Ciclo 1
                    </button>
                  </div>
                </div>
              </section>

              <div className="edu-course-grid">
                {(overview?.repetitionSets ?? []).map((set) => {
                  const latest = set.cycles[set.cycles.length - 1]
                  return (
                    <article key={set.id} className="panel">
                      <header className="panel-heading">
                        <div>
                          <span className="edu-pill">{set.actualSize} exercícios</span>
                          <h3>{set.name}</h3>
                        </div>
                        {desktopAvailable && (
                          <button
                            type="button"
                            className="icon-button"
                            aria-label={`Excluir conjunto ${set.name}`}
                            onClick={async () => {
                              await desktop.deleteRepetitionSet(set.id)
                              void loadOverview()
                            }}
                          >
                            <Trash2 size={15} />
                          </button>
                        )}
                      </header>
                      <div className="panel-body edu-body-stack">
                        <p className="muted">{set.availabilityNote}</p>
                        {set.cycles.map((c) => (
                          <div key={c.id} className="edu-variant-card">
                            <div className="row wrap">
                              <strong>Ciclo {c.cycleNumber}</strong>
                              <span className="edu-pill">{c.status}</span>
                              <span className="edu-pill">Meta: {c.targetDays}d</span>
                              <span className="edu-pill verified">{c.accuracyPct}% ({c.solvedCount}/{c.totalExercises})</span>
                            </div>
                            <small className="muted">{c.adaptationNote}</small>
                          </div>
                        ))}
                        <div className="row wrap">
                          {latest && latest.status === 'active' ? (
                            <button
                              type="button"
                              className="control accent compact"
                              onClick={() => void handleOpenCycle(latest.id)}
                            >
                              <Play size={14} /> Continuar Ciclo {latest.cycleNumber}
                            </button>
                          ) : (
                            <button
                              type="button"
                              className="control accent compact"
                              onClick={() => void handleStartNextCycle(set.id)}
                            >
                              <Play size={14} /> Iniciar próximo ciclo mais rápido
                            </button>
                          )}
                        </div>
                      </div>
                    </article>
                  )
                })}
              </div>
            </>
          )}
        </section>
      )}

      {/* ABA 4: PRIORIDADES DAS PRÓPRIAS PARTIDAS */}
      {tab === 'priorities' && (
        <section className="edu-body-stack" aria-label="Temas táticos prioritários das suas partidas">
          <div className="panel">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><Activity size={18} /></span>
                <div>
                  <h2>Prioridades táticas baseadas nas suas partidas reais</h2>
                  <p>Combina modalidade, frequência de erros (com encolhimento de amostra pequena), gravidade ΔW e dificuldade nos treinos.</p>
                </div>
              </div>
              <div className="row wrap">
                {['All', 'Classical', 'Rapid', 'Blitz'].map((mod) => (
                  <button
                    key={mod}
                    type="button"
                    className={modality === mod ? 'control accent compact' : 'control subtle compact'}
                    onClick={() => setModality(mod)}
                  >
                    {mod === 'All' ? 'Todas' : mod}
                  </button>
                ))}
                <button
                  type="button"
                  className="control accent compact"
                  disabled={busy}
                  onClick={handleGenerateOwnGameTactics}
                >
                  <Sparkles size={14} /> Gerar exercícios das minhas partidas
                </button>
              </div>
            </header>

            <div className="panel-body edu-body-stack">
              {(overview?.priorityThemes ?? []).length === 0 ? (
                <p className="muted">
                  Nenhuma prioridade tática diagnosticada nesta modalidade ainda. Sincronize suas partidas do Chess.com/Lichess, execute a análise Stockfish em Revisões e clique em &quot;Gerar exercícios das minhas partidas&quot;.
                </p>
              ) : (
                <div className="edu-lesson-list">
                  {overview!.priorityThemes.map((pt) => (
                    <div key={pt.themeSlug} className="edu-variant-card">
                      <div className="row wrap">
                        <strong>{pt.themeName}</strong>
                        <span className="edu-pill verified">Prioridade {pt.priorityScore}</span>
                        <span className="edu-pill">{pt.errorCount} erro(s)</span>
                        <span className="edu-pill">ΔW médio {pt.avgWinPctLoss}%</span>
                        {pt.sampleWarning && <span className="edu-pill retention">{pt.sampleWarning}</span>}
                      </div>
                      <p className="muted">{pt.rationale}</p>
                      <div className="row wrap">
                        <button
                          type="button"
                          className="control accent compact"
                          onClick={() => void launchMode('by_theme', pt.themeSlug)}
                        >
                          <Play size={13} /> Treinar {pt.themeName} ({pt.availableExercises} ex.)
                        </button>
                        {pt.sampleGameIds[0] != null && (onOpenGameReview || onOpenGameBoard) && (
                          <button
                            type="button"
                            className="control subtle compact"
                            onClick={() => (onOpenGameReview ?? onOpenGameBoard)?.(pt.sampleGameIds[0]!, null)}
                          >
                            <ExternalLink size={13} /> Abrir partida original (#{pt.sampleGameIds[0]})
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </section>
      )}

      {/* ABA 5: BASE LICHESS CC0 & PACOTES OFFLINE */}
      {tab === 'sources' && (
        <section className="edu-body-stack" aria-label="Base Lichess CC0 e Pacotes Offline">
          <div className="edu-advisory-banner" role="note">
            <Shield size={16} />
            <div>
              <strong>Armazenamento otimizado para Windows e Android:</strong> {overview?.storageNote} Licença oficial da base aberta:{' '}
              <strong>Lichess Puzzle Database (CC0-1.0)</strong> — o 1º lance de cada registro (`Moves[0]`) é sempre aplicado ao FEN antes da exibição.
            </div>
          </div>

          <section className="panel">
            <header className="panel-heading">
              <div>
                <h3>Pacotes táticos offline opcionais (Android & Windows)</h3>
                <p>Instale ou remova conjuntos compactos sob demanda sem baixar milhões de registros</p>
              </div>
            </header>
            <div className="panel-body edu-course-grid">
              {(overview?.offlinePacks ?? []).map((pack) => (
                <article key={pack.packId} className="edu-variant-card">
                  <div className="row wrap">
                    {pack.isInstalled ? <PackageCheck size={16} /> : <PackagePlus size={16} />}
                    <strong>{pack.title}</strong>
                  </div>
                  <p className="muted">{pack.description}</p>
                  <small className="muted">
                    {pack.targetLevel} · {pack.exerciseCount} exercícios · ~{formatBytes(pack.approxBytes)} · {pack.license}
                  </small>
                  <div className="row wrap">
                    <button
                      type="button"
                      className={pack.isInstalled ? 'control subtle compact' : 'control accent compact'}
                      disabled={busy}
                      onClick={() => void handleToggleOfflinePack(pack.packId, pack.isInstalled)}
                    >
                      {pack.isInstalled ? 'Remover pacote (liberar espaço)' : 'Instalar pacote offline'}
                    </button>
                  </div>
                </article>
              ))}
            </div>
          </section>

          <section className="panel">
            <header className="panel-heading">
              <div>
                <h3>Importação streaming cancelável — Lichess CC0 (.csv / .csv.zst)</h3>
                <p>Processamento linha a linha em memória constante com indexação incremental de temas</p>
              </div>
            </header>
            <div className="panel-body edu-body-stack">
              <div className="tac-form-grid">
                <label>
                  Cota máxima de puzzles
                  <input type="number" className="tac-text-input" value={lichessMaxPuzzles} onChange={(e) => setLichessMaxPuzzles(Number(e.target.value) || 250)} />
                </label>
                <label>
                  Rating mínimo
                  <input type="number" className="tac-text-input" value={lichessMinRating} onChange={(e) => setLichessMinRating(Number(e.target.value) || 800)} />
                </label>
                <label>
                  Rating máximo
                  <input type="number" className="tac-text-input" value={lichessMaxRating} onChange={(e) => setLichessMaxRating(Number(e.target.value) || 2200)} />
                </label>
                <label>
                  Temas Lichess (vírgula, opcional)
                  <input className="tac-text-input" value={lichessThemeFilter} onChange={(e) => setLichessThemeFilter(e.target.value)} placeholder="ex.: fork, pin, endgame" />
                </label>
              </div>

              <div className="row wrap">
                <button
                  type="button"
                  className="control accent"
                  disabled={importing}
                  onClick={handleImportLichessSubset}
                >
                  <CloudDownload size={15} /> {importing ? 'Importando streaming…' : `Baixar subconjunto Lichess CC0 (${lichessMaxPuzzles})`}
                </button>
                {importing && (
                  <button
                    type="button"
                    className="control subtle"
                    onClick={() => void desktop.cancelTacticalImport()}
                  >
                    <StopIcon size={14} /> Cancelar importação (preserva lotes)
                  </button>
                )}
              </div>

              <div className="row wrap">
                <input
                  className="tac-text-input"
                  value={lichessFilePath}
                  onChange={(e) => setLichessFilePath(e.target.value)}
                  placeholder="Caminho de arquivo local .csv ou .csv.zst (Lichess Puzzle Database)"
                  aria-label="Caminho do arquivo local Lichess CSV ou ZST"
                />
                <button
                  type="button"
                  className="control subtle"
                  disabled={importing || !lichessFilePath.trim()}
                  onClick={handleImportLichessFile}
                >
                  <FileUp size={15} /> Importar arquivo local
                </button>
              </div>
            </div>
          </section>
        </section>
      )}
    </div>
  )
}
