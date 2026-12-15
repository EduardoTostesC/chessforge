import { useCallback, useEffect, useState } from 'react'
import {
  Calendar,
  CheckCircle2,
  Compass,
  Play,
  RefreshCw,
  Save,
  Sliders,
  TrendingUp,
} from 'lucide-react'
import { useExperiencePreferences } from '../context/PreferencesContext'
import {
  desktop,
  desktopAvailable,
  describeError,
  type CoachEvolutionReport,
  type CoachProfile,
  type DailyRoutineBlock,
} from '../infrastructure/desktop'

type CoachTab = 'plan' | 'config' | 'evolution'

const ALL_DAYS = [
  { code: 'mon', label: 'Seg' },
  { code: 'tue', label: 'Ter' },
  { code: 'wed', label: 'Qua' },
  { code: 'thu', label: 'Qui' },
  { code: 'fri', label: 'Sex' },
  { code: 'sat', label: 'Sáb' },
  { code: 'sun', label: 'Dom' },
]

type Props = {
  onLaunchAcademy: (category?: string | null) => void
  onLaunchOpenings: () => void
  onLaunchReview: () => void
}

export function AdaptiveCoachView({
  onLaunchAcademy,
  onLaunchOpenings,
  onLaunchReview,
}: Props) {
  const prefs = useExperiencePreferences()
  const native = desktopAvailable
  const [tab, setTab] = useState<CoachTab>('plan')
  const [report, setReport] = useState<CoachEvolutionReport | null>(null)
  const [draft, setDraft] = useState<CoachProfile | null>(null)
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)

  const loadReport = useCallback(async () => {
    if (!native) return
    setBusy(true)
    setError(null)
    try {
      const rep = await desktop.getCoachReport()
      setReport(rep)
      setDraft(rep.profile)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }, [native])

  useEffect(() => {
    void loadReport()
  }, [loadReport])

  async function handleSaveConfig() {
    if (!draft || !native) return
    setBusy(true)
    setError(null)
    setNotice(null)
    try {
      await desktop.saveCoachProfile(draft)
      await loadReport()
      setNotice('Configurações salvas e plano adaptativo recalculado com as evidências locais.')
      setTab('plan')
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleRecalculate() {
    if (!native) return
    setBusy(true)
    setError(null)
    try {
      await desktop.generateAdaptiveCoachPlan('manual_recalculate')
      await loadReport()
      setNotice('Plano adaptativo recalculado com os diagnósticos e revisões mais recentes.')
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleCompleteBlock(block: DailyRoutineBlock) {
    if (!report || !native) return
    setError(null)
    try {
      await desktop.logCoachSession({
        planId: report.activePlan.id,
        blockPillar: block.pillar,
        title: block.title,
        plannedMinutes: block.minutes,
        completedMinutes: block.minutes,
        completed: true,
        notes: 'Bloco concluído pelo plano diário.',
      })
      setNotice(`Bloco "${block.title}" (${block.minutes} min) registrado na aderência semanal.`)
      await loadReport()
    } catch (err) {
      setError(describeError(err))
    }
  }

  function handleLaunchBlock(block: DailyRoutineBlock) {
    if (block.targetView === 'openings') {
      onLaunchOpenings()
    } else if (block.targetView === 'review') {
      onLaunchReview()
    } else {
      onLaunchAcademy(block.targetCategory)
    }
  }

  function toggleDay(code: string) {
    if (!draft) return
    const exists = draft.trainingDays.includes(code)
    const next = exists
      ? draft.trainingDays.filter((d) => d !== code)
      : [...draft.trainingDays, code]
    if (next.length === 0) return
    setDraft({ ...draft, trainingDays: next })
  }

  if (!native) {
    return (
      <section className="page-shell">
        <header className="page-header">
          <div>
            <h1>Treinador pessoal</h1>
            <p className="muted">
              O plano adaptativo detalhado salva seus progressos localmente no aplicativo instalado para Windows e Android.
            </p>
          </div>
        </header>
      </section>
    )
  }

  const plan = report?.activePlan ?? null

  return (
    <section className="page-shell coach-shell">
      <header className="page-header">
        <div>
          <h1>Plano detalhado de treinamento</h1>
          <p className="muted">
            {prefs.showAdvancedTechnical
              ? 'Planejamento adaptativo movido por recorrência, gravidade, confiança dos diagnósticos, revisões FSRS-5 e aderência real.'
              : 'Planejamento que se ajusta automaticamente às suas partidas, revisões pendentes e constância semanal.'}
          </p>
        </div>
        <div className="action-row">
          <button
            type="button"
            className="btn-primary"
            disabled={busy}
            onClick={() => void handleRecalculate()}
          >
            <RefreshCw size={15} /> Recalcular com evidências atuais
          </button>
        </div>
      </header>

      {plan && (
        <div className="banner banner-info" role="note">
          <span>
            <strong>{plan.planVersion}:</strong> {plan.disclaimer}
          </span>
        </div>
      )}

      {notice && (
        <div className="banner banner-success" role="status">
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

      <div className="tab-bar" role="tablist" aria-label="Abas do Treinador Adaptativo">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'plan'}
          className={tab === 'plan' ? 'tab-btn active' : 'tab-btn'}
          onClick={() => setTab('plan')}
        >
          <Compass size={15} /> Plano diário, semanal e mensal
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'config'}
          className={tab === 'config' ? 'tab-btn active' : 'tab-btn'}
          onClick={() => setTab('config')}
        >
          <Sliders size={15} /> Configuração e metas
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'evolution'}
          className={tab === 'evolution' ? 'tab-btn active' : 'tab-btn'}
          onClick={() => setTab('evolution')}
        >
          <TrendingUp size={15} /> Evolução e aderência
        </button>
      </div>

      {tab === 'plan' && plan && (
        <div className="coach-grid">
          <section className="panel" style={{ gridColumn: '1 / -1' }}>
            <div className="panel-head">
              <div>
                <h2>Distribuição adaptativa do tempo ({plan.dailyMinutes} min/dia)</h2>
                <p className="muted">
                  Modalidade principal: <strong>{plan.primaryModality}</strong> ·{' '}
                  {plan.trainingDaysCount} dia(s)/semana ·{' '}
                  {plan.daysToTournament != null
                    ? `Próximo torneio em ${plan.daysToTournament} dia(s)`
                    : 'Sem torneio próximo cadastrado'}
                </p>
              </div>
              <span className="cat-pill">
                Plano #{plan.id} · {plan.signals.analyzedGames} partida(s) analisada(s)
              </span>
            </div>

            <div className="allocation-grid">
              {plan.allocations.map((a) => (
                <article key={a.pillar} className="allocation-card">
                  <div className="exercise-item-top">
                    <strong>{a.label}</strong>
                    <span className="cat-pill tone-good">
                      {a.dailyMinutes} min/dia ({a.sharePct.toFixed(1)}%)
                    </span>
                  </div>
                  <div className="progress-track">
                    <div className="progress-fill" style={{ width: `${Math.min(100, a.sharePct * 2)}%` }} />
                  </div>
                  <p className="muted">{a.reason}</p>
                  <small>
                    Semana: {a.weeklyMinutes} min · Diag. {(a.diagnosticSignal * 100).toFixed(0)}% ·
                    Backlog {(a.backlogSignal * 100).toFixed(0)}% · Pref. {a.preferenceWeight.toFixed(1)}×
                  </small>
                </article>
              ))}
            </div>

            <ul className="rationale-list">
              {plan.rationale.map((line, i) => (
                <li key={i}>{line}</li>
              ))}
            </ul>
          </section>

          <section className="panel">
            <h2>Rotina diária acionável</h2>
            <ul className="routine-list">
              {plan.dailyRoutine.map((block) => (
                <li key={block.order} className="routine-item">
                  <div className="exercise-item-top">
                    <strong>
                      {block.order}. {block.title}
                    </strong>
                    <span className="cat-pill">{block.minutes} min</span>
                  </div>
                  <p className="muted">{block.actionDescription}</p>
                  <div className="action-row">
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => handleLaunchBlock(block)}
                    >
                      <Play size={14} /> Iniciar agora
                    </button>
                    <button
                      type="button"
                      className="btn-ghost"
                      onClick={() => void handleCompleteBlock(block)}
                    >
                      <CheckCircle2 size={14} /> Marcar concluído
                    </button>
                  </div>
                </li>
              ))}
            </ul>
          </section>

          <section className="panel">
            <h2>
              <Calendar size={17} /> Rotina semanal e ciclos mensais
            </h2>
            <div className="weekly-grid">
              {plan.weeklyRoutine.map((day) => (
                <article key={day.dayCode} className="week-day-card">
                  <div className="exercise-item-top">
                    <strong>{day.dayLabel}</strong>
                    <span className="cat-pill">{day.totalMinutes} min</span>
                  </div>
                  <small className="muted">{day.focus}</small>
                </article>
              ))}
            </div>

            <h3 style={{ marginTop: '1rem' }}>Marcos mensais (4 semanas)</h3>
            <div className="milestones-list">
              {plan.monthlyMilestones.map((m) => (
                <article key={m.weekNumber} className="guide-card">
                  <strong>
                    Semana {m.weekNumber}: {m.focusTitle}
                  </strong>
                  <p className="muted">{m.objective}</p>
                  <small>
                    <strong>Meta mensurável:</strong> {m.measurableTarget}
                  </small>
                </article>
              ))}
            </div>
          </section>
        </div>
      )}

      {tab === 'config' && draft && (
        <section className="panel">
          <h2>Configuração do Treinador Adaptativo</h2>
          <p className="muted">
            Personalize tempo diário, dias disponíveis, modalidade, objetivo, torneio futuro e
            preferências de estudo. O plano adapta automaticamente a distribuição quando salvo.
          </p>

          <div className="filter-grid">
            <label>
              <span>Tempo disponível por dia (minutos)</span>
              <input
                type="number"
                min={10}
                max={360}
                value={draft.dailyMinutes}
                onChange={(e) =>
                  setDraft({ ...draft, dailyMinutes: Number(e.target.value) || 45 })
                }
              />
            </label>
            <label>
              <span>Modalidade competitiva principal</span>
              <select
                value={draft.primaryModality}
                onChange={(e) => setDraft({ ...draft, primaryModality: e.target.value })}
              >
                <option value="Classical">Clássica</option>
                <option value="Rapid">Rápida</option>
                <option value="Blitz">Blitz</option>
              </select>
            </label>
            <label style={{ gridColumn: '1 / -1' }}>
              <span>Objetivo enxadrístico (focado em processo, sem promessa de rating)</span>
              <input
                value={draft.chessGoal}
                onChange={(e) => setDraft({ ...draft, chessGoal: e.target.value })}
              />
            </label>
            <label>
              <span>Próximo torneio (opcional)</span>
              <input
                value={draft.nextTournamentName}
                onChange={(e) => setDraft({ ...draft, nextTournamentName: e.target.value })}
                placeholder="ex.: Aberto Regional FIDE"
              />
            </label>
            <label>
              <span>Data do torneio (AAAA-MM-DD)</span>
              <input
                type="date"
                value={draft.nextTournamentDate}
                onChange={(e) => setDraft({ ...draft, nextTournamentDate: e.target.value })}
              />
            </label>
          </div>

          <div style={{ marginTop: '1rem' }}>
            <span className="kpi-label">Dias de treinamento</span>
            <div className="pill-row" style={{ marginTop: '0.4rem' }}>
              {ALL_DAYS.map((d) => {
                const active = draft.trainingDays.includes(d.code)
                return (
                  <button
                    key={d.code}
                    type="button"
                    className={active ? 'cat-pill tone-good' : 'cat-pill'}
                    onClick={() => toggleDay(d.code)}
                  >
                    {d.label}
                  </button>
                )
              })}
            </div>
          </div>

          <h3 style={{ marginTop: '1rem' }}>Preferências de estudo (peso 0,5× a 1,5×)</h3>
          <div className="filter-grid">
            {(
              [
                ['tactics', 'Tática'],
                ['calculation', 'Cálculo'],
                ['opening', 'Aberturas'],
                ['middlegame', 'Meio-jogo / Defesa / Conversão'],
                ['endgame', 'Finais'],
                ['review', 'Revisão e SRS'],
              ] as const
            ).map(([key, label]) => (
              <label key={key}>
                <span>
                  {label}: {draft.studyPreferences[key].toFixed(1)}×
                </span>
                <input
                  type="range"
                  min={0.5}
                  max={1.5}
                  step={0.1}
                  value={draft.studyPreferences[key]}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      studyPreferences: {
                        ...draft.studyPreferences,
                        [key]: Number(e.target.value),
                      },
                    })
                  }
                />
              </label>
            ))}
          </div>

          <h3 style={{ marginTop: '1rem' }}>Metas semanais configuráveis</h3>
          <div className="filter-grid">
            <label>
              <span>Exercícios resolvidos/semana</span>
              <input
                type="number"
                min={5}
                max={500}
                value={draft.weeklyExerciseGoal}
                onChange={(e) =>
                  setDraft({ ...draft, weeklyExerciseGoal: Number(e.target.value) || 35 })
                }
              />
            </label>
            <label>
              <span>{prefs.showAdvancedTechnical ? 'Revisões FSRS-5/semana' : 'Revisões espaçadas/semana'}</span>
              <input
                type="number"
                min={5}
                max={500}
                value={draft.weeklySrsGoal}
                onChange={(e) =>
                  setDraft({ ...draft, weeklySrsGoal: Number(e.target.value) || 40 })
                }
              />
            </label>
            <label>
              <span>Partidas analisadas/semana</span>
              <input
                type="number"
                min={1}
                max={50}
                value={draft.weeklyReviewGamesGoal}
                onChange={(e) =>
                  setDraft({ ...draft, weeklyReviewGamesGoal: Number(e.target.value) || 3 })
                }
              />
            </label>
          </div>

          <div className="action-row" style={{ marginTop: '1rem' }}>
            <button
              type="button"
              className="btn-primary"
              disabled={busy}
              onClick={() => void handleSaveConfig()}
            >
              <Save size={15} /> Salvar configuração e recalcular plano
            </button>
          </div>
        </section>
      )}

      {tab === 'evolution' && report && (
        <div className="coach-grid">
          <div className="kpi-grid" style={{ gridColumn: '1 / -1' }}>
            <article className="kpi-card">
              <span className="kpi-label">Aderência (7 dias)</span>
              <strong>
                {report.adherence7dPct != null ? `${report.adherence7dPct.toFixed(1)}%` : '0,0%'}
              </strong>
              <small>
                {report.completedMinutes7d} / {report.plannedMinutes7d} min registrados
              </small>
            </article>
            <article className="kpi-card">
              <span className="kpi-label">Meta de exercícios</span>
              <strong>{report.weeklyExerciseProgressPct.toFixed(0)}%</strong>
              <small>
                {report.exercisesSolved7d} / {report.profile.weeklyExerciseGoal} na semana
              </small>
            </article>
            <article className="kpi-card">
              <span className="kpi-label">{prefs.showAdvancedTechnical ? 'Meta de revisões FSRS-5' : 'Meta de revisões'}</span>
              <strong>{report.weeklySrsProgressPct.toFixed(0)}%</strong>
              <small>
                {report.srsReviews7d} / {report.profile.weeklySrsGoal} na semana
              </small>
            </article>
            <article className="kpi-card">
              <span className="kpi-label">Partidas analisadas</span>
              <strong>{report.weeklyGamesProgressPct.toFixed(0)}%</strong>
              <small>
                {report.gamesAnalyzed7d} / {report.profile.weeklyReviewGamesGoal} na semana ·{' '}
                {report.planHistoryCount} adaptação(ões) salva(s)
              </small>
            </article>
          </div>

          <section className="panel" style={{ gridColumn: '1 / -1' }}>
            <h2>Histórico recente de sessões concluídas</h2>
            {report.adaptationNotices.length > 0 && (
              <ul className="rationale-list">
                {report.adaptationNotices.map((n, i) => (
                  <li key={i}>{n}</li>
                ))}
              </ul>
            )}
            {report.recentSessions.length === 0 ? (
              <p className="muted">
                Nenhuma sessão registrada ainda. Conclua blocos na aba do plano diário para
                acompanhar sua aderência.
              </p>
            ) : (
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Data</th>
                    <th>Bloco</th>
                    <th>Pilar</th>
                    <th>Minutos</th>
                    <th>Observações</th>
                  </tr>
                </thead>
                <tbody>
                  {report.recentSessions.map((s) => (
                    <tr key={s.id}>
                      <td>{s.dateYmd}</td>
                      <td>{s.title}</td>
                      <td>{s.blockPillar}</td>
                      <td>
                        {s.completedMinutes}/{s.plannedMinutes} min
                      </td>
                      <td>{s.notes || '—'}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </section>
        </div>
      )}
    </section>
  )
}
