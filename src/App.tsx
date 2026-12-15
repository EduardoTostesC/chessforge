import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { ArrowDownUp, Check, ChevronRight, CircleHelp, Clipboard, Crosshair, FileUp, Maximize2, Minimize2, RotateCcw, Save, X } from 'lucide-react'
import type { Square } from 'chess.js'
import { AcademyView } from './components/AcademyView'
import { AdaptiveCoachView } from './components/AdaptiveCoachView'
import { Board } from './components/Board'
import { ChessForgeLibraryView } from './components/ChessForgeLibraryView'
import { CompetitivePrepView } from './components/CompetitivePrepView'
import { EduReviewsPanel } from './components/EduReviewsPanel'
import { EducationCourseHub } from './components/EducationCourseHub'
import { EndgameAcademyView } from './components/EndgameAcademyView'
import { EnginePanel, resolveProfileOptions, type AnyEngineProfile } from './components/EnginePanel'
import { EvalBar } from './components/EvalBar'
import { GameCatalog } from './components/GameCatalog'
import { GameReview } from './components/GameReview'
import { InteractiveBooksView } from './components/InteractiveBooksView'
import { LibraryView } from './components/LibraryView'
import { MobileBottomNav } from './components/MobileBottomNav'
import { MoveHistory, type ExplorationState } from './components/MoveHistory'
import { NotationDialog } from './components/NotationDialog'
import { OnboardingWizard } from './components/OnboardingWizard'
import { OnlineSync } from './components/OnlineSync'
import { OpeningAcademyView } from './components/OpeningAcademyView'
import { OpeningIntelligence } from './components/OpeningIntelligence'
import { OverviewView } from './components/OverviewView'
import { PlayerIntelligence } from './components/PlayerIntelligence'
import { PlayerStrip } from './components/PlayerStrip'
import { SettingsView } from './components/SettingsView'
import { Sidebar, type View } from './components/Sidebar'
import { StrategyAcademyView } from './components/StrategyAcademyView'
import { TacticalAcademyView } from './components/TacticalAcademyView'
import { TodayWorkoutView } from './components/TodayWorkoutView'
import {
  DEFAULT_EXPERIENCE_PREFERENCES,
  PreferencesContext,
  type ExperiencePreferences,
} from './context/PreferencesContext'
import { appendMove, importStudy, newStudy, parseUciArrow, positionAt, positionLabel, type Format, type Promotion } from './domain/chess'
import { computeMaterial } from './domain/material'
import { useInteractiveAnalysis } from './hooks/useInteractiveAnalysis'
import {
  defaultSettings,
  describeError,
  desktop,
  desktopAvailable,
  detectPlatformCapabilities,
  fetchNativePlatformInfo,
  type EduDiagnosticResult,
  type EduDomain,
  type OnboardingStateView,
  type PlatformInfo,
  type Settings,
  type Workspace,
} from './infrastructure/desktop'
import { syncPublicGames } from './infrastructure/sync'
import '@fontsource-variable/instrument-sans'
import '@fontsource-variable/geist-mono'

const content: Record<View, { title: string; description: string }> = {
  overview: { title: 'Visão geral', description: 'Continue seus estudos, veja o treino recomendado e acompanhe sua evolução.' },
  tactics: { title: 'Táticas', description: 'Pratique padrões táticos, cálculo, velocidade e erros das suas próprias partidas.' },
  openings: { title: 'Aberturas', description: 'Aprenda planos estratégicos, organize seu repertório e pratique com revisão espaçada.' },
  middlegame: { title: 'Meio-jogo', description: 'Domine estruturas de peões, estratégia, cálculo e decisões de partidas modelo.' },
  endgames: { title: 'Finais', description: 'Aprenda finais essenciais, pratique técnicas decisivas e revise finais das suas partidas.' },
  books: { title: 'Livros', description: 'Sua biblioteca interativa: leia, estude com tabuleiro, treine e revise no seu ritmo.' },
  library: { title: 'Biblioteca', description: 'Partidas históricas de Grandes Mestres, estudos clássicos e seus livros em PDF.' },
  tournaments: { title: 'Campeonatos', description: 'Monte seu plano de preparação, treine no ritmo do torneio e estude adversários.' },
  analysis: { title: 'Análise', description: 'Explore posições, teste variantes livres e compare linhas com o Stockfish 19.' },
  catalog: { title: 'Minhas partidas', description: 'Consulte, filtre e abra suas partidas para revisão lance a lance.' },
  coach: { title: 'Treinador pessoal', description: 'Descubra o que melhorar primeiro com base nas evidências das suas partidas.' },
  reviews: { title: 'Revisões', description: 'Revise suas partidas lance a lance ou faça suas revisões espaçadas pendentes.' },
  integrations: { title: 'Integrações', description: 'Conecte suas contas públicas do Chess.com e Lichess quando desejar.' },
  settings: { title: 'Configurações', description: 'Personalize aparência, análise, backup entre Windows e Android e diagnóstico.' },
}

function headerRating(value?: string): string | undefined {
  if (!value) return undefined
  const trimmed = value.trim()
  if (!/^\d{2,4}$/.test(trimmed)) return undefined
  return Number(trimmed) <= 4000 ? trimmed : undefined
}

