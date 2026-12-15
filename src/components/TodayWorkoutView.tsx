import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  ArrowDown,
  ArrowRight,
  ArrowUp,
  Award,
  Calendar,
  Check,
  CheckCircle2,
  Clock,
  Edit3,
  Flag,
  Flame,
  Pause,
  Play,
  Plus,
  RefreshCw,
  SkipForward,
  Sparkles,
  Target,
  Trash2,
  TrendingUp,
} from 'lucide-react'
import { useExperiencePreferences } from '../context/PreferencesContext'
import { formatModalityDisplay, formatPlatformDisplay } from '../domain/terminology'
import {
  describeError,
  desktop,
  desktopAvailable,
  type DailyTrainingTaskView,
  type DayAvailabilityEntry,
  type EvolutionOverviewView,
  type OnboardingStateView,
  type RatingSeriesView,
  type TodayWorkoutView as TodayWorkoutData,
} from '../infrastructure/desktop'
import type { View } from './Sidebar'

type SubTab = 'today' | 'week' | 'evolution'

const PILLAR_OPTIONS = [
  { id: 'tactics', label: 'Táticas' },
  { id: 'openings', label: 'Aberturas' },
  { id: 'middlegame', label: 'Meio-jogo' },
  { id: 'endgames', label: 'Finais' },
  { id: 'books', label: 'Livros' },
  { id: 'reviews', label: 'Revisões' },
  { id: 'game_analysis', label: 'Análise de partidas' },
]

function buildPreviewTodayWorkout(): TodayWorkoutData {
  return {
    profileKey: 0,
    dateYmd: new Date().toISOString().slice(0, 10),
    dayLabel: 'Hoje',
    isRestDay: false,
    plannedTotalMinutes: 45,
    completedMinutes: 0,
    completedTasks: 0,
    totalTasks: 3,
    progressPct: 0,
    missedYesterdayNotice: null,
    adaptationSummary: 'Plano equilibrado com foco inicial em visão tática, revisão espaçada e finais essenciais.',
    tasks: [
      {
        id: 1,
        profileKey: 0,
        dateYmd: new Date().toISOString().slice(0, 10),
        sortOrder: 0,
        pillar: 'tactics',
        title: 'Sessão de táticas orientada',
        subtitle: 'Reconhecimento de padrões e precisão tática no seu nível',
        reason: 'Treino regular de táticas reduz peças indefesas e erros imediatos.',
        plannedMinutes: 20,
        actualMinutes: 0,
        status: 'pending',
        targetView: 'tactics',
        targetPayloadJson: '{}',
        startedAtMs: null,
        completedAtMs: null,
        updatedAtMs: Date.now(),
      },
      {
        id: 2,
        profileKey: 0,
        dateYmd: new Date().toISOString().slice(0, 10),
        sortOrder: 1,
        pillar: 'endgames',
        title: 'Técnica de finais essenciais',
        subtitle: 'Treine posições fundamentais e conversão de vantagem',
        reason: 'Finais bem jogados convertem vantagens pequenas e salvam posições difíceis.',
        plannedMinutes: 15,
        actualMinutes: 0,
        status: 'pending',
        targetView: 'endgames',
        targetPayloadJson: '{}',
        startedAtMs: null,
        completedAtMs: null,
        updatedAtMs: Date.now(),
      },
      {
        id: 3,
        profileKey: 0,
        dateYmd: new Date().toISOString().slice(0, 10),
        sortOrder: 2,
        pillar: 'reviews',
        title: 'Revisões espaçadas do dia',
        subtitle: 'Consolide exercícios, aberturas e lições prestes a vencer',
        reason: 'Revisão leve para manter a retenção em dia.',
        plannedMinutes: 10,
        actualMinutes: 0,
        status: 'pending',
        targetView: 'reviews',
        targetPayloadJson: '{}',
        startedAtMs: null,
        completedAtMs: null,
        updatedAtMs: Date.now(),
      },
    ],
  }
}

function buildPreviewEvolution(): EvolutionOverviewView {
  const today = new Date()
  const labels = ['Seg', 'Ter', 'Qua', 'Qui', 'Sex', 'Sáb', 'Dom']
  return {
    profileKey: 0,
    streakDays: 0,
    streakNote: 'Seus dias de descanso planejados são respeitados e não quebram sua sequência.',
    studyMinutes7d: 0,
    studyMinutes30d: 0,
    weeklyBudgetMinutes: 285,
    weeklyCompletionPct: 0,
    tasksCompleted7d: 0,
    exercisesSolved7d: 0,
    avgAccuracyPct: null,
    recentBlundersPerGame: null,
    masteredLessonsCount: 0,
    ratingSeries: [],
    goals: [],
    weeklyDays: labels.map((dayLabel, idx) => ({
      dayOfWeek: idx,
      dayCode: ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'][idx],
      dayLabel,
      dateYmd: today.toISOString().slice(0, 10),
      isToday: idx === ((today.getDay() + 6) % 7),
      isRestDay: idx === 6,
      plannedMinutes: idx === 6 ? 0 : idx === 5 ? 60 : 45,
      completedMinutes: 0,
      focusAreas: idx === 6 ? ['Descanso planejado'] : ['Táticas', 'Estudo guiado'],
    })),
    weeklyReview: {
      completedSummary: 'Conclua sua primeira atividade hoje para iniciar o histórico semanal.',
      improvedSummary: 'Tendências de precisão e tática aparecerão automaticamente conforme você pratica.',
      attentionSummary: 'Ainda há poucos dados — o plano mantém recomendações equilibradas e conservadoras.',
      nextAdjustmentSummary: 'O treinador ajustará o peso das áreas assim que acumular partidas e exercícios.',
    },
    recentAdjustments: [],
    achievements: [],
  }
}

