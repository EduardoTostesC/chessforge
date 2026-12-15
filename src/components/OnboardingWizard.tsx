import { useEffect, useMemo, useState } from 'react'
import { Chess } from 'chess.js'
import {
  ArrowLeft,
  ArrowRight,
  Calendar,
  Check,
  CheckCircle2,
  Clock,
  Compass,
  Flag,
  Plus,
  Sparkles,
  Target,
  Trash2,
  Trophy,
  X,
} from 'lucide-react'
import {
  formatExperienceLevel,
  formatModalityDisplay,
  formatPlatformDisplay,
  formatPrimaryGoal,
} from '../domain/terminology'
import {
  describeError,
  desktop,
  desktopAvailable,
  type CompleteOnboardingRequest,
  type DayAvailabilityEntry,
  type EduDiagnosticQuestion,
  type OnboardingStateView,
  type RatingEntryInput,
  type TrainingGoalInput,
} from '../infrastructure/desktop'
import { Board } from './Board'

const TOTAL_STEPS = 11

const PRIMARY_GOALS = [
  { id: 'improve_all', label: 'Melhorar em todos os aspectos', hint: 'Plano equilibrado e adaptativo' },
  { id: 'learn_from_scratch', label: 'Aprender a jogar do zero', hint: 'Regras, princípios e padrões essenciais' },
  { id: 'increase_rating', label: 'Aumentar meu rating', hint: 'Consistência prática e redução de erros' },
  { id: 'improve_tactics', label: 'Melhorar minhas táticas', hint: 'Visão tática, temas e cálculo' },
  { id: 'build_openings', label: 'Desenvolver meu repertório de aberturas', hint: 'Planos estratégicos e variantes claras' },
  { id: 'improve_middlegame', label: 'Aprimorar meu meio-jogo', hint: 'Estruturas de peões e planejamento' },
  { id: 'improve_endgames', label: 'Melhorar meus finais', hint: 'Técnica essencial e conversão de vantagens' },
  { id: 'analyze_games', label: 'Aprender a analisar minhas partidas', hint: 'Revisão lance a lance e lições dos erros' },
  { id: 'prepare_tournaments', label: 'Preparar-me para campeonatos', hint: 'Rotina competitiva e simulações' },
  { id: 'become_competitive', label: 'Tornar-me um jogador competitivo', hint: 'Treinamento completo de alta constância' },
  { id: 'play_for_fun', label: 'Jogar por diversão', hint: 'Estudo leve, lúdico e sem pressão' },
  { id: 'custom', label: 'Outro objetivo', hint: 'Descreva com suas palavras' },
] as const

const EXPERIENCE_LEVELS = [
  { id: 'never_played', label: 'Nunca joguei', hint: 'Começaremos do básico, passo a passo.' },
  { id: 'rules_only', label: 'Conheço as regras básicas', hint: 'Sei mover as peças e dar xeque-mate simples.' },
  { id: 'beginner', label: 'Iniciante', hint: 'Já jogo partidas e quero evitar erros imediatos.' },
  { id: 'intermediate', label: 'Intermediário', hint: 'Conheço táticas comuns e quero evoluir planos e finais.' },
  { id: 'advanced', label: 'Avançado', hint: 'Busco cálculo mais fundo, repertório sólido e técnica.' },
  { id: 'competitive', label: 'Jogador competitivo', hint: 'Treino estruturado para torneios e desempenho consistente.' },
  { id: 'unknown', label: 'Não sei meu nível', hint: 'Usaremos uma estimativa provisória que se ajusta com você.' },
] as const

const PRIORITY_MODALITIES = [
  { id: 'All', label: 'Todas as modalidades', hint: 'Equilíbrio entre tática, estratégia e ritmo.' },
  { id: 'Blitz', label: 'Blitz', hint: 'Reconhecimento rápido de padrões, repertório e relógio.' },
  { id: 'Rapid', label: 'Rápidas', hint: 'Equilíbrio entre cálculo, estratégia, tática e prática.' },
  { id: 'Classical', label: 'Pensadas', hint: 'Cálculo profundo, planejamento, finais e resistência.' },
  { id: 'Bullet', label: 'Bullet (opcional)', hint: 'Reflexo tático e decisões muito rápidas.' },
  { id: 'Unsure', label: 'Ainda não tenho preferência', hint: 'Começaremos com equilíbrio geral.' },
] as const

const STUDY_METHODS = [
  { id: 'puzzles', label: 'Exercícios práticos' },
  { id: 'lessons', label: 'Lições interativas' },
  { id: 'books', label: 'Livros' },
  { id: 'annotated_games', label: 'Partidas comentadas' },
  { id: 'game_analysis', label: 'Análise das minhas partidas' },
  { id: 'repetition', label: 'Repetição de exercícios' },
  { id: 'tournaments', label: 'Simulações competitivas' },
  { id: 'mixed', label: 'Combinação de métodos' },
] as const

const NON_RATING_GOALS = [
  { kind: 'exercises', title: 'Resolver 200 exercícios táticos com calma' },
  { kind: 'repertoire', title: 'Dominar meu repertório principal de aberturas' },
  { kind: 'book', title: 'Concluir um livro interativo de estudo' },
  { kind: 'endgames', title: 'Melhorar minha técnica nos finais essenciais' },
  { kind: 'reduce_blunders', title: 'Reduzir erros graves nas minhas partidas' },
  { kind: 'tournament', title: 'Participar de um campeonato presencial ou online' },
  { kind: 'game_analysis', title: 'Analisar regularmente minhas próprias partidas' },
] as const

const TIME_PRESETS = [15, 30, 45, 60, 90, 120, 180, 240]

const DEFAULT_DAYS: DayAvailabilityEntry[] = [
  { dayOfWeek: 0, dayCode: 'mon', dayLabel: 'Segunda', minutes: 45, isRestDay: false, preferredSlot: 'flexible' },
  { dayOfWeek: 1, dayCode: 'tue', dayLabel: 'Terça', minutes: 45, isRestDay: false, preferredSlot: 'flexible' },
  { dayOfWeek: 2, dayCode: 'wed', dayLabel: 'Quarta', minutes: 45, isRestDay: false, preferredSlot: 'flexible' },
  { dayOfWeek: 3, dayCode: 'thu', dayLabel: 'Quinta', minutes: 45, isRestDay: false, preferredSlot: 'flexible' },
  { dayOfWeek: 4, dayCode: 'fri', dayLabel: 'Sexta', minutes: 45, isRestDay: false, preferredSlot: 'flexible' },
  { dayOfWeek: 5, dayCode: 'sat', dayLabel: 'Sábado', minutes: 60, isRestDay: false, preferredSlot: 'flexible' },
  { dayOfWeek: 6, dayCode: 'sun', dayLabel: 'Domingo', minutes: 0, isRestDay: true, preferredSlot: 'flexible' },
]