export function App() {
  const [view, setView] = useState<View>('analysis')
  const [platformInfo, setPlatformInfo] = useState<PlatformInfo | null>(null)
  const [mobileMoreOpen, setMobileMoreOpen] = useState(false)
  const [isOnline, setIsOnline] = useState(() => (typeof navigator === 'undefined' ? true : navigator.onLine))
  const [focusMode, setFocusMode] = useState(false)
  const [informalBlunderLabel, setInformalBlunderLabel] = useState(() => {
    try {
      return typeof window !== 'undefined' && window.localStorage.getItem('chessforge_informal_blunder') === '1'
    } catch {
      return false
    }
  })
  const [academyCategory, setAcademyCategory] = useState<string | null>(null)
  const [tacticsSubtab, setTacticsSubtab] = useState<'academy' | 'courses' | 'lab'>('academy')
  const [openingsSubtab, setOpeningsSubtab] = useState<'academy' | 'explorer' | 'courses'>('academy')
  const [middlegameSubtab, setMiddlegameSubtab] = useState<'academy' | 'courses' | 'practice'>('academy')
  const [endgamesSubtab, setEndgamesSubtab] = useState<'academy' | 'courses' | 'lab' | 'syzygy'>('academy')
  const [librarySubtab, setLibrarySubtab] = useState<'library' | 'packages'>('library')
  const [tournamentsSubtab, setTournamentsSubtab] = useState<'prep' | 'courses'>('prep')
  const [catalogSubtab, setCatalogSubtab] = useState<'catalog' | 'prodb'>('catalog')
  const [coachSubtab, setCoachSubtab] = useState<'today' | 'plan' | 'intelligence'>('today')
  const [reviewsSubtab, setReviewsSubtab] = useState<'games' | 'srs'>('games')
  const [onboardingState, setOnboardingState] = useState<OnboardingStateView | null>(null)
  const [showOnboarding, setShowOnboarding] = useState(false)
  const [eduRevision, setEduRevision] = useState(0)
  const [deepLinkLesson, setDeepLinkLesson] = useState<{ domain: EduDomain; lessonId: string } | null>(null)
  const [diagnosticResult, setDiagnosticResult] = useState<EduDiagnosticResult | null>(null)
  const [reviewGameId, setReviewGameId] = useState<number | null>(null)
  const [reviewPly, setReviewPly] = useState<number | null>(null)
  const [onlineRevision, setOnlineRevision] = useState(0)
  const [catalogRevision, setCatalogRevision] = useState(0)
  const [collapsed, setCollapsed] = useState(false)
  const [settings, setSettings] = useState(defaultSettings)
  const [loading, setLoading] = useState(desktopAvailable)
  const [loadError, setLoadError] = useState('')
  const [settingsBusy, setSettingsBusy] = useState(false)
  const [saving, setSaving] = useState(false)
  const [saved, setSaved] = useState<Workspace | null>(null)
  const [study, setStudy] = useState(newStudy)
  const [cursor, setCursor] = useState(0)
  const [exploration, setExploration] = useState<ExplorationState | null>(null)
  const [flipped, setFlipped] = useState(false)
  const [showNotation, setShowNotation] = useState(false)
  const [showReset, setShowReset] = useState(false)
  const [profile, setProfile] = useState<AnyEngineProfile>('Padrão')
  const [autoAnalyze, setAutoAnalyze] = useState(false)
  const [hoverArrow, setHoverArrow] = useState<{ from: Square; to: Square } | null>(null)
  const [message, setMessage] = useState<{ text: string; error?: boolean } | null>(null)

  const position = useMemo(() => {
    if (!exploration) return positionAt(study, cursor)
    const board = positionAt(study, exploration.anchor)
    for (const move of exploration.moves.slice(0, exploration.index)) board.move(move)
    return board
  }, [study, cursor, exploration])

  const fen = position.fen({ forceEnpassantSquare: true })
  const material = useMemo(() => computeMaterial(position), [position])
  const lastMove = exploration
    ? (exploration.moves[exploration.index - 1] ?? study.moves[exploration.anchor - 1])
    : study.moves[cursor - 1]
  const uciMoves = useMemo(
    () => exploration
      ? [
        ...study.moves.slice(0, exploration.anchor).map((move) => move.lan),
        ...exploration.moves.slice(0, exploration.index).map((move) => move.lan),
      ]
      : study.moves.slice(0, cursor).map((move) => move.lan),
    [exploration, study.moves, cursor],
  )
  const isSaved = saved?.pgn === study.pgn && saved.cursor === cursor && saved.flipped === flipped
  const editable = !loading

  const platformCaps = useMemo(() => detectPlatformCapabilities(platformInfo), [platformInfo])
  const effectiveEngineConfigured = Boolean(
    settings.enginePath || platformInfo?.embeddedEngineAvailable,
  )

  const studioAnalysis = useInteractiveAnalysis({
    enabled: view === 'analysis',
    position,
    rootFen: study.root,
    uciMoves,
    profile,
    autoAnalyze,
    engineConfigured: effectiveEngineConfigured,
    isMobile: platformCaps.isMobile,
    settings,
    debounceMs: 320,
  })
  const {
    status,
    activeResult,
    whiteEval: studioWhiteEval,
    evalBarStatus: studioEvalBarStatus,
    evalStatusLabel: studioEvalStatusLabel,
    engineArrow,
    error: engineError,
    thermalNotice,
    analyze,
    cancel: stopAnalysis,
  } = studioAnalysis

  const handleAnalysisCompleted = useCallback(() => {
    setCatalogRevision((value) => value + 1)
  }, [])

  useEffect(() => {
    document.documentElement.dataset.theme = settings.theme
    document.documentElement.dataset.reduceMotion = settings.reduceAnimations ? 'true' : 'false'
  }, [settings.theme, settings.reduceAnimations])

  useEffect(() => {
    if (!desktopAvailable) {
      try {
        const raw = window.localStorage.getItem('chessforge.onboarding.completed.v19')
        if (raw) {
          setOnboardingState(JSON.parse(raw) as OnboardingStateView)
        }
      } catch {
        // ignora armazenamento local indisponível
      }
      return
    }
    let active = true
    void desktop
      .getOnboardingState()
      .then((state) => {
        if (!active) return
        setOnboardingState(state)
        if (state.status === 'not_started' && !state.hasExistingActivity) {
          setShowOnboarding(true)
        }
      })
      .catch(() => undefined)
    return () => {
      active = false
    }
  }, [])

  useEffect(() => {
    if (!desktopAvailable) return
    let active = true
    void fetchNativePlatformInfo().then((info) => {
      if (!active || !info) return
      setPlatformInfo(info)
      if (info.isMobile) {
        setProfile('Equilibrado')
      }
    })
    void desktop.getLatestDiagnosticAssessment().then((diag) => {
      if (active && diag) setDiagnosticResult(diag)
    }).catch(() => undefined)
    return () => { active = false }
  }, [])

  // Monitora conectividade (offline-first explícito).
  useEffect(() => {
    const onOnline = () => setIsOnline(true)
    const onOffline = () => setIsOnline(false)
    window.addEventListener('online', onOnline)
    window.addEventListener('offline', onOffline)
    return () => {
      window.removeEventListener('online', onOnline)
      window.removeEventListener('offline', onOffline)
    }
  }, [])

  // Suporte ao botão Voltar do Android (fecha diálogos/gavetas antes de voltar à aba principal).
  useEffect(() => {
    const onPopState = () => {
      if (showNotation) {
        setShowNotation(false)
        return
      }
      if (showReset) {
        setShowReset(false)
        return
      }
      if (mobileMoreOpen) {
        setMobileMoreOpen(false)
        return
      }
      if (view !== 'analysis') {
        setView('analysis')
      }
    }
    window.addEventListener('popstate', onPopState)
    return () => window.removeEventListener('popstate', onPopState)
  }, [showNotation, showReset, mobileMoreOpen, view])

  useEffect(() => {
    if (!desktopAvailable) return
    let active = true
    desktop.load().then(({ settings, workspace }) => {
      if (!active) return
      setSettings(settings)
      if (workspace) {
        try {
          const parsed = importStudy(workspace.pgn, 'pgn')
          const clampedCursor = Math.min(workspace.cursor, parsed.moves.length)
          setStudy(parsed)
          setCursor(clampedCursor)
          setFlipped(workspace.flipped)
          setSaved({ ...workspace, cursor: clampedCursor })
        } catch {
          // Protege a inicialização se o último rascunho salvo estiver corrompido, sem apagar dados do SQLite.
          setLoadError('O último rascunho do tabuleiro não pôde ser restaurado. Seus dados continuam preservados.')
        }
      }
    }).catch((error) => {
      if (active) setLoadError(describeError(error))
    }).finally(() => {
      if (active) setLoading(false)
    })
    return () => { active = false }
  }, [])

  useEffect(() => {
    setHoverArrow(null)
  }, [fen, profile])

  const startupSyncRan = useRef(false)
  const [startupSyncText, setStartupSyncText] = useState('')

  useEffect(() => {
    if (!desktopAvailable || loading || !settings.syncOnStartup || startupSyncRan.current) return
    startupSyncRan.current = true
    const controller = new AbortController()
    let active = true
    void (async () => {
      try {
        const profilesList = await desktop.listPlayerProfiles()
        const autoAccounts = profilesList.flatMap((profile) => profile.accounts).filter((account) => account.autoSync)
        if (!autoAccounts.length || !active) return
        let totalInserted = 0
        for (const account of autoAccounts) {
          if (controller.signal.aborted || !active) break
          setStartupSyncText(`Atualizando ${account.displayUsername || account.username} (${account.platform === 'chesscom' ? 'Chess.com' : 'Lichess'})…`)
          try {
            const report = await syncPublicGames(
              {
                platform: account.platform,
                username: account.username,
                fullHistory: false,
                accountId: account.id,
                mode: 'startup',
              },
              controller.signal,
              (text) => { if (active) setStartupSyncText(text) },
              () => {},
            )
            totalInserted += report.inserted
          } catch {
            // Falhas individuais na atualização automática ficam registradas em sync_runs.
          }
        }
        if (active) {
          setStartupSyncText('')
          setOnlineRevision((revision) => revision + 1)
          if (totalInserted > 0) {
            setMessage({ text: `Atualização ao abrir concluída: ${totalInserted} ${totalInserted === 1 ? 'nova partida importada' : 'novas partidas importadas'}.` })
          }
        }
      } catch {
        if (active) setStartupSyncText('')
      }
    })()
    return () => {
      active = false
      controller.abort()
    }
  }, [loading, settings.syncOnStartup])

  // Análise interativa e auto-análise são gerenciadas integralmente por `useInteractiveAnalysis`.

  useEffect(() => {
    if (view !== 'analysis' || showNotation || showReset) return
    function keyboard(event: KeyboardEvent) {
      if (event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey) return
      if (document.querySelector('[role="dialog"][aria-modal="true"]')) return
      const target = event.target instanceof HTMLElement ? event.target : null
      if (target?.closest('input,textarea,select,dialog,[role="dialog"],[contenteditable]')) return
      const isFlipKey = event.key === 'f' || event.key === 'F'
      if (event.shiftKey && !isFlipKey) return
      if (target?.closest('.board, .sidebar') && (event.key === 'Home' || event.key === 'End' || event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
        return
      }
      if (event.key === 'ArrowLeft') {
        event.preventDefault()
        if (exploration) {
          setExploration((current) => current && current.index > 1
            ? { ...current, index: current.index - 1 }
            : null)
        } else {
          setCursor((value) => Math.max(0, value - 1))
        }
      } else if (event.key === 'ArrowRight') {
        event.preventDefault()
        if (exploration) {
          setExploration((current) => current && current.index < current.moves.length
            ? { ...current, index: current.index + 1 }
            : current)
        } else {
          setCursor((value) => Math.min(study.moves.length, value + 1))
        }
      } else if (event.key === 'Home' || event.key === 'ArrowUp') {
        event.preventDefault()
        setExploration(null)
        setCursor(0)
      } else if (event.key === 'End' || event.key === 'ArrowDown') {
        event.preventDefault()
        if (exploration) {
          setExploration((current) => current ? { ...current, index: current.moves.length } : null)
        } else {
          setCursor(study.moves.length)
        }
      } else if (isFlipKey) {
        event.preventDefault()
        setFlipped((value) => !value)
      }
    }
    window.addEventListener('keydown', keyboard)
    return () => window.removeEventListener('keydown', keyboard)
  }, [view, study.moves.length, showNotation, showReset, exploration])

  function navigate(next: View) {
    if (next !== 'analysis' && status !== 'idle') {
      stopAnalysis(false)
    }
    if (next !== view && typeof window !== 'undefined' && window.history?.pushState) {
      try {
        window.history.pushState({ view: next }, '')
      } catch {
        // Ignora ambientes sem history.pushState mutável.
      }
    }
    setView(next)
    setMobileMoreOpen(false)
    setMessage(null)
  }

  function updateStudy(next: typeof study, nextCursor: number) {
    setStudy(next)
    setCursor(nextCursor)
    setExploration(null)
    setMessage(null)
  }

  function play(from: Square, to: Square, promotion?: Promotion, forceExploration = false) {
    if (!editable) return
    try {
      const finishedGame = Boolean(study.headers.Result && study.headers.Result !== '*' && study.headers.Result !== '?')
      // Na extremidade da linha principal em estudo aberto sem variantes/anotações preservadas, acrescenta ao PGN.
      if (!forceExploration && !exploration && cursor === study.moves.length && !study.preserveOriginal && !finishedGame) {
        const next = appendMove(study, from, to, promotion)
        updateStudy(next, next.moves.length)
        return
      }
      // No meio da partida, se o jogador repetir exatamente o próximo lance da linha principal, apenas avança o cursor.
      if (!exploration && cursor < study.moves.length) {
        const expected = study.moves[cursor]
        if (expected && expected.from === from && expected.to === to && (expected.promotion ?? undefined) === promotion) {
          setCursor(cursor + 1)
          return
        }
      }
      // Qualquer lance alternativo abre ou estende a linha de exploração sem destruir o PGN original.
      const anchor = exploration ? exploration.anchor : cursor
      const prefix = exploration ? exploration.moves.slice(0, exploration.index) : []
      const branch = positionAt(study, anchor)
      for (const step of prefix) branch.move(step)
      const played = branch.move({ from, to, promotion })
      const nextMoves = [...prefix, played]
      setExploration({ anchor, moves: nextMoves, index: nextMoves.length })
      setMessage(null)
    } catch (error) {
      setMessage({ text: describeError(error), error: true })
    }
  }

  function playUci(uci: string) {
    const parsed = parseUciArrow(uci)
    if (!parsed) return
    const promo = uci.length === 5 ? (uci[4] as Promotion) : undefined
    // Testar uma variante sugerida pela engine sempre usa linha de exploração sem mutar o PGN aberto.
    play(parsed.from, parsed.to, promo, true)
  }

  function importNotation(value: string, format: Format) {
    const next = importStudy(value, format)
    updateStudy(next, next.moves.length)
    setMessage({ text: format === 'pgn' ? 'Partida importada.' : 'Posição importada.' })
  }

  async function saveStudy() {
    const workspace = { pgn: study.pgn, cursor, flipped }
    setSaving(true)
    setMessage(null)
    try {
      await desktop.saveWorkspace(workspace)
      setSaved(workspace)
      setLoadError('')
      setMessage({ text: 'Estudo salvo neste computador.' })
    } catch (error) {
      setMessage({ text: describeError(error), error: true })
    } finally {
      setSaving(false)
    }
  }

  async function updateSettings(next: Settings, choose = false) {
    setMessage(null)
    setSettingsBusy(true)
    try {
      if (choose) {
        const path = await desktop.chooseStockfish()
        if (typeof path !== 'string') return
        next = { ...next, enginePath: path }
      }
      if (desktopAvailable) await desktop.saveSettings(next)
      if (settings.enginePath !== next.enginePath) {
        stopAnalysis(false)
      }
      setSettings(next)
    } catch (error) {
      setMessage({ text: describeError(error), error: true })
    } finally {
      setSettingsBusy(false)
    }
  }

  async function copyFen() {
    try {
      await navigator.clipboard.writeText(fen)
      setMessage({ text: 'FEN copiada.' })
    } catch {
      setMessage({ text: 'A cópia falhou. Use PGN / FEN para exportar a posição.', error: true })
    }
  }

  const topColor = flipped ? 'w' : 'b'
  const bottomColor = flipped ? 'b' : 'w'
  const whiteRating = headerRating(study.headers.WhiteElo)
  const blackRating = headerRating(study.headers.BlackElo)

  const toggleInformalBlunder = useCallback((enabled: boolean) => {
    setInformalBlunderLabel(enabled)
    try {
      window.localStorage.setItem('chessforge_informal_blunder', enabled ? '1' : '0')
    } catch {
      // Ignora ambientes sem localStorage gravável.
    }
  }, [])

  const experiencePrefs: ExperiencePreferences = useMemo(
    () => ({
      showAdvancedTechnical: Boolean(settings.showAdvancedTechnical ?? DEFAULT_EXPERIENCE_PREFERENCES.showAdvancedTechnical),
      enableGamification: settings.enableGamification ?? DEFAULT_EXPERIENCE_PREFERENCES.enableGamification,
      reduceAnimations: Boolean(settings.reduceAnimations ?? DEFAULT_EXPERIENCE_PREFERENCES.reduceAnimations),
      soundEffects: settings.soundEffects ?? DEFAULT_EXPERIENCE_PREFERENCES.soundEffects,
      informalBlunderLabel: Boolean(settings.informalBlunderLabel ?? informalBlunderLabel),
    }),
    [
      settings.showAdvancedTechnical,
      settings.enableGamification,
      settings.reduceAnimations,
      settings.soundEffects,
      settings.informalBlunderLabel,
      informalBlunderLabel,
    ],
  )

  return <PreferencesContext.Provider value={experiencePrefs}><div className={`app ${collapsed ? 'sidebar-collapsed' : ''} ${platformCaps.isMobile ? 'is-mobile' : ''} ${focusMode ? 'focus-mode' : ''}`} data-theme={settings.theme}>
    <Sidebar view={view} setView={navigate} collapsed={collapsed} toggle={() => setCollapsed(!collapsed)} />
    <div className="main-column">
      <header className="topbar">
        <p className="breadcrumb"><span>Estúdio</span><ChevronRight size={13} /><strong>{content[view].title}</strong></p>
        <span className="local-status">
          <span />
          {!isOnline
            ? 'Offline · Modo local'
            : (startupSyncText || (desktopAvailable ? (platformCaps.isAndroid ? 'Android local' : 'Modo local') : 'Prévia no navegador'))}
        </span>
      </header>
      <main>
        <header className="page-heading">
          <div><h1>{content[view].title}</h1><p>{content[view].description}</p></div>
          {view === 'analysis' && <div className="row wrap page-actions">
            <button type="button" className="control" disabled={loading} onClick={() => setShowNotation(true)}><FileUp size={17} /> PGN / FEN</button>
            {desktopAvailable && (
              <button
                type="button"
                className="control"
                disabled={loading || saving || isSaved || Boolean(exploration)}
                title={exploration ? 'A linha de exploração é temporária. Volte à linha principal para salvar o estudo.' : undefined}
                onClick={saveStudy}
              >
                {isSaved ? <Check size={17} /> : <Save size={17} />}
                {saving ? 'Salvando…' : isSaved ? 'Estudo salvo' : 'Salvar estudo'}
              </button>
            )}
          </div>}
        </header>
        {loadError && <p className="feedback error" role="alert">Falha ao carregar os dados locais. {loadError}</p>}
        {message && (
          <div className={`feedback feedback-row ${message.error ? 'error' : ''}`} role={message.error ? 'alert' : 'status'}>
            <span>{message.text}</span>
            <button type="button" className="icon-button compact-icon" aria-label="Fechar aviso" onClick={() => setMessage(null)}>
              <X size={15} />
            </button>
          </div>
        )}
        {view === 'analysis' && <div className="studio-grid">
          <section className="panel board-panel">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><Crosshair size={19} /></span>
                <div>
                  <h2>Tabuleiro de análise</h2>
                  <p>{study.white || study.black ? `${study.white || 'Brancas'} × ${study.black || 'Pretas'}` : 'Xadrez clássico'}</p>
                </div>
              </div>
              <div className="row" style={{ gap: 8 }}>
                <span role="status" className="turn-badge">
                  <span className={`turn-dot ${position.turn() === 'b' ? 'black' : ''}`} />
                  {loading ? 'Carregando…' : positionLabel(position)}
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
                    name={topColor === 'w' ? study.white : study.black}
                    rating={topColor === 'w' ? whiteRating : blackRating}
                    active={position.turn() === topColor}
                    captured={topColor === 'w' ? material.capturedByWhite : material.capturedByBlack}
                    advantage={topColor === 'w' ? Math.max(0, material.balance) : Math.max(0, -material.balance)}
                  />
                </div>
                <div className="board-row">
                  <EvalBar
                    whiteEval={studioWhiteEval}
                    turn={position.turn()}
                    flipped={flipped}
                    running={status === 'running'}
                    status={studioEvalBarStatus}
                    statusLabel={studioEvalStatusLabel}
                  />
                  <Board
                    position={position}
                    flipped={flipped}
                    editable={editable}
                    lastMove={lastMove}
                    engineArrow={engineArrow}
                    previewArrow={hoverArrow}
                    onMove={play}
                  />
                </div>
                <div className="board-strip-offset">
                  <PlayerStrip
                    color={bottomColor}
                    name={bottomColor === 'w' ? study.white : study.black}
                    rating={bottomColor === 'w' ? whiteRating : blackRating}
                    active={position.turn() === bottomColor}
                    captured={bottomColor === 'w' ? material.capturedByWhite : material.capturedByBlack}
                    advantage={bottomColor === 'w' ? Math.max(0, material.balance) : Math.max(0, -material.balance)}
                  />
                </div>
              </div>
            </div>
            <footer className="board-actions">
              <div className="row">
                <button type="button" className="control subtle" onClick={() => setFlipped(!flipped)} disabled={loading} title="Inverter tabuleiro (F)">
                  <ArrowDownUp size={16} /> Inverter
                </button>
                <button type="button" className="control subtle" onClick={copyFen} disabled={loading}>
                  <Clipboard size={15} /> Copiar FEN
                </button>
              </div>
              <button type="button" className="icon-button" title="Novo tabuleiro" aria-label="Novo tabuleiro" disabled={loading}
                onClick={() => setShowReset(true)}><RotateCcw size={17} /></button>
            </footer>
          </section>
          <div className="inspector">
            <EnginePanel
              fen={fen}
              turn={position.turn()}
              status={status}
              configured={effectiveEngineConfigured}
              isMobile={platformCaps.isMobile}
              thermalNotice={thermalNotice}
              result={activeResult}
              error={engineError}
              profile={profile}
              autoAnalyze={autoAnalyze}
              setAutoAnalyze={setAutoAnalyze}
              setProfile={(next) => { setProfile(next) }}
              onSettings={() => navigate('settings')}
              onAnalyze={analyze}
              onCancel={() => stopAnalysis(true)}
              onPlayUci={playUci}
              onHoverArrow={setHoverArrow}
            />
            <MoveHistory
              study={study}
              cursor={cursor}
              exploration={exploration}
              setCursor={setCursor}
              onStepExploration={(index) => setExploration((current) => current ? { ...current, index } : null)}
              onExitExploration={() => setExploration(null)}
              onUndoExploration={() => setExploration((current) => {
                if (!current || current.moves.length <= 1) return null
                const moves = current.moves.slice(0, -1)
                return { ...current, moves, index: Math.min(current.index, moves.length) }
              })}
            />
            <p className="board-tip">
              <CircleHelp size={16} />
              {exploration
                ? 'Você está em uma linha de exploração temporária. O PGN principal permanece intacto.'
                : study.preserveOriginal
                  ? 'Este PGN contém variantes ou anotações preservadas na exportação. Mova peças para explorar linhas temporárias.'
                  : 'Atalhos: ←/→ navegam, Home/End ou ↑/↓ vão ao início/fim, F inverte, botão direito marca casas e setas.'}
            </p>
          </div>
        </div>}
        {view === 'overview' && (
          <OverviewView
            active={view === 'overview'}
            revision={onlineRevision + catalogRevision}
            study={study}
            cursor={cursor}
            saved={saved}
            settings={settings}
            platformInfo={platformInfo}
            onboardingState={onboardingState}
            onStartOnboarding={() => setShowOnboarding(true)}
            onOpenTodayWorkout={() => {
              setCoachSubtab('today')
              navigate('coach')
            }}
            onNavigate={navigate}
            onOpenNotation={() => { navigate('analysis'); setShowNotation(true) }}
            onOpenGame={(pgn) => {
              const game = importStudy(pgn, 'pgn')
              updateStudy(game, 0)
              navigate('analysis')
            }}
            onReviewGame={(id) => {
              setReviewGameId(id)
              setReviewPly(null)
              setReviewsSubtab('games')
              navigate('reviews')
            }}
          />
        )}
        {view === 'tactics' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos de Táticas">
              <button type="button" role="tab" aria-selected={tacticsSubtab === 'academy'} className={tacticsSubtab === 'academy' ? 'control accent' : 'control subtle'} onClick={() => setTacticsSubtab('academy')}>
                Treinar táticas
              </button>
              <button type="button" role="tab" aria-selected={tacticsSubtab === 'courses'} className={tacticsSubtab === 'courses' ? 'control accent' : 'control subtle'} onClick={() => setTacticsSubtab('courses')}>
                Aprender por lições
              </button>
              <button type="button" role="tab" aria-selected={tacticsSubtab === 'lab'} className={tacticsSubtab === 'lab' ? 'control accent' : 'control subtle'} onClick={() => setTacticsSubtab('lab')}>
                Laboratório e base aberta
              </button>
            </div>
            {tacticsSubtab === 'academy' ? (
              <TacticalAcademyView
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
                onOpenGameBoard={async (gameId, targetPly) => {
                  try {
                    const pgn = await desktop.loadCatalogGame(gameId)
                    const parsed = importStudy(pgn, 'pgn')
                    const nextCursor = targetPly != null ? Math.min(targetPly, parsed.moves.length) : 0
                    updateStudy(parsed, nextCursor)
                    navigate('analysis')
                  } catch (err) {
                    setMessage({ text: describeError(err), error: true })
                  }
                }}
              />
            ) : tacticsSubtab === 'courses' ? (
              <EducationCourseHub
                domain="tactics"
                recommendedLevel={diagnosticResult?.domainScores.find((d) => d.domain === 'tactics')?.recommendedLevel ?? null}
                initialLessonId={deepLinkLesson?.domain === 'tactics' ? deepLinkLesson.lessonId : null}
                revision={eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenPgnInAnalysis={(targetPgn) => {
                  updateStudy(importStudy(targetPgn, 'pgn'), 0)
                  navigate('analysis')
                }}
                onOpenLibrary={() => navigate('library')}
              />
            ) : (
              <AcademyView
                initialCategory={academyCategory ?? 'tactics'}
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
                onOpenOpenings={() => navigate('openings')}
                onOpenCoach={() => navigate('coach')}
              />
            )}
          </div>
        )}
        {view === 'openings' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos de Aberturas">
              <button type="button" role="tab" aria-selected={openingsSubtab === 'academy'} className={openingsSubtab === 'academy' ? 'control accent' : 'control subtle'} onClick={() => setOpeningsSubtab('academy')}>
                Aprender aberturas
              </button>
              <button type="button" role="tab" aria-selected={openingsSubtab === 'explorer'} className={openingsSubtab === 'explorer' ? 'control accent' : 'control subtle'} onClick={() => setOpeningsSubtab('explorer')}>
                Meu repertório e explorador
              </button>
              <button type="button" role="tab" aria-selected={openingsSubtab === 'courses'} className={openingsSubtab === 'courses' ? 'control accent' : 'control subtle'} onClick={() => setOpeningsSubtab('courses')}>
                Lições estruturadas
              </button>
            </div>
            {openingsSubtab === 'academy' ? (
              <OpeningAcademyView
                active={view === 'openings' && openingsSubtab === 'academy'}
                revision={onlineRevision + catalogRevision + eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
              />
            ) : openingsSubtab === 'explorer' ? (
              <OpeningIntelligence
                active={view === 'openings' && openingsSubtab === 'explorer'}
                revision={onlineRevision + catalogRevision}
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
                onOpenGameBoard={async (gameId) => {
                  try {
                    const pgn = await desktop.loadCatalogGame(gameId)
                    const game = importStudy(pgn, 'pgn')
                    setReviewGameId(gameId)
                    updateStudy(game, 0)
                    navigate('analysis')
                  } catch (error) {
                    setMessage({ text: describeError(error), error: true })
                  }
                }}
              />
            ) : (
              <EducationCourseHub
                domain="openings"
                recommendedLevel={diagnosticResult?.domainScores.find((d) => d.domain === 'openings')?.recommendedLevel ?? null}
                initialLessonId={deepLinkLesson?.domain === 'openings' ? deepLinkLesson.lessonId : null}
                revision={eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenPgnInAnalysis={(targetPgn) => {
                  updateStudy(importStudy(targetPgn, 'pgn'), 0)
                  navigate('analysis')
                }}
                onOpenLibrary={() => navigate('library')}
              />
            )}
          </div>
        )}
        {view === 'middlegame' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos de Meio-jogo">
              <button type="button" role="tab" aria-selected={middlegameSubtab === 'academy'} className={middlegameSubtab === 'academy' ? 'control accent' : 'control subtle'} onClick={() => setMiddlegameSubtab('academy')}>
                Strategy Academy (28 Conceitos)
              </button>
              <button type="button" role="tab" aria-selected={middlegameSubtab === 'courses'} className={middlegameSubtab === 'courses' ? 'control accent' : 'control subtle'} onClick={() => setMiddlegameSubtab('courses')}>
                Currículo de Meio-jogo
              </button>
              <button type="button" role="tab" aria-selected={middlegameSubtab === 'practice'} className={middlegameSubtab === 'practice' ? 'control accent' : 'control subtle'} onClick={() => setMiddlegameSubtab('practice')}>
                Prática de Defesa & Conversão
              </button>
            </div>
            {middlegameSubtab === 'academy' ? (
              <StrategyAcademyView
                active={view === 'middlegame' && middlegameSubtab === 'academy'}
                revision={onlineRevision + catalogRevision + eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
                onOpenOpenings={() => navigate('openings')}
                onOpenEndgames={() => navigate('endgames')}
              />
            ) : middlegameSubtab === 'courses' ? (
              <EducationCourseHub
                domain="middlegame"
                recommendedLevel={diagnosticResult?.domainScores.find((d) => d.domain === 'middlegame')?.recommendedLevel ?? null}
                initialLessonId={deepLinkLesson?.domain === 'middlegame' ? deepLinkLesson.lessonId : null}
                revision={eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenPgnInAnalysis={(targetPgn) => {
                  updateStudy(importStudy(targetPgn, 'pgn'), 0)
                  navigate('analysis')
                }}
                onOpenLibrary={() => navigate('library')}
              />
            ) : (
              <AcademyView
                initialCategory="defense"
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
                onOpenOpenings={() => navigate('openings')}
                onOpenCoach={() => navigate('coach')}
              />
            )}
          </div>
        )}
        {view === 'endgames' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos de Finais">
              <button type="button" role="tab" aria-selected={endgamesSubtab === 'academy'} className={endgamesSubtab === 'academy' ? 'control accent' : 'control subtle'} onClick={() => setEndgamesSubtab('academy')}>
                Endgame Academy (40 Módulos)
              </button>
              <button type="button" role="tab" aria-selected={endgamesSubtab === 'courses'} className={endgamesSubtab === 'courses' ? 'control accent' : 'control subtle'} onClick={() => setEndgamesSubtab('courses')}>
                Currículo de Finais
              </button>
              <button type="button" role="tab" aria-selected={endgamesSubtab === 'lab'} className={endgamesSubtab === 'lab' ? 'control accent' : 'control subtle'} onClick={() => setEndgamesSubtab('lab')}>
                Laboratório de Finais
              </button>
              <button type="button" role="tab" aria-selected={endgamesSubtab === 'syzygy'} className={endgamesSubtab === 'syzygy' ? 'control accent' : 'control subtle'} onClick={() => setEndgamesSubtab('syzygy')}>
                Tablebases Syzygy Local
              </button>
            </div>
            {endgamesSubtab === 'academy' && (
              <EndgameAcademyView
                active={view === 'endgames' && endgamesSubtab === 'academy'}
                revision={onlineRevision + catalogRevision + eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
              />
            )}
            {endgamesSubtab === 'courses' && (
              <EducationCourseHub
                domain="endgames"
                recommendedLevel={diagnosticResult?.domainScores.find((d) => d.domain === 'endgames')?.recommendedLevel ?? null}
                initialLessonId={deepLinkLesson?.domain === 'endgames' ? deepLinkLesson.lessonId : null}
                revision={eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenPgnInAnalysis={(targetPgn) => {
                  updateStudy(importStudy(targetPgn, 'pgn'), 0)
                  navigate('analysis')
                }}
                onOpenLibrary={() => navigate('library')}
              />
            )}
            {endgamesSubtab === 'lab' && (
              <AcademyView
                initialCategory="endgame"
                onOpenGameReview={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply ?? null)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
                onOpenOpenings={() => navigate('openings')}
                onOpenCoach={() => navigate('coach')}
              />
            )}
            {endgamesSubtab === 'syzygy' && (
              <CompetitivePrepView
                currentFen={fen}
                platformCaps={platformCaps}
                initialTab="syzygy"
                onOpenGame={async (gameId, targetPly) => {
                  try {
                    const pgn = await desktop.loadCatalogGame(gameId)
                    const parsed = importStudy(pgn, 'pgn')
                    const nextCursor = targetPly != null ? Math.min(targetPly, parsed.moves.length) : 0
                    updateStudy(parsed, nextCursor)
                    navigate('analysis')
                  } catch (err) {
                    setMessage({ text: describeError(err), error: true })
                  }
                }}
              />
            )}
          </div>
        )}
        {view === 'library' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos da Biblioteca">
              <button type="button" role="tab" aria-selected={librarySubtab === 'library'} className={librarySubtab === 'library' ? 'control accent' : 'control subtle'} onClick={() => setLibrarySubtab('library')}>
                Acervo histórico e PDFs
              </button>
              <button type="button" role="tab" aria-selected={librarySubtab === 'packages'} className={librarySubtab === 'packages' ? 'control accent' : 'control subtle'} onClick={() => setLibrarySubtab('packages')}>
                Pacotes de estudo e diagnóstico
              </button>
            </div>
            {librarySubtab === 'library' ? (
              <ChessForgeLibraryView
                active={view === 'library' && librarySubtab === 'library'}
                engineConfigured={effectiveEngineConfigured}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenPgnInAnalysis={(targetPgn) => {
                  updateStudy(importStudy(targetPgn, 'pgn'), 0)
                  navigate('analysis')
                }}
                onOpenOpenings={() => navigate('openings')}
                onOpenStrategy={() => navigate('middlegame')}
                onOpenEndgames={() => navigate('endgames')}
                onOpenTactics={() => navigate('tactics')}
              />
            ) : (
              <LibraryView
                onPackagesChanged={() => setEduRevision((v) => v + 1)}
                onDiagnosticCompleted={(res) => setDiagnosticResult(res)}
                onOpenDomain={(targetDomain) => {
                  if (targetDomain === 'tactics') setTacticsSubtab('courses')
                  if (targetDomain === 'openings') setOpeningsSubtab('courses')
                  if (targetDomain === 'middlegame') setMiddlegameSubtab('courses')
                  if (targetDomain === 'endgames') setEndgamesSubtab('courses')
                  if (targetDomain === 'tournaments') setTournamentsSubtab('courses')
                  navigate(targetDomain)
                }}
              />
            )}
          </div>
        )}
        {view === 'books' && (
          <InteractiveBooksView
            active={view === 'books'}
            isMobile={platformCaps.isMobile || window.innerWidth <= 900}
            engineConfigured={effectiveEngineConfigured}
            onOpenModule={(target) => navigate(target)}
            onOpenFenInAnalysis={(targetFen) => {
              updateStudy(importStudy(targetFen, 'fen'), 0)
              navigate('analysis')
            }}
            onOpenPgnInAnalysis={(targetPgn) => {
              updateStudy(importStudy(targetPgn, 'pgn'), 0)
              navigate('analysis')
            }}
          />
        )}
        {view === 'tournaments' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos de Campeonatos">
              <button type="button" role="tab" aria-selected={tournamentsSubtab === 'prep'} className={tournamentsSubtab === 'prep' ? 'control accent' : 'control subtle'} onClick={() => setTournamentsSubtab('prep')}>
                Torneios e preparação
              </button>
              <button type="button" role="tab" aria-selected={tournamentsSubtab === 'courses'} className={tournamentsSubtab === 'courses' ? 'control accent' : 'control subtle'} onClick={() => setTournamentsSubtab('courses')}>
                Currículo de Campeonatos
              </button>
            </div>
            {tournamentsSubtab === 'prep' ? (
              <CompetitivePrepView
                currentFen={fen}
                platformCaps={platformCaps}
                initialTab="tournaments"
                onOpenGame={async (gameId, targetPly) => {
                  try {
                    const pgn = await desktop.loadCatalogGame(gameId)
                    const parsed = importStudy(pgn, 'pgn')
                    const nextCursor = targetPly != null ? Math.min(targetPly, parsed.moves.length) : 0
                    updateStudy(parsed, nextCursor)
                    navigate('analysis')
                  } catch (err) {
                    setMessage({ text: describeError(err), error: true })
                  }
                }}
              />
            ) : (
              <EducationCourseHub
                domain="tournaments"
                recommendedLevel={diagnosticResult?.domainScores.find((d) => d.domain === 'tournaments')?.recommendedLevel ?? null}
                initialLessonId={deepLinkLesson?.domain === 'tournaments' ? deepLinkLesson.lessonId : null}
                revision={eduRevision}
                onOpenFenInAnalysis={(targetFen) => {
                  updateStudy(importStudy(targetFen, 'fen'), 0)
                  navigate('analysis')
                }}
                onOpenPgnInAnalysis={(targetPgn) => {
                  updateStudy(importStudy(targetPgn, 'pgn'), 0)
                  navigate('analysis')
                }}
                onOpenLibrary={() => navigate('library')}
              />
            )}
          </div>
        )}
        {view === 'reviews' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos de Revisões">
              <button type="button" role="tab" aria-selected={reviewsSubtab === 'games'} className={reviewsSubtab === 'games' ? 'control accent' : 'control subtle'} onClick={() => setReviewsSubtab('games')}>
                Revisão de partidas
              </button>
              <button type="button" role="tab" aria-selected={reviewsSubtab === 'srs'} className={reviewsSubtab === 'srs' ? 'control accent' : 'control subtle'} onClick={() => setReviewsSubtab('srs')}>
                Revisão espaçada
              </button>
            </div>
            {reviewsSubtab === 'games' ? (
              <GameReview
                active={view === 'reviews' && reviewsSubtab === 'games'}
                gameId={reviewGameId}
                initialPly={reviewPly}
                settings={settings}
                engineConfigured={effectiveEngineConfigured}
                isMobile={platformCaps.isMobile}
                informalBlunderLabel={informalBlunderLabel}
                onSelectGameId={(id) => { setReviewGameId(id); setReviewPly(null) }}
                onOpenSettings={() => navigate('settings')}
                onOpenCatalog={() => navigate('catalog')}
                onAnalysisCompleted={handleAnalysisCompleted}
              />
            ) : (
              <EduReviewsPanel
                onOpenLesson={(targetDomain, lessonId) => {
                  setDeepLinkLesson({ domain: targetDomain, lessonId })
                  if (targetDomain === 'tactics') setTacticsSubtab('courses')
                  if (targetDomain === 'openings') setOpeningsSubtab('courses')
                  if (targetDomain === 'middlegame') setMiddlegameSubtab('courses')
                  if (targetDomain === 'endgames') setEndgamesSubtab('courses')
                  if (targetDomain === 'tournaments') setTournamentsSubtab('courses')
                  navigate(targetDomain)
                }}
              />
            )}
          </div>
        )}
        {view === 'coach' && (
          <div className="edu-body-stack">
            <div className="edu-subtabs" role="tablist" aria-label="Modos do Treinador pessoal">
              <button type="button" role="tab" aria-selected={coachSubtab === 'today'} className={coachSubtab === 'today' ? 'control accent' : 'control subtle'} onClick={() => setCoachSubtab('today')}>
                Treino de hoje e evolução
              </button>
              <button type="button" role="tab" aria-selected={coachSubtab === 'plan'} className={coachSubtab === 'plan' ? 'control accent' : 'control subtle'} onClick={() => setCoachSubtab('plan')}>
                Plano detalhado
              </button>
              <button type="button" role="tab" aria-selected={coachSubtab === 'intelligence'} className={coachSubtab === 'intelligence' ? 'control accent' : 'control subtle'} onClick={() => setCoachSubtab('intelligence')}>
                Diagnóstico do jogador
              </button>
            </div>
            {coachSubtab === 'today' ? (
              <TodayWorkoutView
                onboardingState={onboardingState}
                onNavigate={navigate}
                onEditOnboarding={() => setShowOnboarding(true)}
              />
            ) : coachSubtab === 'plan' ? (
              <AdaptiveCoachView
                onLaunchAcademy={(category) => {
                  setAcademyCategory(category ?? 'all')
                  if (category === 'endgame') {
                    setEndgamesSubtab('lab')
                    navigate('endgames')
                  } else if (category === 'defense' || category === 'advantage_conversion') {
                    setMiddlegameSubtab('practice')
                    navigate('middlegame')
                  } else {
                    setTacticsSubtab('lab')
                    navigate('tactics')
                  }
                }}
                onLaunchOpenings={() => navigate('openings')}
                onLaunchReview={() => {
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
              />
            ) : (
              <PlayerIntelligence
                active={view === 'coach' && coachSubtab === 'intelligence'}
                revision={onlineRevision + catalogRevision}
                onOpenEvidence={(gameId, ply) => {
                  setReviewGameId(gameId)
                  setReviewPly(ply)
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
                onOpenReviewQueue={() => {
                  setReviewsSubtab('games')
                  navigate('reviews')
                }}
              />
            )}
          </div>
        )}
        <div hidden={view !== 'catalog'}>
          <div className="edu-subtabs" role="tablist" aria-label="Modos do Banco de partidas">
            <button type="button" role="tab" aria-selected={catalogSubtab === 'catalog'} className={catalogSubtab === 'catalog' ? 'control accent' : 'control subtle'} onClick={() => setCatalogSubtab('catalog')}>
              Minhas partidas
            </button>
            <button type="button" role="tab" aria-selected={catalogSubtab === 'prodb'} className={catalogSubtab === 'prodb' ? 'control accent' : 'control subtle'} onClick={() => setCatalogSubtab('prodb')}>
              {experiencePrefs.showAdvancedTechnical ? 'Busca posicional (FTS5)' : 'Busca avançada de posições'}
            </button>
          </div>
          {catalogSubtab === 'catalog' ? (
            <GameCatalog
              active={view === 'catalog' && catalogSubtab === 'catalog'}
              onlineRevision={onlineRevision + catalogRevision}
              onCatalogChange={() => setCatalogRevision((value) => value + 1)}
              onOpen={(pgn, gameId) => {
                const game = importStudy(pgn, 'pgn')
                setReviewGameId(gameId)
                updateStudy(game, 0)
                navigate('analysis')
              }}
              onReview={(gameId) => {
                setReviewGameId(gameId)
                setReviewsSubtab('games')
                navigate('reviews')
              }}
              onAnalyzeBatch={async (target) => {
                if (!settings.enginePath) {
                  setMessage({ text: 'Configure o executável do Stockfish em Configurações antes de iniciar a análise em lote.', error: true })
                  navigate('settings')
                  return
                }
                try {
                  const base = resolveProfileOptions(profile, platformCaps.isMobile)
                  const bounded = {
                    ...base,
                    threads: Math.min(base.threads, settings.analysisThreads ?? base.threads),
                    hashMb: Math.min(base.hashMb, settings.analysisHashMb ?? base.hashMb),
                  }
                  const count = target === 'unanalyzed'
                    ? await desktop.enqueueUnanalyzedGames(profile, bounded, 100)
                    : await desktop.enqueueAnalysisGames({
                      gameIds: target,
                      profileName: profile,
                      options: bounded,
                      forceReprocess: false,
                      prioritize: true,
                    })
                  if (Array.isArray(target) && target.length > 0) {
                    setReviewGameId(target[0]!)
                  }
                  setReviewsSubtab('games')
                  navigate('reviews')
                  setMessage({
                    text: count > 0
                      ? `${count} ${count === 1 ? 'partida enviada' : 'partidas enviadas'} para a fila de análise.`
                      : 'Nenhuma nova partida enfileirada (já analisadas ou já presentes na fila).',
                  })
                } catch (error) {
                  setMessage({ text: describeError(error), error: true })
                }
              }}
            />
          ) : (
            <CompetitivePrepView
              currentFen={fen}
              platformCaps={platformCaps}
              initialTab="prodb"
              onOpenGame={async (gameId, targetPly) => {
                try {
                  const pgn = await desktop.loadCatalogGame(gameId)
                  const parsed = importStudy(pgn, 'pgn')
                  const nextCursor = targetPly != null ? Math.min(targetPly, parsed.moves.length) : 0
                  updateStudy(parsed, nextCursor)
                  navigate('analysis')
                } catch (err) {
                  setMessage({ text: describeError(err), error: true })
                }
              }}
            />
          )}
        </div>
        <div hidden={view !== 'integrations'}>
          <OnlineSync onCatalog={() => navigate('catalog')} onRefresh={() => setOnlineRevision((revision) => revision + 1)} />
        </div>
        {view === 'settings' && <SettingsView
          settings={settings}
          busy={loading || settingsBusy}
          engineBusy={status !== 'idle'}
          platformCaps={platformCaps}
          platformInfo={platformInfo}
          informalBlunderLabel={experiencePrefs.informalBlunderLabel}
          onToggleInformalBlunder={(enabled) => {
            toggleInformalBlunder(enabled)
            void updateSettings({ ...settings, informalBlunderLabel: enabled })
          }}
          onOpenOnboarding={() => setShowOnboarding(true)}
          onChoose={() => updateSettings(settings, true)}
          onChange={updateSettings}
          onBackupApplied={() => {
            setOnlineRevision((revision) => revision + 1)
            if (desktopAvailable) {
              void desktop.load().then(({ settings: reloadedSettings, workspace }) => {
                setSettings(reloadedSettings)
                if (workspace) {
                  const parsed = importStudy(workspace.pgn, 'pgn')
                  const clampedCursor = Math.min(workspace.cursor, parsed.moves.length)
                  setStudy(parsed)
                  setCursor(clampedCursor)
                  setFlipped(workspace.flipped)
                  setSaved({ ...workspace, cursor: clampedCursor })
                }
              }).catch(() => undefined)
            }
          }}
        />}
      </main>
    </div>
    <MobileBottomNav
      view={view}
      moreOpen={mobileMoreOpen}
      onSelect={navigate}
      onToggleMore={setMobileMoreOpen}
    />
    {showOnboarding && (
      <OnboardingWizard
        initialState={onboardingState}
        onCompleted={(completed) => {
          setOnboardingState(completed)
          setShowOnboarding(false)
          setCoachSubtab('today')
          navigate('coach')
          setMessage({ text: 'Seu plano personalizado está pronto! Comece pelo Treino de hoje.' })
        }}
        onExploreFirst={() => setShowOnboarding(false)}
        onOpenIntegrations={() => {
          setShowOnboarding(false)
          navigate('integrations')
        }}
      />
    )}
    {showNotation && <NotationDialog onClose={() => setShowNotation(false)} onImport={importNotation} study={study} fen={fen} />}
    {showReset && <ResetDialog onClose={() => setShowReset(false)} onReset={() => {
      updateStudy(newStudy(), 0)
      setShowReset(false)
    }} />}
  </div></PreferencesContext.Provider>
}

function ResetDialog({ onClose, onReset }: { onClose: () => void; onReset: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const element = dialog.current
    element?.showModal()
    return () => element?.close()
  }, [])
  return <dialog ref={dialog} className="notation-dialog reset-dialog" onCancel={onClose}>
    <header className="panel-heading"><div><h2>Novo tabuleiro</h2><p>A partida aberta será substituída pela posição inicial.</p></div></header>
    <footer className="dialog-actions">
      <button type="button" className="control" onClick={onClose}>Cancelar</button>
      <button type="button" className="control accent" onClick={onReset}>Reiniciar tabuleiro</button>
    </footer>
  </dialog>
}