function RatingMiniChart({ series }: { series: RatingSeriesView }) {
  const pts = series.points
  const values = pts.map((p) => p.value)
  const minVal = Math.min(...values) - 25
  const maxVal = Math.max(...values) + 25
  const span = Math.max(1, maxVal - minVal)
  const w = 260
  const h = 72
  const coords = pts.map((p, idx) => {
    const x = pts.length === 1 ? w / 2 : 12 + (idx / (pts.length - 1)) * (w - 24)
    const y = h - 12 - ((p.value - minVal) / span) * (h - 24)
    return { x, y, p }
  })
  const poly = coords.map((c) => `${c.x.toFixed(1)},${c.y.toFixed(1)}`).join(' ')

  return (
    <article className="rating-series-card">
      <div className="row between">
        <div>
          <strong>{formatPlatformDisplay(series.platform)} · {formatModalityDisplay(series.modality)}</strong>
          <small className="muted" style={{ display: 'block' }}>
            {series.isProvisional ? 'Rating provisório' : 'Escala própria da plataforma'}
          </small>
        </div>
        <div className="rating-series-value">
          <strong>{series.latestValue}</strong>
          {series.points.length > 1 && (
            <small className={series.deltaFromFirst >= 0 ? 'delta-pos' : 'delta-neg'}>
              {series.deltaFromFirst >= 0 ? `+${series.deltaFromFirst}` : series.deltaFromFirst}
            </small>
          )}
        </div>
      </div>
      <svg viewBox={`0 0 ${w} ${h}`} className="rating-sparkline" role="img" aria-label={`Histórico de rating ${formatPlatformDisplay(series.platform)} ${formatModalityDisplay(series.modality)}`}>
        {coords.length > 1 && <polyline fill="none" stroke="currentColor" strokeWidth="2.4" points={poly} />}
        {coords.map((c, i) => (
          <circle key={i} cx={c.x} cy={c.y} r="3.5" fill="currentColor">
            <title>{`${c.p.date}: ${c.p.value}`}</title>
          </circle>
        ))}
      </svg>
      <div className="row between muted">
        <small>{pts[0]?.date}</small>
        <small>{pts.length} registro(s)</small>
        <small>{pts[pts.length - 1]?.date}</small>
      </div>
    </article>
  )
}