const OFFLINE_DIAGNOSTIC_FALLBACK: EduDiagnosticQuestion[] = [
  {
    questionId: 'diag_mate_1',
    domain: 'tactics',
    targetLevel: 'beginner',
    title: 'Mate na última fileira',
    prompt: 'Brancas jogam e podem encerrar a partida imediatamente. Qual é o lance decisivo?',
    fen: '6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1',
    options: [
      { id: 'a', label: 'Te8# (xeque-mate do corredor)', rationale: 'Aproveita a última fileira sem defesa.' },
      { id: 'b', label: 'Te2 (defendendo a segunda fileira)', rationale: 'Deixa passar o xeque-mate imediato.' },
      { id: 'c', label: 'Rf1 (centralizando o rei)', rationale: 'Não aproveita a debilidade da oitava fileira.' },
    ],
  },
  {
    questionId: 'diag_opening_1',
    domain: 'openings',
    targetLevel: 'beginner',
    title: 'Princípios de abertura',
    prompt: 'Qual é o plano mais saudável nas primeiras jogadas da abertura?',
    fen: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2',
    options: [
      { id: 'a', label: 'Desenvolver peças leves, disputar o centro e proteger o rei com o roque', rationale: 'Base sólida para quase todas as aberturas.' },
      { id: 'b', label: 'Movimentar a Dama várias vezes para tentar um ataque imediato', rationale: 'Expõe a Dama e atrasa o desenvolvimento.' },
      { id: 'c', label: 'Avançar todos os peões das alas antes de tirar os cavalos', rationale: 'Enfraquece o abrigo do rei e cede o centro.' },
    ],
  },
  {
    questionId: 'diag_endgame_1',
    domain: 'endgames',
    targetLevel: 'intermediate',
    title: 'Rei ativo no final',
    prompt: 'Neste final de rei e peão, qual é a prioridade principal das Brancas?',
    fen: '8/8/8/8/8/4K3/4P3/4k3 w - - 0 1',
    options: [
      { id: 'a', label: 'Avançar o rei à frente do peão para conquistar as casas-chave', rationale: 'O rei ativo garante o caminho da promoção.' },
      { id: 'b', label: 'Empurrar o peão imediatamente sem apoio do rei', rationale: 'Permite que o rei adversário bloqueie o avanço.' },
      { id: 'c', label: 'Recuar o rei para a primeira fileira', rationale: 'Entrega o controle do centro e das casas-chave.' },
    ],
  },
]

const LOCAL_DRAFT_KEY = 'chessforge.onboarding.draft.v19'