export function TodayWorkoutView({
  initialTab = 'today',
  onboardingState,
  onNavigate,
  onEditOnboarding,
}: {
  initialTab?: SubTab
  onboardingState: OnboardingStateView | null
  onNavigate: (view: View) => void
  onEditOnboarding: () => void
}) {
  const prefs = useExperiencePreferences()
  const [subTab, setSubTab] = useState<SubTab>(initialTab)
  const [workout, setWorkout] = useState<TodayWorkoutData | null>(null)
  const [evolution, setEvolution] = useState<EvolutionOverviewView | null>(null)
  const [editingAvail, setEditingAvail] = useState(false)
  const [availDraft, setAvailDraft] = useState<DayAvailabilityEntry[]>([])
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState('')
  const [error, setError] = useState('')

  // Cronômetro real da tarefa ativa (sem contar tempo fictício em segundo plano!)
  const [activeTimerTaskId, setActiveTimerTaskId] = useState<number | null>(null)
  const [elapsedSec, setElapsedSec] = useState(0)

  // Formulários rápidos em "Minha evolução"
  const [showAddRating, setShowAddRating] = useState(false)
  const [rPlatform, setRPlatform] = useState('chesscom')
  const [rModality, setRModality] = useState('Rapid')
  const [rValue, setRValue] = useState('1250')
  const [rProvisional, setRProvisional] = useState(false)

  const [showAddGoal, setShowAddGoal] = useState(false)
  const [gKind, setGKind] = useState('rating')
  const [gHorizon, setGHorizon] = useState<'short' | 'medium' | 'long'>('short')
  const [gMonths, setGMonths] = useState(3)
  const [gTitle, setGTitle] = useState('')
  const [gPlatform, setGPlatform] = useState('chesscom')
  const [gModality, setGModality] = useState('Rapid')
  const [gTargetRating, setGTargetRating] = useState('1400')

  const loadAll = useCallback(async () => {
    setError('')
    try {
      if (desktopAvailable) {
        const [todayData, evoData] = await Promise.all([
          desktop.getTodayWorkout(),
          desktop.getEvolutionOverview(),
        ])
        setWorkout(todayData)
        setEvolution(evoData)
        if (onboardingState?.availability?.length === 7) {
          setAvailDraft(onboardingState.availability)
        } else {
          setAvailDraft(
            evoData.weeklyDays.map((d) => ({
              dayOfWeek: d.dayOfWeek,
              dayCode: d.dayCode,
              dayLabel: d.dayLabel,
              minutes: d.plannedMinutes,
              isRestDay: d.isRestDay,
              preferredSlot: 'flexible',
            })),
          )
        }
      } else {
        setWorkout((prev) => prev ?? buildPreviewTodayWorkout())
        const previewEvo = buildPreviewEvolution()
        setEvolution((prev) => prev ?? previewEvo)
        setAvailDraft((prev) =>
          prev.length === 7
            ? prev
            : previewEvo.weeklyDays.map((d) => ({
                dayOfWeek: d.dayOfWeek,
                dayCode: d.dayCode,
                dayLabel: d.dayLabel,
                minutes: d.plannedMinutes,
                isRestDay: d.isRestDay,
                preferredSlot: 'flexible',
              })),
        )
      }
    } catch (err) {
      setError(describeError(err))
    }
  }, [onboardingState?.availability])

  useEffect(() => {
    void loadAll()
  }, [loadAll])

  // Pausa automaticamente o cronômetro se a aba ficar oculta (evita tempo artificial em segundo plano)
  useEffect(() => {
    if (activeTimerTaskId == null) return
    const id = window.setInterval(() => {
      if (document.visibilityState === 'visible') {
        setElapsedSec((s) => s + 1)
      }
    }, 1000)
    return () => window.clearInterval(id)
  }, [activeTimerTaskId])

  async function runTaskAction(
    task: DailyTrainingTaskView,
    action: 'start' | 'pause' | 'resume' | 'complete' | 'partial' | 'skip' | 'swap' | 'duration' | 'reorder',
    extra?: { actualMinutes?: number; plannedMinutes?: number; newPillar?: string; direction?: number },
  ) {
    setError('')
    setNotice('')
    const measuredMin =
      activeTimerTaskId === task.id && elapsedSec >= 60
        ? Math.max(1, Math.round(elapsedSec / 60))
        : extra?.actualMinutes

    if (action === 'start' || action === 'resume') {
      setActiveTimerTaskId(task.id)
      if (activeTimerTaskId !== task.id) setElapsedSec(task.actualMinutes * 60)
    } else if (action === 'pause' || action === 'complete' || action === 'partial' || action === 'skip') {
      if (activeTimerTaskId === task.id) setActiveTimerTaskId(null)
    }

    if (!desktopAvailable) {
      setWorkout((prev) => {
        if (!prev) return prev
        const tasks = prev.tasks.map((t) => {
          if (t.id !== task.id) return t
          if (action === 'start' || action === 'resume') return { ...t, status: 'in_progress' as const }
          if (action === 'pause') return { ...t, status: 'paused' as const, actualMinutes: measuredMin ?? t.actualMinutes }
          if (action === 'partial') return { ...t, status: 'partial' as const, actualMinutes: measuredMin ?? Math.max(1, Math.round(t.plannedMinutes / 2)) }
          if (action === 'complete') return { ...t, status: 'completed' as const, actualMinutes: measuredMin ?? t.plannedMinutes }
          if (action === 'skip') return { ...t, status: 'skipped' as const }
          if (action === 'duration') return { ...t, plannedMinutes: extra?.plannedMinutes ?? t.plannedMinutes }
          return t
        })
        const planned = tasks.filter((t) => t.status !== 'skipped').reduce((a, b) => a + b.plannedMinutes, 0)
        const done = tasks.reduce((a, b) => a + b.actualMinutes, 0)
        return {
          ...prev,
          tasks,
          plannedTotalMinutes: planned,
          completedMinutes: done,
          completedTasks: tasks.filter((t) => t.status === 'completed').length,
          progressPct: planned > 0 ? Math.min(100, Math.round((done / planned) * 100)) : 0,
        }
      })
      return
    }

    setBusy(true)
    try {
      const updated = await desktop.updateDailyTask({
        taskId: task.id,
        action,
        actualMinutes: measuredMin ?? null,
        plannedMinutes: extra?.plannedMinutes ?? null,
        newPillar: extra?.newPillar ?? null,
        direction: extra?.direction ?? null,
      })
      setWorkout(updated)
      const evo = await desktop.getEvolutionOverview()
      setEvolution(evo)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  function handleLaunchTask(task: DailyTrainingTaskView) {
    void runTaskAction(task, task.status === 'paused' ? 'resume' : 'start')
    const validViews: View[] = [
      'overview', 'tactics', 'openings', 'middlegame', 'endgames', 'books',
      'library', 'tournaments', 'analysis', 'catalog', 'coach', 'reviews', 'integrations', 'settings',
    ]
    const target = validViews.includes(task.targetView as View) ? (task.targetView as View) : 'tactics'
    onNavigate(target)
  }

  async function handleSaveAvailability() {
    if (!desktopAvailable) {
      setEditingAvail(false)
      setNotice('Disponibilidade atualizada na prévia local.')
      return
    }
    setBusy(true)
    setError('')
    try {
      await desktop.saveTrainingAvailability(availDraft)
      setEditingAvail(false)
      setNotice('Sua disponibilidade semanal foi salva e o Treino de hoje foi ajustado ao novo tempo.')
      await loadAll()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleAddRating() {
    const val = Number.parseInt(rValue, 10)
    if (Number.isNaN(val) || val < 100 || val > 3500) {
      setError('Informe um rating válido entre 100 e 3500.')
      return
    }
    if (!desktopAvailable) {
      setShowAddRating(false)
      setNotice('Registro de rating salvo na prévia.')
      return
    }
    setBusy(true)
    setError('')
    try {
      await desktop.addRatingEntry({
        platform: rPlatform,
        modality: rModality,
        ratingValue: val,
        source: 'manual',
        isProvisional: rProvisional,
      })
      setShowAddRating(false)
      setNotice('Rating adicionado ao histórico separado da plataforma.')
      await loadAll()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleAddGoal() {
    const title =
      gTitle.trim() ||
      (gKind === 'rating'
        ? `Chegar a ${gTargetRating} em ${formatModalityDisplay(gModality)} (${formatPlatformDisplay(gPlatform)})`
        : 'Nova meta de aprendizado')
    if (!desktopAvailable) {
      setShowAddGoal(false)
      setNotice('Meta adicionada na prévia.')
      return
    }
    setBusy(true)
    setError('')
    try {
      const base = evolution?.ratingSeries.find(
        (s) => s.platform === gPlatform && s.modality === gModality,
      )?.latestValue
      await desktop.saveTrainingGoal({
        goalKind: gKind,
        horizon: gHorizon,
        horizonMonths: gMonths,
        title,
        platform: gKind === 'rating' ? gPlatform : '',
        modality: gKind === 'rating' ? gModality : '',
        baselineRating: gKind === 'rating' ? (base ?? null) : null,
        targetRating: gKind === 'rating' ? Number.parseInt(gTargetRating, 10) || null : null,
        priority: 1,
      })
      setShowAddGoal(false)
      setGTitle('')
      setNotice('Meta salva com sucesso. Alterações futuras preservam seu histórico.')
      await loadAll()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleArchiveGoal(id: number) {
    if (!desktopAvailable) return
    setBusy(true)
    try {
      await desktop.deleteTrainingGoal(id)
      await loadAll()
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  const nextPendingTask = useMemo(
    () => workout?.tasks.find((t) => t.status === 'in_progress' || t.status === 'pending' || t.status === 'paused') ?? null,
    [workout],
  )

  return (
    <div className="workout-shell">
      <div className="edu-tabbar" role="tablist" aria-label="Treino pessoal e evolução">
        <button type="button" role="tab" aria-selected={subTab === 'today'} className={subTab === 'today' ? 'control accent' : 'control subtle'} onClick={() => setSubTab('today')}>
          <Play size={15} /> Treino de hoje
        </button>
        <button type="button" role="tab" aria-selected={subTab === 'week'} className={subTab === 'week' ? 'control accent' : 'control subtle'} onClick={() => setSubTab('week')}>
          <Calendar size={15} /> Rotina semanal
        </button>
        <button type="button" role="tab" aria-selected={subTab === 'evolution'} className={subTab === 'evolution' ? 'control accent' : 'control subtle'} onClick={() => setSubTab('evolution')}>
          <TrendingUp size={15} /> Minha evolução
        </button>
        <button type="button" className="control subtle compact" onClick={onEditOnboarding}>
          <Edit3 size={14} /> Ajustar plano
        </button>
      </div>

      {error && <p className="feedback error" role="alert">{error}</p>}
      {notice && <p className="feedback" role="status">{notice}</p>}

      {/* ABA 1: TREINO DE HOJE */}
      {subTab === 'today' && workout && (
        <div className="workout-stack">
          <section className="panel workout-hero-panel" aria-label="Resumo do Treino de hoje">
            <div className="panel-body workout-hero-body">
              <div>
                <span className="onboarding-badge">
                  <Clock size={14} /> {workout.dayLabel} · {workout.isRestDay ? 'Dia de descanso planejado' : `${workout.plannedTotalMinutes} min planejados`}
                </span>
                <h2>
                  {workout.isRestDay
                    ? 'Hoje é seu dia de descanso'
                    : workout.progressPct >= 100
                      ? 'Treino de hoje concluído!'
                      : 'Seu treino de hoje está pronto'}
                </h2>
                <p className="muted">
                  {workout.isRestDay
                    ? 'Descansar faz parte da evolução. Sua sequência continua protegida — se quiser, faça apenas uma revisão leve.'
                    : `${workout.completedMinutes} de ${workout.plannedTotalMinutes} min registrados (${workout.completedTasks}/${workout.totalTasks} atividades).`}
                </p>
                {!workout.isRestDay && (
                  <div className="workout-progress-bar" aria-label={`Progresso de hoje: ${workout.progressPct}%`}>
                    <div className="workout-progress-fill" style={{ width: `${Math.min(100, workout.progressPct)}%` }} />
                  </div>
                )}
              </div>
              {nextPendingTask && !workout.isRestDay && (
                <button
                  type="button"
                  className="control accent large"
                  onClick={() => handleLaunchTask(nextPendingTask)}
                >
                  {nextPendingTask.status === 'in_progress' || nextPendingTask.status === 'paused'
                    ? 'Continuar atividade'
                    : 'Começar treino de hoje'}{' '}
                  <ArrowRight size={17} />
                </button>
              )}
              {workout.isRestDay && (
                <button type="button" className="control subtle" onClick={() => onNavigate('reviews')}>
                  Fazer revisão leve opcional <ArrowRight size={15} />
                </button>
              )}
            </div>
            {workout.missedYesterdayNotice && (
              <p className="workout-banner-note">{workout.missedYesterdayNotice}</p>
            )}
            {workout.adaptationSummary && (
              <p className="workout-banner-note accent">
                <Sparkles size={14} /> {workout.adaptationSummary}
              </p>
            )}
          </section>

          {!workout.isRestDay && (
            <section className="panel" aria-label="Atividades planejadas para hoje">
              <header className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol"><Target size={19} /></span>
                  <div>
                    <h2>Atividades de hoje</h2>
                    <p>Cada atividade abre diretamente o treino correspondente no aplicativo</p>
                  </div>
                </div>
              </header>
              <div className="panel-body workout-task-list">
                {workout.tasks.map((task, idx) => {
                  const isRunning = activeTimerTaskId === task.id
                  const isDone = task.status === 'completed'
                  const isSkipped = task.status === 'skipped'
                  return (
                    <article
                      key={task.id}
                      className={`workout-task-card ${isDone ? 'done' : ''} ${isSkipped ? 'skipped' : ''} ${isRunning ? 'running' : ''}`}
                    >
                      <div className="workout-task-main">
                        <div className="workout-task-head">
                          <strong>{task.title}</strong>
                          <span className="workout-time-pill">
                            <Clock size={13} /> {task.plannedMinutes} min
                            {task.actualMinutes > 0 && ` · ${task.actualMinutes} min feitos`}
                            {isRunning && ` · ${Math.floor(elapsedSec / 60)}:${String(elapsedSec % 60).padStart(2, '0')}`}
                          </span>
                        </div>
                        <p className="muted">{task.subtitle}</p>
                        {task.reason && <small className="workout-task-reason">Por quê: {task.reason}</small>}
                      </div>

                      <div className="workout-task-actions">
                        {!isDone && !isSkipped && (
                          <button
                            type="button"
                            className="control accent compact"
                            disabled={busy}
                            onClick={() => handleLaunchTask(task)}
                          >
                            <Play size={14} /> {task.status === 'paused' ? 'Retomar' : 'Abrir e treinar'}
                          </button>
                        )}
                        {isRunning && (
                          <button
                            type="button"
                            className="control subtle compact"
                            disabled={busy}
                            onClick={() => void runTaskAction(task, 'pause')}
                          >
                            <Pause size={14} /> Pausar
                          </button>
                        )}
                        {!isDone && !isSkipped && (
                          <button
                            type="button"
                            className="control subtle compact"
                            disabled={busy}
                            onClick={() => void runTaskAction(task, 'complete')}
                          >
                            <Check size={14} /> Concluir
                          </button>
                        )}
                        {!isDone && !isSkipped && (
                          <button
                            type="button"
                            className="control subtle compact"
                            disabled={busy}
                            onClick={() =>
                              void runTaskAction(task, 'partial', {
                                actualMinutes: Math.max(5, Math.round(task.plannedMinutes / 2)),
                              })
                            }
                          >
                            Parcial
                          </button>
                        )}
                        {!isDone && !isSkipped && (
                          <button
                            type="button"
                            className="control subtle compact"
                            disabled={busy}
                            onClick={() => void runTaskAction(task, 'skip')}
                          >
                            <SkipForward size={14} /> Pular
                          </button>
                        )}
                        {isDone && (
                          <span className="workout-done-badge">
                            <CheckCircle2 size={15} /> Concluída
                          </span>
                        )}
                      </div>

                      {!isDone && (
                        <details className="workout-task-adjust">
                          <summary>Ajustar duração, trocar atividade ou reordenar</summary>
                          <div className="workout-adjust-row">
                            <label>
                              <span>Trocar por:</span>
                              <select
                                value={task.pillar}
                                onChange={(e) => void runTaskAction(task, 'swap', { newPillar: e.target.value })}
                              >
                                {PILLAR_OPTIONS.map((p) => (
                                  <option key={p.id} value={p.id}>{p.label}</option>
                                ))}
                              </select>
                            </label>
                            <label>
                              <span>Duração (min):</span>
                              <select
                                value={task.plannedMinutes}
                                onChange={(e) =>
                                  void runTaskAction(task, 'duration', { plannedMinutes: Number(e.target.value) })
                                }
                              >
                                {[5, 10, 15, 20, 25, 30, 45, 60, 90].map((m) => (
                                  <option key={m} value={m}>{m} min</option>
                                ))}
                              </select>
                            </label>
                            <div className="row">
                              <button
                                type="button"
                                className="icon-button"
                                aria-label="Mover atividade para cima"
                                disabled={idx === 0 || busy}
                                onClick={() => void runTaskAction(task, 'reorder', { direction: -1 })}
                              >
                                <ArrowUp size={14} />
                              </button>
                              <button
                                type="button"
                                className="icon-button"
                                aria-label="Mover atividade para baixo"
                                disabled={idx + 1 >= workout.tasks.length || busy}
                                onClick={() => void runTaskAction(task, 'reorder', { direction: 1 })}
                              >
                                <ArrowDown size={14} />
                              </button>
                            </div>
                          </div>
                        </details>
                      )}
                    </article>
                  )
                })}
              </div>
            </section>
          )}
        </div>
      )}

      {/* ABA 2: ROTINA SEMANAL */}
      {subTab === 'week' && evolution && (
        <div className="workout-stack">
          <section className="panel" aria-label="Calendário semanal de treinamento">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><Calendar size={19} /></span>
                <div>
                  <h2>Rotina da semana</h2>
                  <p>Orçamento semanal: {Math.floor(evolution.weeklyBudgetMinutes / 60)}h {evolution.weeklyBudgetMinutes % 60}min</p>
                </div>
              </div>
              <button
                type="button"
                className="control subtle compact"
                onClick={() => setEditingAvail((v) => !v)}
              >
                <Edit3 size={14} /> {editingAvail ? 'Cancelar edição' : 'Editar disponibilidade'}
              </button>
            </header>
            <div className="panel-body">
              {!editingAvail ? (
                <div className="weekly-grid">
                  {evolution.weeklyDays.map((day) => (
                    <article
                      key={day.dayCode}
                      className={`weekly-day-card ${day.isToday ? 'today' : ''} ${day.isRestDay ? 'rest' : ''}`}
                    >
                      <div className="row between">
                        <strong>{day.dayLabel}</strong>
                        {day.isToday && <span className="onboarding-badge">Hoje</span>}
                      </div>
                      <p className="weekly-day-mins">
                        {day.isRestDay ? 'Descanso' : `${day.plannedMinutes} min`}
                      </p>
                      <small className="muted">{day.focusAreas.join(' · ')}</small>
                      {!day.isRestDay && (
                        <small className="weekly-day-done">
                          {day.completedMinutes > 0 ? `${day.completedMinutes} min concluídos` : 'A fazer'}
                        </small>
                      )}
                    </article>
                  ))}
                </div>
              ) : (
                <div className="onboarding-step">
                  <div className="onboarding-days-grid">
                    {availDraft.map((day) => (
                      <div key={day.dayCode} className={day.isRestDay ? 'onboarding-day-row rest' : 'onboarding-day-row'}>
                        <strong>{day.dayLabel}</strong>
                        <label className="onboarding-check-inline">
                          <input
                            type="checkbox"
                            checked={day.isRestDay}
                            onChange={(e) => {
                              const rest = e.target.checked
                              setAvailDraft((prev) =>
                                prev.map((d) =>
                                  d.dayOfWeek === day.dayOfWeek
                                    ? { ...d, isRestDay: rest, minutes: rest ? 0 : Math.max(15, d.minutes || 45) }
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
                                const val = Math.max(10, Math.min(480, Number(e.target.value) || 30))
                                setAvailDraft((prev) =>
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
                  <div className="row wrap">
                    <button type="button" className="control accent" disabled={busy} onClick={() => void handleSaveAvailability()}>
                      Salvar rotina semanal
                    </button>
                  </div>
                </div>
              )}
            </div>
          </section>

          <section className="panel" aria-label="Revisão semanal simples">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><RefreshCw size={19} /></span>
                <div>
                  <h2>Revisão semanal</h2>
                  <p>Resumo claro do seu ritmo e dos próximos ajustes</p>
                </div>
              </div>
            </header>
            <div className="panel-body weekly-review-grid">
              <article><strong>O que foi concluído</strong><p className="muted">{evolution.weeklyReview.completedSummary}</p></article>
              <article><strong>O que melhorou</strong><p className="muted">{evolution.weeklyReview.improvedSummary}</p></article>
              <article><strong>O que precisa de atenção</strong><p className="muted">{evolution.weeklyReview.attentionSummary}</p></article>
              <article><strong>Próximo ajuste</strong><p className="muted">{evolution.weeklyReview.nextAdjustmentSummary}</p></article>
            </div>
          </section>
        </div>
      )}

      {/* ABA 3: MINHA EVOLUÇÃO */}
      {subTab === 'evolution' && evolution && (
        <div className="workout-stack">
          <section className="panel" aria-label="Indicadores de evolução">
            <div className="panel-body evolution-kpi-grid">
              {prefs.enableGamification && (
                <div className="edu-pillar">
                  <span>Sequência consistente</span>
                  <strong><Flame size={18} /> {evolution.streakDays} {evolution.streakDays === 1 ? 'dia' : 'dias'}</strong>
                  <small>{evolution.streakNote}</small>
                </div>
              )}
              <div className="edu-pillar">
                <span>Tempo estudado (7 dias)</span>
                <strong>{evolution.studyMinutes7d} min</strong>
                <small>{evolution.weeklyCompletionPct}% da meta semanal ({evolution.studyMinutes30d} min em 30d)</small>
              </div>
              <div className="edu-pillar">
                <span>Precisão média</span>
                <strong>{evolution.avgAccuracyPct != null ? `${evolution.avgAccuracyPct}%` : '—'}</strong>
                <small>
                  {evolution.recentBlundersPerGame != null
                    ? `${evolution.recentBlundersPerGame} erro(s) grave(s)/partida`
                    : 'Analise partidas para acompanhar precisão'}
                </small>
              </div>
              <div className="edu-pillar">
                <span>Atividades e exercícios</span>
                <strong>{evolution.tasksCompleted7d + evolution.exercisesSolved7d}</strong>
                <small>{evolution.masteredLessonsCount} lição(ões) dominada(s)</small>
              </div>
            </div>
          </section>

          {/* RATINGS SEPARADOS POR PLATAFORMA E MODALIDADE */}
          <section className="panel" aria-label="Histórico de ratings por plataforma">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><TrendingUp size={19} /></span>
                <div>
                  <h2>Ratings por plataforma e modalidade</h2>
                  <p>Cada sistema é acompanhado separadamente, sem misturar escalas diferentes</p>
                </div>
              </div>
              <button type="button" className="control subtle compact" onClick={() => setShowAddRating((v) => !v)}>
                <Plus size={14} /> Registrar rating
              </button>
            </header>
            <div className="panel-body">
              {showAddRating && (
                <div className="onboarding-inline-form" style={{ marginBottom: '1rem' }}>
                  <label>
                    <span>Plataforma</span>
                    <select value={rPlatform} onChange={(e) => setRPlatform(e.target.value)}>
                      <option value="chesscom">Chess.com</option>
                      <option value="lichess">Lichess</option>
                      <option value="fide">FIDE</option>
                      <option value="cbx">CBX</option>
                      <option value="club">Federação / Clube</option>
                    </select>
                  </label>
                  <label>
                    <span>Modalidade</span>
                    <select value={rModality} onChange={(e) => setRModality(e.target.value)}>
                      <option value="Blitz">Blitz</option>
                      <option value="Rapid">Rápidas</option>
                      <option value="Classical">Pensadas</option>
                      <option value="Bullet">Bullet</option>
                      <option value="Tactics">Táticas</option>
                    </select>
                  </label>
                  <label>
                    <span>Rating</span>
                    <input type="number" min={100} max={3500} value={rValue} onChange={(e) => setRValue(e.target.value)} />
                  </label>
                  <label className="onboarding-check-inline">
                    <input type="checkbox" checked={rProvisional} onChange={(e) => setRProvisional(e.target.checked)} />
                    <span>Provisório</span>
                  </label>
                  <button type="button" className="control accent compact" disabled={busy} onClick={() => void handleAddRating()}>
                    Salvar
                  </button>
                </div>
              )}

              {evolution.ratingSeries.length > 0 ? (
                <div className="rating-series-grid">
                  {evolution.ratingSeries.map((series) => (
                    <RatingMiniChart key={`${series.platform}-${series.modality}`} series={series} />
                  ))}
                </div>
              ) : (
                <p className="muted">
                  Ainda não há ratings registrados. Você pode adicionar seu rating manualmente acima ou importar suas partidas em Integrações.
                </p>
              )}
            </div>
          </section>

          {/* METAS */}
          <section className="panel" aria-label="Minhas metas de estudo e rating">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><Flag size={19} /></span>
                <div>
                  <h2>Minhas metas</h2>
                  <p>Direção de médio e longo prazo — sem projeções fictícias nem promessas automáticas</p>
                </div>
              </div>
              <button type="button" className="control subtle compact" onClick={() => setShowAddGoal((v) => !v)}>
                <Plus size={14} /> Nova meta
              </button>
            </header>
            <div className="panel-body">
              {showAddGoal && (
                <div className="onboarding-inline-form" style={{ marginBottom: '1rem' }}>
                  <label>
                    <span>Tipo</span>
                    <select value={gKind} onChange={(e) => setGKind(e.target.value)}>
                      <option value="rating">Meta de rating</option>
                      <option value="exercises">Resolver exercícios</option>
                      <option value="repertoire">Dominar repertório</option>
                      <option value="book">Concluir livro</option>
                      <option value="endgames">Melhorar finais</option>
                      <option value="reduce_blunders">Reduzir erros graves</option>
                      <option value="tournament">Campeonato</option>
                    </select>
                  </label>
                  <label>
                    <span>Prazo</span>
                    <select
                      value={gHorizon}
                      onChange={(e) => {
                        const h = e.target.value as 'short' | 'medium' | 'long'
                        setGHorizon(h)
                        setGMonths(h === 'short' ? 3 : h === 'medium' ? 6 : 12)
                      }}
                    >
                      <option value="short">Curto (3 meses)</option>
                      <option value="medium">Médio (6 meses)</option>
                      <option value="long">Longo (12 meses)</option>
                    </select>
                  </label>
                  {gKind === 'rating' ? (
                    <>
                      <label>
                        <span>Plataforma</span>
                        <select value={gPlatform} onChange={(e) => setGPlatform(e.target.value)}>
                          <option value="chesscom">Chess.com</option>
                          <option value="lichess">Lichess</option>
                          <option value="fide">FIDE</option>
                          <option value="cbx">CBX</option>
                        </select>
                      </label>
                      <label>
                        <span>Modalidade</span>
                        <select value={gModality} onChange={(e) => setGModality(e.target.value)}>
                          <option value="Blitz">Blitz</option>
                          <option value="Rapid">Rápidas</option>
                          <option value="Classical">Pensadas</option>
                        </select>
                      </label>
                      <label>
                        <span>Alvo</span>
                        <input type="number" min={100} max={3500} value={gTargetRating} onChange={(e) => setGTargetRating(e.target.value)} />
                      </label>
                    </>
                  ) : (
                    <label>
                      <span>Descrição da meta</span>
                      <input type="text" value={gTitle} placeholder="Ex.: Concluir 10 capítulos do livro" onChange={(e) => setGTitle(e.target.value)} />
                    </label>
                  )}
                  <button type="button" className="control accent compact" disabled={busy} onClick={() => void handleAddGoal()}>
                    Salvar meta
                  </button>
                </div>
              )}

              {evolution.goals.length > 0 ? (
                <div className="goals-list">
                  {evolution.goals.map((goal) => (
                    <article key={goal.id} className="goal-card">
                      <div className="row between">
                        <div>
                          <strong>{goal.title}</strong>
                          <small className="muted" style={{ display: 'block' }}>
                            Prazo: {goal.horizonMonths} meses · Alvo até {goal.targetDate || 'a definir'}
                          </small>
                        </div>
                        <button
                          type="button"
                          className="icon-button"
                          aria-label="Arquivar meta"
                          onClick={() => void handleArchiveGoal(goal.id)}
                        >
                          <Trash2 size={14} />
                        </button>
                      </div>
                      {goal.realismNote && <p className="muted goal-note">{goal.realismNote}</p>}
                    </article>
                  ))}
                </div>
              ) : (
                <p className="muted">
                  Nenhuma meta cadastrada ainda. Crie uma meta de rating ou de estudo para acompanhar sua jornada.
                </p>
              )}
            </div>
          </section>

          {/* MARCOS PEDAGÓGICOS (respeita preferência de gamificação) */}
          {prefs.enableGamification && (
            <section className="panel" aria-label="Marcos de aprendizado">
              <header className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol"><Award size={19} /></span>
                  <div>
                    <h2>Marcos de aprendizado</h2>
                    <p>Reconhecimento discreto ligado ao seu estudo real</p>
                  </div>
                </div>
              </header>
              <div className="panel-body">
                {evolution.achievements.length > 0 ? (
                  <div className="achievements-grid">
                    {evolution.achievements.map((a) => (
                      <article key={a.achievementKey} className="achievement-card">
                        <Award size={18} />
                        <div>
                          <strong>{a.title}</strong>
                          <small className="muted">{a.description}</small>
                        </div>
                      </article>
                    ))}
                  </div>
                ) : (
                  <p className="muted">
                    Conclua seu plano personalizado ou sua primeira sessão de hoje para desbloquear seus primeiros marcos.
                  </p>
                )}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  )
}