export function OnboardingWizard({
  initialState,
  onCompleted,
  onExploreFirst,
  onOpenIntegrations,
}: {
  initialState: OnboardingStateView | null
  onCompleted: (state: OnboardingStateView) => void
  onExploreFirst: () => void
  onOpenIntegrations?: () => void
}) {
  const [step, setStep] = useState<number>(() => {
    if (initialState?.status === 'in_progress' && initialState.currentStep > 1 && initialState.currentStep < TOTAL_STEPS) {
      return initialState.currentStep
    }
    return 1
  })
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  // Etapa 2: Objetivos
  const [primaryGoal, setPrimaryGoal] = useState(initialState?.primaryGoal || 'improve_all')
  const [secondaryGoals, setSecondaryGoals] = useState<string[]>(initialState?.secondaryGoals ?? [])
  const [customGoalText, setCustomGoalText] = useState(initialState?.customGoalText ?? '')

  // Etapa 3: Experiência
  const [experienceLevel, setExperienceLevel] = useState(initialState?.experienceLevel || 'unknown')

  // Etapa 4: Ratings atuais (separados por plataforma e modalidade!)
  const [ratingStatus, setRatingStatus] = useState<'has_rating' | 'no_rating' | 'unknown'>(() =>
    (initialState?.ratings?.length ?? 0) > 0 ? 'has_rating' : 'unknown',
  )
  const [ratings, setRatings] = useState<RatingEntryInput[]>(() =>
    (initialState?.ratings ?? []).map((r) => ({
      platform: r.platform,
      modality: r.modality,
      ratingValue: r.ratingValue,
      source: r.source,
      isProvisional: r.isProvisional,
      referenceDate: r.referenceDate,
      notes: r.notes,
    })),
  )
  const [draftPlatform, setDraftPlatform] = useState('chesscom')
  const [draftModality, setDraftModality] = useState('Rapid')
  const [draftRatingValue, setDraftRatingValue] = useState('1200')
  const [draftProvisional, setDraftProvisional] = useState(false)

  // Etapa 5: Metas
  const [goals, setGoals] = useState<TrainingGoalInput[]>(() =>
    (initialState?.goals ?? []).map((g) => ({
      goalKind: g.goalKind,
      horizon: g.horizon,
      horizonMonths: g.horizonMonths,
      title: g.title,
      platform: g.platform,
      modality: g.modality,
      baselineRating: g.baselineRating,
      targetRating: g.targetRating,
      priority: g.priority,
    })),
  )
  const [goalHorizon, setGoalHorizon] = useState<'short' | 'medium' | 'long'>('short')
  const [goalMonths, setGoalMonths] = useState(3)
  const [goalPlatform, setGoalPlatform] = useState('chesscom')
  const [goalModality, setGoalModality] = useState('Rapid')
  const [goalTargetRating, setGoalTargetRating] = useState('1400')

  // Etapa 6: Modalidades prioritárias
  const [priorityModalities, setPriorityModalities] = useState<string[]>(
    initialState?.priorityModalities?.length ? initialState.priorityModalities : ['Rapid'],
  )

  // Etapa 7: Disponibilidade por dia da semana
  const [availability, setAvailability] = useState<DayAvailabilityEntry[]>(() =>
    initialState?.availability?.length === 7 ? initialState.availability : DEFAULT_DAYS,
  )
  const [presetMinutes, setPresetMinutes] = useState(45)
  const [preferredTimeOfDay, setPreferredTimeOfDay] = useState(initialState?.preferredTimeOfDay || 'flexible')
  const [maxSessionMinutes, setMaxSessionMinutes] = useState(initialState?.maxSessionMinutes ?? 45)
  const [preferShortSessions, setPreferShortSessions] = useState(Boolean(initialState?.preferShortSessions))
  const [variableAvailability, setVariableAvailability] = useState(Boolean(initialState?.variableAvailability))

  // Etapa 8: Preferências de estudo
  const [studyPreferences, setStudyPreferences] = useState<string[]>(
    initialState?.studyPreferences?.length ? initialState.studyPreferences : ['mixed'],
  )

  // Etapa 9: Campeonato opcional
  const [hasTournament, setHasTournament] = useState(false)
  const [tourName, setTourName] = useState('')
  const [tourDate, setTourDate] = useState('')
  const [tourModality, setTourModality] = useState('Classical')
  const [tourTimeControl, setTourTimeControl] = useState('60+30')
  const [tourRounds, setTourRounds] = useState(7)
  const [tourObjective, setTourObjective] = useState('')

  // Etapa 10: Diagnóstico inicial opcional
  const [diagQuestions, setDiagQuestions] = useState<EduDiagnosticQuestion[]>(OFFLINE_DIAGNOSTIC_FALLBACK)
  const [diagIdx, setDiagIdx] = useState(0)
  const [diagAnswers, setDiagAnswers] = useState<Array<{ questionId: string; selectedOptionId: string }>>([])
  const [diagSummary, setDiagSummary] = useState<string>('')
  const [diagActive, setDiagActive] = useState(false)
  const [diagFinished, setDiagFinished] = useState(false)

  useEffect(() => {
    if (!desktopAvailable) return
    void desktop
      .getDiagnosticQuestions()
      .then((qs) => {
        if (qs && qs.length > 0) setDiagQuestions(qs.slice(0, 4))
      })
      .catch(() => undefined)
  }, [])

  const weeklyMinutes = useMemo(
    () => availability.filter((d) => !d.isRestDay).reduce((acc, d) => acc + d.minutes, 0),
    [availability],
  )
  const activeDaysCount = useMemo(
    () => availability.filter((d) => !d.isRestDay && d.minutes > 0).length,
    [availability],
  )

  const currentDiagQ = diagQuestions[diagIdx] ?? null
  const diagBoard = useMemo(() => {
    try {
      return new Chess(currentDiagQ?.fen)
    } catch {
      return new Chess()
    }
  }, [currentDiagQ?.fen])

  function persistDraft(nextStep: number) {
    const draftPayload = {
      step: nextStep,
      primaryGoal,
      secondaryGoals,
      customGoalText,
      experienceLevel,
      priorityModalities,
      studyPreferences,
      preferredTimeOfDay,
      maxSessionMinutes,
      preferShortSessions,
      variableAvailability,
    }
    try {
      window.localStorage.setItem(LOCAL_DRAFT_KEY, JSON.stringify(draftPayload))
    } catch {
      // ignora armazenamento indisponível
    }
    if (desktopAvailable) {
      void desktop
        .saveOnboardingDraft({
          currentStep: nextStep,
          primaryGoal,
          secondaryGoals,
          customGoalText,
          experienceLevel,
          priorityModalities,
          studyPreferences,
          preferredTimeOfDay,
          maxSessionMinutes,
          preferShortSessions,
          variableAvailability,
          draftJson: JSON.stringify(draftPayload),
        })
        .catch(() => undefined)
    }
  }

  function goToStep(nextStep: number) {
    const clamped = Math.max(1, Math.min(TOTAL_STEPS, nextStep))
    setError('')
    setStep(clamped)
    if (clamped > 1 && clamped < TOTAL_STEPS) {
      persistDraft(clamped)
    }
  }

  function applyMinutesToAllActive(minutes: number) {
    setPresetMinutes(minutes)
    setAvailability((prev) =>
      prev.map((d) => (d.isRestDay ? d : { ...d, minutes })),
    )
  }

  function addManualRating() {
    const val = Number.parseInt(draftRatingValue, 10)
    if (Number.isNaN(val) || val < 100 || val > 3500) {
      setError('Informe um rating válido entre 100 e 3500.')
      return
    }
    setError('')
    setRatings((prev) => [
      ...prev.filter((r) => !(r.platform === draftPlatform && r.modality === draftModality)),
      {
        platform: draftPlatform,
        modality: draftModality,
        ratingValue: val,
        source: 'manual',
        isProvisional: draftProvisional,
      },
    ])
    setRatingStatus('has_rating')
  }

  function addRatingGoal() {
    const target = Number.parseInt(goalTargetRating, 10)
    if (Number.isNaN(target) || target < 100 || target > 3500) {
      setError('Informe uma meta de rating válida entre 100 e 3500.')
      return
    }
    setError('')
    const matchingBase = ratings.find(
      (r) => r.platform === goalPlatform && r.modality === goalModality,
    )?.ratingValue
    const title = `Chegar a ${target} em ${formatModalityDisplay(goalModality)} (${formatPlatformDisplay(goalPlatform)})`
    setGoals((prev) => [
      ...prev,
      {
        goalKind: 'rating',
        horizon: goalHorizon,
        horizonMonths: goalMonths,
        title,
        platform: goalPlatform,
        modality: goalModality,
        baselineRating: matchingBase ?? null,
        targetRating: target,
        priority: prev.length === 0 ? 1 : 2,
      },
    ])
  }

  function toggleNonRatingGoal(kind: string, title: string) {
    setGoals((prev) => {
      const exists = prev.some((g) => g.goalKind === kind && g.title === title)
      if (exists) return prev.filter((g) => !(g.goalKind === kind && g.title === title))
      return [
        ...prev,
        {
          goalKind: kind,
          horizon: 'short',
          horizonMonths: 3,
          title,
          priority: 2,
        },
      ]
    })
  }

  async function handleSelectDiagOption(optionId: string) {
    if (!currentDiagQ || diagFinished) return
    const nextAnswers = [...diagAnswers, { questionId: currentDiagQ.questionId, selectedOptionId: optionId }]
    setDiagAnswers(nextAnswers)
    if (diagIdx + 1 >= diagQuestions.length) {
      setDiagFinished(true)
      if (desktopAvailable) {
        try {
          const result = await desktop.submitDiagnosticAssessment(nextAnswers)
          setDiagSummary(result.summary || `Diagnóstico salvo (${result.overallRecommendedLabel}).`)
          if (experienceLevel === 'unknown') {
            setExperienceLevel(
              result.overallRecommendedLevel === 'advanced'
                ? 'advanced'
                : result.overallRecommendedLevel === 'intermediate'
                  ? 'intermediate'
                  : 'beginner',
            )
          }
          return
        } catch {
          // fallback local abaixo
        }
      }
      const correctCount = nextAnswers.filter((a) => a.selectedOptionId === 'a').length
      setDiagSummary(`Diagnóstico inicial registrado (${correctCount} de ${nextAnswers.length} respostas alinhadas).`)
      if (experienceLevel === 'unknown') {
        setExperienceLevel(correctCount >= 3 ? 'intermediate' : correctCount >= 1 ? 'beginner' : 'rules_only')
      }
    } else {
      setDiagIdx((i) => i + 1)
    }
  }

  async function handleFinish() {
    setBusy(true)
    setError('')
    const request: CompleteOnboardingRequest = {
      primaryGoal,
      secondaryGoals,
      customGoalText,
      experienceLevel,
      priorityModalities: priorityModalities.length ? priorityModalities : ['Rapid'],
      studyPreferences: studyPreferences.length ? studyPreferences : ['mixed'],
      preferredTimeOfDay,
      maxSessionMinutes,
      preferShortSessions,
      variableAvailability,
      ratings: ratingStatus === 'has_rating' ? ratings : [],
      goals,
      availability,
      upcomingTournament:
        hasTournament && tourName.trim()
          ? {
              name: tourName.trim(),
              startDate: tourDate,
              modality: tourModality,
              timeControl: tourTimeControl,
              roundsCount: tourRounds,
              objectives: tourObjective,
            }
          : null,
    }
    try {
      if (desktopAvailable) {
        const completed = await desktop.completeOnboarding(request)
        try {
          window.localStorage.removeItem(LOCAL_DRAFT_KEY)
        } catch {
          // ok
        }
        onCompleted(completed)
      } else {
        const previewCompleted: OnboardingStateView = {
          profileKey: 0,
          status: 'completed',
          currentStep: TOTAL_STEPS,
          primaryGoal,
          secondaryGoals,
          customGoalText,
          experienceLevel,
          priorityModalities: request.priorityModalities,
          studyPreferences: request.studyPreferences,
          preferredTimeOfDay,
          maxSessionMinutes,
          preferShortSessions,
          variableAvailability,
          draftJson: '{}',
          diagnosticAssessmentId: null,
          startedAtMs: Date.now(),
          completedAtMs: Date.now(),
          updatedAtMs: Date.now(),
          hasExistingActivity: false,
          weeklyTotalMinutes: weeklyMinutes,
          ratings: request.ratings.map((r, i) => ({
            id: i + 1,
            profileKey: 0,
            platform: r.platform,
            modality: r.modality,
            ratingValue: r.ratingValue,
            source: r.source ?? 'manual',
            isProvisional: Boolean(r.isProvisional),
            referenceDate: new Date().toISOString().slice(0, 10),
            notes: r.notes ?? '',
            recordedAtMs: Date.now(),
          })),
          goals: request.goals.map((g, i) => ({
            id: i + 1,
            profileKey: 0,
            goalKind: g.goalKind,
            horizon: g.horizon ?? 'short',
            horizonMonths: g.horizonMonths ?? 3,
            title: g.title,
            platform: g.platform ?? '',
            modality: g.modality ?? '',
            baselineRating: g.baselineRating ?? null,
            targetRating: g.targetRating ?? null,
            targetNumericValue: g.targetNumericValue ?? null,
            currentNumericValue: 0,
            targetDate: g.targetDate ?? '',
            priority: g.priority ?? 1,
            status: 'active',
            realismNote: '',
            createdAtMs: Date.now(),
            updatedAtMs: Date.now(),
          })),
          availability,
        }
        try {
          window.localStorage.setItem('chessforge.onboarding.completed.v19', JSON.stringify(previewCompleted))
        } catch {
          // ok
        }
        onCompleted(previewCompleted)
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleSkipAll() {
    if (desktopAvailable) {
      try {
        await desktop.skipOnboarding()
      } catch {
        // segue explorando normalmente
      }
    }
    onExploreFirst()
  }

  const progressPct = Math.round(((step - 1) / (TOTAL_STEPS - 1)) * 100)

  const summaryAreas = useMemo(() => {
    const areas = new Set<string>(['Táticas', 'Revisão espaçada'])
    if (primaryGoal === 'build_openings' || primaryGoal === 'improve_all') areas.add('Aberturas')
    if (primaryGoal === 'improve_middlegame' || primaryGoal === 'improve_all') areas.add('Meio-jogo')
    if (primaryGoal === 'improve_endgames' || primaryGoal === 'improve_all') areas.add('Finais')
    if (primaryGoal === 'analyze_games' || studyPreferences.includes('game_analysis')) areas.add('Análise de partidas')
    if (studyPreferences.includes('books')) areas.add('Livros interativos')
    if (hasTournament && tourName.trim()) areas.add('Preparação para campeonato')
    return Array.from(areas)
  }, [primaryGoal, studyPreferences, hasTournament, tourName])

  return (
    <div className="onboarding-backdrop" role="dialog" aria-modal="true" aria-label="Personalizar treinamento ChessForge">
      <section className="onboarding-card">
        <header className="onboarding-top">
          <div className="onboarding-progress-meta">
            <span className="onboarding-badge">
              <Sparkles size={14} /> Etapa {step} de {TOTAL_STEPS}
            </span>
            <button
              type="button"
              className="icon-button"
              aria-label="Fechar e explorar o aplicativo primeiro"
              onClick={() => void handleSkipAll()}
            >
              <X size={18} />
            </button>
          </div>
          <div className="onboarding-progress-track" aria-hidden="true">
            <div className="onboarding-progress-fill" style={{ width: `${Math.max(8, progressPct)}%` }} />
          </div>
        </header>

        {error && <p className="feedback error" role="alert">{error}</p>}

        <div className="onboarding-body">
          {/* ETAPA 1 — BOAS-VINDAS */}
          {step === 1 && (
            <div className="onboarding-step onboarding-welcome">
              <span className="onboarding-hero-icon"><Compass size={32} /></span>
              <h2>Bem-vindo ao ChessForge</h2>
              <p className="onboarding-lead">
                Vamos criar um treinamento de xadrez personalizado para você.
                Responda algumas perguntas rápidas para conhecermos seus objetivos, seu nível atual e o tempo que você tem para estudar.
              </p>
              <ul className="onboarding-benefits">
                <li><Check size={16} /> 100% local e offline — sem cadastro obrigatório</li>
                <li><Check size={16} /> Plano realista que respeita seus dias de descanso</li>
                <li><Check size={16} /> Você pode editar suas respostas a qualquer momento</li>
              </ul>
              <div className="onboarding-actions-center">
                <button type="button" className="control accent large" onClick={() => goToStep(2)}>
                  Criar meu treinamento <ArrowRight size={17} />
                </button>
                <button type="button" className="control subtle" onClick={() => void handleSkipAll()}>
                  Explorar o aplicativo primeiro
                </button>
              </div>
            </div>
          )}

          {/* ETAPA 2 — OBJETIVOS */}
          {step === 2 && (
            <div className="onboarding-step">
              <h2>O que você deseja alcançar no xadrez?</h2>
              <p className="muted">Escolha seu objetivo principal. Depois, se quiser, marque objetivos complementares.</p>
              <div className="onboarding-choice-grid">
                {PRIMARY_GOALS.map((g) => {
                  const selected = primaryGoal === g.id
                  return (
                    <button
                      key={g.id}
                      type="button"
                      className={selected ? 'onboarding-choice selected' : 'onboarding-choice'}
                      aria-pressed={selected}
                      onClick={() => setPrimaryGoal(g.id)}
                    >
                      <strong>{g.label}</strong>
                      <small>{g.hint}</small>
                    </button>
                  )
                })}
              </div>
              {primaryGoal === 'custom' && (
                <label className="onboarding-field">
                  <span>Conte qual é o seu objetivo</span>
                  <input
                    type="text"
                    value={customGoalText}
                    placeholder="Ex.: Jogar com mais segurança em torneios escolares"
                    onChange={(e) => setCustomGoalText(e.target.value)}
                  />
                </label>
              )}
              <div className="onboarding-secondary-block">
                <p className="onboarding-sublabel">Objetivos secundários (opcional)</p>
                <div className="onboarding-chip-row">
                  {PRIMARY_GOALS.filter((g) => g.id !== primaryGoal && g.id !== 'custom').map((g) => {
                    const active = secondaryGoals.includes(g.id)
                    return (
                      <button
                        key={g.id}
                        type="button"
                        className={active ? 'onboarding-chip active' : 'onboarding-chip'}
                        aria-pressed={active}
                        onClick={() =>
                          setSecondaryGoals((prev) =>
                            prev.includes(g.id) ? prev.filter((x) => x !== g.id) : [...prev, g.id],
                          )
                        }
                      >
                        {g.label}
                      </button>
                    )
                  })}
                </div>
              </div>
            </div>
          )}

          {/* ETAPA 3 — EXPERIÊNCIA E NÍVEL */}
          {step === 3 && (
            <div className="onboarding-step">
              <h2>Como você considera seu nível atual?</h2>
              <p className="muted">
                Não se preocupe em acertar com exatidão — você também poderá fazer um diagnóstico rápido opcional mais adiante.
              </p>
              <div className="onboarding-choice-grid">
                {EXPERIENCE_LEVELS.map((lvl) => {
                  const selected = experienceLevel === lvl.id
                  return (
                    <button
                      key={lvl.id}
                      type="button"
                      className={selected ? 'onboarding-choice selected' : 'onboarding-choice'}
                      aria-pressed={selected}
                      onClick={() => setExperienceLevel(lvl.id)}
                    >
                      <strong>{lvl.label}</strong>
                      <small>{lvl.hint}</small>
                    </button>
                  )
                })}
              </div>
            </div>
          )}

          {/* ETAPA 4 — RATING ATUAL */}
          {step === 4 && (
            <div className="onboarding-step">
              <h2>Você já possui algum rating?</h2>
              <p className="muted">
                Cada plataforma e modalidade usa uma escala própria. Mantemos seus ratings separados, sem misturar sistemas diferentes.
              </p>
              <div className="onboarding-chip-row">
                <button
                  type="button"
                  className={ratingStatus === 'has_rating' ? 'onboarding-chip active' : 'onboarding-chip'}
                  onClick={() => setRatingStatus('has_rating')}
                >
                  Informar meu rating
                </button>
                <button
                  type="button"
                  className={ratingStatus === 'no_rating' ? 'onboarding-chip active' : 'onboarding-chip'}
                  onClick={() => setRatingStatus('no_rating')}
                >
                  Não possuo rating
                </button>
                <button
                  type="button"
                  className={ratingStatus === 'unknown' ? 'onboarding-chip active' : 'onboarding-chip'}
                  onClick={() => setRatingStatus('unknown')}
                >
                  Não sei meu rating
                </button>
                {onOpenIntegrations && (
                  <button
                    type="button"
                    className="onboarding-chip"
                    onClick={() => {
                      persistDraft(step)
                      onOpenIntegrations()
                    }}
                  >
                    Importar conta Chess.com / Lichess
                  </button>
                )}
              </div>

              {ratingStatus === 'has_rating' && (
                <div className="onboarding-inline-form">
                  <label>
                    <span>Plataforma</span>
                    <select value={draftPlatform} onChange={(e) => setDraftPlatform(e.target.value)}>
                      <option value="chesscom">Chess.com</option>
                      <option value="lichess">Lichess</option>
                      <option value="fide">FIDE</option>
                      <option value="cbx">CBX</option>
                      <option value="club">Federação ou clube</option>
                      <option value="other">Outra plataforma</option>
                    </select>
                  </label>
                  <label>
                    <span>Modalidade</span>
                    <select value={draftModality} onChange={(e) => setDraftModality(e.target.value)}>
                      <option value="Blitz">Blitz</option>
                      <option value="Rapid">Rápidas</option>
                      <option value="Classical">Pensadas</option>
                      <option value="Bullet">Bullet</option>
                      <option value="Daily">Diárias</option>
                      <option value="Tactics">Rating de táticas</option>
                    </select>
                  </label>
                  <label>
                    <span>Rating</span>
                    <input
                      type="number"
                      min={100}
                      max={3500}
                      value={draftRatingValue}
                      onChange={(e) => setDraftRatingValue(e.target.value)}
                    />
                  </label>
                  <label className="onboarding-check-inline">
                    <input
                      type="checkbox"
                      checked={draftProvisional}
                      onChange={(e) => setDraftProvisional(e.target.checked)}
                    />
                    <span>Provisório</span>
                  </label>
                  <button type="button" className="control accent compact" onClick={addManualRating}>
                    <Plus size={15} /> Adicionar
                  </button>
                </div>
              )}

              {ratings.length > 0 && ratingStatus === 'has_rating' && (
                <ul className="onboarding-added-list">
                  {ratings.map((r, idx) => (
                    <li key={`${r.platform}-${r.modality}-${idx}`}>
                      <span>
                        <strong>{formatPlatformDisplay(r.platform)}</strong> · {formatModalityDisplay(r.modality)}:{' '}
                        <strong>{r.ratingValue}</strong>
                        {r.isProvisional ? ' (provisório)' : ''}
                      </span>
                      <button
                        type="button"
                        className="icon-button"
                        aria-label="Remover rating"
                        onClick={() => setRatings((prev) => prev.filter((_, i) => i !== idx))}
                      >
                        <Trash2 size={14} />
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}

          {/* ETAPA 5 — METAS */}
          {step === 5 && (
            <div className="onboarding-step">
              <h2>Até onde você quer chegar?</h2>
              <p className="muted">
                Defina metas de prazo ou objetivos práticos de estudo. Metas orientam seu plano — não são promessas automáticas.
              </p>

              <div className="onboarding-goal-box">
                <p className="onboarding-sublabel"><Target size={15} /> Meta de rating (opcional)</p>
                <div className="onboarding-inline-form">
                  <label>
                    <span>Prazo</span>
                    <select
                      value={goalHorizon}
                      onChange={(e) => {
                        const h = e.target.value as 'short' | 'medium' | 'long'
                        setGoalHorizon(h)
                        setGoalMonths(h === 'short' ? 3 : h === 'medium' ? 6 : 12)
                      }}
                    >
                      <option value="short">Curto prazo</option>
                      <option value="medium">Médio prazo</option>
                      <option value="long">Longo prazo</option>
                    </select>
                  </label>
                  <label>
                    <span>Meses</span>
                    <input
                      type="number"
                      min={1}
                      max={60}
                      value={goalMonths}
                      onChange={(e) => setGoalMonths(Math.max(1, Number(e.target.value) || 3))}
                    />
                  </label>
                  <label>
                    <span>Plataforma</span>
                    <select value={goalPlatform} onChange={(e) => setGoalPlatform(e.target.value)}>
                      <option value="chesscom">Chess.com</option>
                      <option value="lichess">Lichess</option>
                      <option value="fide">FIDE</option>
                      <option value="cbx">CBX</option>
                      <option value="club">Clube</option>
                    </select>
                  </label>
                  <label>
                    <span>Modalidade</span>
                    <select value={goalModality} onChange={(e) => setGoalModality(e.target.value)}>
                      <option value="Blitz">Blitz</option>
                      <option value="Rapid">Rápidas</option>
                      <option value="Classical">Pensadas</option>
                    </select>
                  </label>
                  <label>
                    <span>Meta</span>
                    <input
                      type="number"
                      min={100}
                      max={3500}
                      value={goalTargetRating}
                      onChange={(e) => setGoalTargetRating(e.target.value)}
                    />
                  </label>
                  <button type="button" className="control accent compact" onClick={addRatingGoal}>
                    <Plus size={15} /> Adicionar
                  </button>
                </div>
              </div>

              <div className="onboarding-secondary-block">
                <p className="onboarding-sublabel">Ou escolha objetivos práticos de aprendizado</p>
                <div className="onboarding-chip-row">
                  {NON_RATING_GOALS.map((g) => {
                    const active = goals.some((x) => x.goalKind === g.kind && x.title === g.title)
                    return (
                      <button
                        key={g.kind}
                        type="button"
                        className={active ? 'onboarding-chip active' : 'onboarding-chip'}
                        aria-pressed={active}
                        onClick={() => toggleNonRatingGoal(g.kind, g.title)}
                      >
                        {g.title}
                      </button>
                    )
                  })}
                </div>
              </div>

              {goals.length > 0 && (
                <ul className="onboarding-added-list">
                  {goals.map((g, idx) => (
                    <li key={`${g.title}-${idx}`}>
                      <span>
                        <Flag size={14} /> <strong>{g.title}</strong> ({g.horizonMonths ?? 3} meses)
                      </span>
                      <button
                        type="button"
                        className="icon-button"
                        aria-label="Remover meta"
                        onClick={() => setGoals((prev) => prev.filter((_, i) => i !== idx))}
                      >
                        <Trash2 size={14} />
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}

          {/* ETAPA 6 — MODALIDADES PRIORITÁRIAS */}
          {step === 6 && (
            <div className="onboarding-step">
              <h2>Qual modalidade você deseja melhorar?</h2>
              <p className="muted">
                O plano adapta a proporção de tática, cálculo, repertório, finais e gestão de tempo para o seu ritmo principal.
              </p>
              <div className="onboarding-choice-grid">
                {PRIORITY_MODALITIES.map((m) => {
                  const selected = priorityModalities.includes(m.id)
                  return (
                    <button
                      key={m.id}
                      type="button"
                      className={selected ? 'onboarding-choice selected' : 'onboarding-choice'}
                      aria-pressed={selected}
                      onClick={() => {
                        if (m.id === 'All' || m.id === 'Unsure') {
                          setPriorityModalities([m.id])
                        } else {
                          setPriorityModalities((prev) => {
                            const cleaned = prev.filter((x) => x !== 'All' && x !== 'Unsure')
                            if (cleaned.includes(m.id)) {
                              const next = cleaned.filter((x) => x !== m.id)
                              return next.length ? next : ['Rapid']
                            }
                            return [...cleaned, m.id]
                          })
                        }
                      }}
                    >
                      <strong>{m.label}</strong>
                      <small>{m.hint}</small>
                    </button>
                  )
                })}
              </div>
            </div>
          )}

          {/* ETAPA 7 — DISPONIBILIDADE */}
          {step === 7 && (
            <div className="onboarding-step">
              <h2>Quanto tempo você pode dedicar ao xadrez?</h2>
              <p className="muted">
                Seu plano respeita exatamente o tempo disponível em cada dia — e dias de descanso nunca quebram sua sequência.
              </p>

              <div className="onboarding-chip-row">
                {TIME_PRESETS.map((mins) => (
                  <button
                    key={mins}
                    type="button"
                    className={presetMinutes === mins ? 'onboarding-chip active' : 'onboarding-chip'}
                    onClick={() => applyMinutesToAllActive(mins)}
                  >
                    <Clock size={13} /> {mins >= 60 ? `${Math.floor(mins / 60)}h${mins % 60 ? `${mins % 60}` : ''}` : `${mins} min`}
                  </button>
                ))}
              </div>

              <div className="onboarding-days-grid">
                {availability.map((day) => (
                  <div key={day.dayCode} className={day.isRestDay ? 'onboarding-day-row rest' : 'onboarding-day-row'}>
                    <strong>{day.dayLabel}</strong>
                    <label className="onboarding-check-inline">
                      <input
                        type="checkbox"
                        checked={day.isRestDay}
                        onChange={(e) => {
                          const rest = e.target.checked
                          setAvailability((prev) =>
                            prev.map((d) =>
                              d.dayOfWeek === day.dayOfWeek
                                ? { ...d, isRestDay: rest, minutes: rest ? 0 : Math.max(15, presetMinutes) }
                                : d,
                            ),
                          )
                        }}
                      />
                      <span>Descanso</span>
                    </label>
                    {!day.isRestDay ? (
                      <label className="onboarding-minutes-input">
                        <input
                          type="number"
                          min={10}
                          max={480}
                          step={5}
                          value={day.minutes}
                          onChange={(e) => {
                            const val = Math.max(10, Math.min(480, Number(e.target.value) || 15))
                            setAvailability((prev) =>
                              prev.map((d) => (d.dayOfWeek === day.dayOfWeek ? { ...d, minutes: val } : d)),
                            )
                          }}
                        />
                        <span>min</span>
                      </label>
                    ) : (
                      <span className="muted">Folga planejada</span>
                    )}
                  </div>
                ))}
              </div>

              <div className="onboarding-inline-form">
                <label>
                  <span>Horário preferido</span>
                  <select value={preferredTimeOfDay} onChange={(e) => setPreferredTimeOfDay(e.target.value)}>
                    <option value="flexible">Flexível</option>
                    <option value="morning">Manhã</option>
                    <option value="afternoon">Tarde</option>
                    <option value="evening">Noite</option>
                  </select>
                </label>
                <label>
                  <span>Sessão máxima (min)</span>
                  <input
                    type="number"
                    min={15}
                    max={240}
                    step={5}
                    value={maxSessionMinutes}
                    onChange={(e) => setMaxSessionMinutes(Math.max(15, Number(e.target.value) || 45))}
                  />
                </label>
                <label className="onboarding-check-inline">
                  <input
                    type="checkbox"
                    checked={preferShortSessions}
                    onChange={(e) => setPreferShortSessions(e.target.checked)}
                  />
                  <span>Prefiro sessões curtas</span>
                </label>
                <label className="onboarding-check-inline">
                  <input
                    type="checkbox"
                    checked={variableAvailability}
                    onChange={(e) => setVariableAvailability(e.target.checked)}
                  />
                  <span>Minha rotina varia</span>
                </label>
              </div>
              <p className="muted">
                <Calendar size={14} /> Total planejado na semana: <strong>{Math.floor(weeklyMinutes / 60)}h {weeklyMinutes % 60}min</strong> em {activeDaysCount} dia(s).
              </p>
            </div>
          )}

          {/* ETAPA 8 — PREFERÊNCIAS DE ESTUDO */}
          {step === 8 && (
            <div className="onboarding-step">
              <h2>Como você prefere aprender?</h2>
              <p className="muted">
                Suas preferências guiam o formato das sessões, mantendo o equilíbrio necessário para sua evolução.
              </p>
              <div className="onboarding-choice-grid">
                {STUDY_METHODS.map((m) => {
                  const selected = studyPreferences.includes(m.id)
                  return (
                    <button
                      key={m.id}
                      type="button"
                      className={selected ? 'onboarding-choice selected' : 'onboarding-choice'}
                      aria-pressed={selected}
                      onClick={() =>
                        setStudyPreferences((prev) =>
                          prev.includes(m.id)
                            ? prev.length > 1
                              ? prev.filter((x) => x !== m.id)
                              : prev
                            : [...prev, m.id],
                        )
                      }
                    >
                      <strong>{m.label}</strong>
                    </button>
                  )
                })}
              </div>
            </div>
          )}

          {/* ETAPA 9 — PREPARAÇÃO COMPETITIVA */}
          {step === 9 && (
            <div className="onboarding-step">
              <h2>Você pretende participar de algum campeonato?</h2>
              <p className="muted">
                Se sim, já cadastramos seu torneio no módulo Campeonatos e alinhamos o cronograma até a data.
              </p>
              <div className="onboarding-chip-row">
                <button
                  type="button"
                  className={!hasTournament ? 'onboarding-chip active' : 'onboarding-chip'}
                  onClick={() => setHasTournament(false)}
                >
                  Não no momento
                </button>
                <button
                  type="button"
                  className={hasTournament ? 'onboarding-chip active' : 'onboarding-chip'}
                  onClick={() => setHasTournament(true)}
                >
                  <Trophy size={14} /> Sim, cadastrar campeonato
                </button>
              </div>

              {hasTournament && (
                <div className="onboarding-tournament-grid">
                  <label>
                    <span>Nome do campeonato</span>
                    <input
                      type="text"
                      value={tourName}
                      placeholder="Ex.: Aberto Regional de Rápidas"
                      onChange={(e) => setTourName(e.target.value)}
                    />
                  </label>
                  <label>
                    <span>Data de início</span>
                    <input type="date" value={tourDate} onChange={(e) => setTourDate(e.target.value)} />
                  </label>
                  <label>
                    <span>Modalidade</span>
                    <select value={tourModality} onChange={(e) => setTourModality(e.target.value)}>
                      <option value="Blitz">Blitz</option>
                      <option value="Rapid">Rápidas</option>
                      <option value="Classical">Pensadas</option>
                    </select>
                  </label>
                  <label>
                    <span>Controle de tempo</span>
                    <input
                      type="text"
                      value={tourTimeControl}
                      placeholder="Ex.: 15+10 ou 60+30"
                      onChange={(e) => setTourTimeControl(e.target.value)}
                    />
                  </label>
                  <label>
                    <span>Número de rodadas</span>
                    <input
                      type="number"
                      min={1}
                      max={30}
                      value={tourRounds}
                      onChange={(e) => setTourRounds(Math.max(1, Number(e.target.value) || 7))}
                    />
                  </label>
                  <label>
                    <span>Objetivo competitivo</span>
                    <input
                      type="text"
                      value={tourObjective}
                      placeholder="Ex.: Fazer 50% dos pontos sem apuro de tempo"
                      onChange={(e) => setTourObjective(e.target.value)}
                    />
                  </label>
                </div>
              )}
            </div>
          )}

          {/* ETAPA 10 — DIAGNÓSTICO INICIAL OPCIONAL */}
          {step === 10 && (
            <div className="onboarding-step">
              <h2>Deseja fazer um diagnóstico rápido agora?</h2>
              <p className="muted">
                São apenas {diagQuestions.length} posições curtas para calibrar suas primeiras recomendações. Você também pode pular e fazer depois.
              </p>

              {!diagActive && !diagFinished && (
                <div className="onboarding-actions-center">
                  <button type="button" className="control accent" onClick={() => setDiagActive(true)}>
                    Iniciar diagnóstico rápido ({diagQuestions.length} posições)
                  </button>
                  <button type="button" className="control subtle" onClick={() => goToStep(11)}>
                    Pular diagnóstico por enquanto
                  </button>
                </div>
              )}

              {diagActive && !diagFinished && currentDiagQ && (
                <div className="onboarding-diag-layout">
                  <div className="onboarding-diag-board">
                    <Board
                      position={diagBoard}
                      flipped={diagBoard.turn() === 'b'}
                      editable={false}
                      onMove={() => undefined}
                    />
                  </div>
                  <div className="onboarding-diag-info">
                    <span className="onboarding-badge">
                      Posição {diagIdx + 1} de {diagQuestions.length} · {currentDiagQ.title}
                    </span>
                    <h3>{currentDiagQ.prompt}</h3>
                    <div className="onboarding-step">
                      {currentDiagQ.options.map((opt) => (
                        <button
                          key={opt.id}
                          type="button"
                          className="onboarding-choice"
                          onClick={() => void handleSelectDiagOption(opt.id)}
                        >
                          <strong>{opt.label}</strong>
                        </button>
                      ))}
                    </div>
                    <button type="button" className="control subtle compact" onClick={() => goToStep(11)}>
                      Pular restante
                    </button>
                  </div>
                </div>
              )}

              {diagFinished && (
                <div className="onboarding-diag-done">
                  <CheckCircle2 size={28} />
                  <h3>Diagnóstico concluído</h3>
                  <p className="muted">
                    {diagSummary || 'Usaremos esse ponto de partida como referência inicial — ele não gera rating oficial e será refinado conforme você treina.'}
                  </p>
                </div>
              )}
            </div>
          )}

          {/* ETAPA 11 — RESUMO FINAL */}
          {step === 11 && (
            <div className="onboarding-step onboarding-summary">
              <span className="onboarding-hero-icon success"><CheckCircle2 size={32} /></span>
              <h2>Seu plano está pronto</h2>
              <p className="onboarding-lead">
                Preparamos uma rotina realista para a sua semana. Você pode começar agora mesmo pelo seu Treino de hoje.
              </p>

              <dl className="onboarding-summary-grid">
                <div>
                  <dt>Objetivo principal</dt>
                  <dd>{formatPrimaryGoal(primaryGoal, customGoalText)}</dd>
                </div>
                <div>
                  <dt>Nível inicial</dt>
                  <dd>{formatExperienceLevel(experienceLevel)}</dd>
                </div>
                <div>
                  <dt>Modalidade prioritária</dt>
                  <dd>{priorityModalities.map(formatModalityDisplay).join(', ')}</dd>
                </div>
                <div>
                  <dt>Tempo semanal disponível</dt>
                  <dd>{Math.floor(weeklyMinutes / 60)}h {weeklyMinutes % 60}min ({activeDaysCount} dias)</dd>
                </div>
                <div>
                  <dt>Áreas que serão treinadas</dt>
                  <dd>{summaryAreas.join(' · ')}</dd>
                </div>
                <div>
                  <dt>Próximo marco de evolução</dt>
                  <dd>{goals[0]?.title ?? 'Concluir sua primeira semana de treinos consistentes'}</dd>
                </div>
              </dl>

              <div className="onboarding-actions-center">
                <button
                  type="button"
                  className="control accent large"
                  disabled={busy}
                  onClick={() => void handleFinish()}
                >
                  {busy ? 'Salvando seu plano…' : 'Começar meu treinamento'} <ArrowRight size={17} />
                </button>
                <button type="button" className="control subtle" disabled={busy} onClick={() => goToStep(2)}>
                  Ajustar meu plano
                </button>
              </div>
            </div>
          )}
        </div>

        {step > 1 && step < TOTAL_STEPS && (
          <footer className="onboarding-footer">
            <button type="button" className="control subtle" onClick={() => goToStep(step - 1)}>
              <ArrowLeft size={15} /> Voltar
            </button>
            <div className="row wrap">
              {[4, 5, 8, 9, 10].includes(step) && (
                <button type="button" className="control subtle" onClick={() => goToStep(step + 1)}>
                  Pular etapa
                </button>
              )}
              <button type="button" className="control accent" onClick={() => goToStep(step + 1)}>
                Continuar <ArrowRight size={15} />
              </button>
            </div>
          </footer>
        )}
      </section>
    </div>
  )
}
