import { useCallback, useEffect, useState } from 'react'
import {
  AlertTriangle,
  ArrowRight,
  Award,
  Brain,
  Clock,
  RefreshCw,
  RotateCcw,
  SlidersHorizontal,
  Target,
  TrendingUp,
} from 'lucide-react'
import { useExperiencePreferences } from '../context/PreferencesContext'
import { formatModality, NORMALIZED_MODALITIES, type PlayerProfile } from '../domain/catalog'
import { formatAverageMoveLossLabel } from '../domain/terminology'
import {
  describeError,
  desktop,
  desktopAvailable,
  type EvidenceItem,
  type IntelligenceQuery,
  type LongitudinalWindow,
  type PlayerIntelligenceReport,
} from '../infrastructure/desktop'

const defaultQuery: IntelligenceQuery = {
  profileId: null,
  ownership: 'personal',
  modality: null,
  platform: null,
  playerColor: null,
  minRating: null,
  maxRating: null,
  opponent: null,
  opening: null,
  dateFrom: null,
  dateTo: null,
  phase: null,
  clockAvailability: 'all',
  recentGamesLimit: null,
}

function formatPlatform(platform: string) {
  if (platform === 'chesscom') return 'Chess.com'
  if (platform === 'lichess') return 'Lichess'
  return 'PGN local'
}

function formatSigned(value: number | null, suffix = '') {
  if (value == null) return '—'
  const sign = value > 0 ? '+' : value < 0 ? '−' : ''
  return `${sign}${Math.abs(value).toLocaleString('pt-BR')}${suffix}`
}

export function PlayerIntelligence({
  active,
  revision,
  onOpenEvidence,
  onOpenReviewQueue,
}: {
  active: boolean
  revision: number
  onOpenEvidence: (gameId: number, ply: number) => void
  onOpenReviewQueue: () => void
}) {
  const prefs = useExperiencePreferences()
  const [profiles, setProfiles] = useState<PlayerProfile[]>([])
  const [query, setQuery] = useState<IntelligenceQuery>(defaultQuery)
  const [opponentInput, setOpponentInput] = useState('')
  const [openingInput, setOpeningInput] = useState('')
  const [minRatingInput, setMinRatingInput] = useState('')
  const [maxRatingInput, setMaxRatingInput] = useState('')
  const [report, setReport] = useState<PlayerIntelligenceReport | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const [expandedPattern, setExpandedPattern] = useState<string | null>(null)

  useEffect(() => {
    if (!desktopAvailable || !active) return
    let mounted = true
    desktop.listPlayerProfiles().then((list) => {
      if (mounted && Array.isArray(list)) setProfiles(list)
    }).catch(() => {})
    return () => { mounted = false }
  }, [active, revision])

  const loadReport = useCallback(async (q: IntelligenceQuery) => {
    if (!desktopAvailable) return
    setLoading(true)
    setError('')
    try {
      const data = await desktop.loadPlayerIntelligence(q)
      setReport(data)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    if (!active || !desktopAvailable) return
    void loadReport(query)
  }, [active, query, revision, loadReport])

  function applyTextFilters() {
    const minR = minRatingInput.trim() ? Number(minRatingInput) : null
    const maxR = maxRatingInput.trim() ? Number(maxRatingInput) : null
    setQuery((prev) => ({
      ...prev,
      opponent: opponentInput.trim() || null,
      opening: openingInput.trim() || null,
      minRating: minR && Number.isFinite(minR) ? minR : null,
      maxRating: maxR && Number.isFinite(maxR) ? maxR : null,
    }))
  }

  function resetFilters() {
    setOpponentInput('')
    setOpeningInput('')
    setMinRatingInput('')
    setMaxRatingInput('')
    setQuery(defaultQuery)
  }

  if (!desktopAvailable) {
    return (
      <section className="panel">
        <div className="panel-body">
          <p className="muted">O Diagnóstico do jogador analisa suas partidas salvas localmente no aplicativo instalado para Windows e Android.</p>
        </div>
      </section>
    )
  }

  const agg = report?.aggregated
  const q = agg?.quality

  return (
    <div className="intel-layout">
      {/* Filtros combináveis */}
      <section className="panel">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><Brain size={19} /></span>
            <div>
              <h2>Diagnóstico do jogador</h2>
              <p>Análise baseada exclusivamente nas suas partidas reais avaliadas pelo Stockfish</p>
            </div>
          </div>
          <div className="row wrap">
            <button type="button" className="control subtle compact" onClick={resetFilters}>
              <RotateCcw size={14} /> Limpar filtros
            </button>
            <button type="button" className="control compact" disabled={loading} onClick={() => loadReport(query)}>
              <RefreshCw size={14} /> {loading ? 'Atualizando…' : 'Atualizar'}
            </button>
          </div>
        </header>

        <div className="panel-body intel-filters-grid">
          <div className="catalog-field">
            <label htmlFor="intel-ownership">Escopo de partidas</label>
            <select
              id="intel-ownership"
              value={query.ownership ?? 'personal'}
              onChange={(e) => setQuery((p) => ({ ...p, ownership: e.target.value as 'personal' | 'all' }))}
            >
              <option value="personal">Minhas partidas (pessoais)</option>
              <option value="all">Todo o catálogo analisado</option>
            </select>
          </div>

          {profiles.length > 0 && (
            <div className="catalog-field">
              <label htmlFor="intel-profile">Perfil</label>
              <select
                id="intel-profile"
                value={query.profileId ?? ''}
                onChange={(e) => setQuery((p) => ({ ...p, profileId: e.target.value ? Number(e.target.value) : null }))}
              >
                <option value="">Todos os perfis</option>
                {profiles.map((prof) => (
                  <option key={prof.id} value={prof.id}>{prof.displayName}</option>
                ))}
              </select>
            </div>
          )}

          <div className="catalog-field">
            <label htmlFor="intel-modality">Modalidade</label>
            <select
              id="intel-modality"
              value={query.modality ?? ''}
              onChange={(e) => setQuery((p) => ({ ...p, modality: e.target.value || null }))}
            >
              <option value="">Todas as modalidades</option>
              {NORMALIZED_MODALITIES.filter((m) => m !== 'Unknown').map((m) => (
                <option key={m} value={m}>{formatModality(m)}</option>
              ))}
            </select>
          </div>

          <div className="catalog-field">
            <label htmlFor="intel-platform">Plataforma</label>
            <select
              id="intel-platform"
              value={query.platform ?? ''}
              onChange={(e) => setQuery((p) => ({ ...p, platform: e.target.value || null }))}
            >
              <option value="">Todas (ratings separados)</option>
              <option value="chesscom">Chess.com</option>
              <option value="lichess">Lichess</option>
              <option value="pgn">PGN local</option>
            </select>
          </div>

          <div className="catalog-field">
            <label htmlFor="intel-color">Cor</label>
            <select
              id="intel-color"
              value={query.playerColor ?? ''}
              onChange={(e) => setQuery((p) => ({ ...p, playerColor: (e.target.value as 'white' | 'black') || null }))}
            >
              <option value="">Brancas e Pretas</option>
              <option value="white">Brancas</option>
              <option value="black">Pretas</option>
            </select>
          </div>

          <div className="catalog-field">
            <label htmlFor="intel-phase">Fase da partida</label>
            <select
              id="intel-phase"
              value={query.phase ?? ''}
              onChange={(e) => setQuery((p) => ({ ...p, phase: (e.target.value as IntelligenceQuery['phase']) || null }))}
            >
              <option value="">Todas as fases</option>
              <option value="opening">Abertura</option>
              <option value="middlegame">Meio-jogo</option>
              <option value="endgame">Final</option>
            </select>
          </div>

          <div className="catalog-field">
            <label htmlFor="intel-clock">Relógio</label>
            <select
              id="intel-clock"
              value={query.clockAvailability ?? 'all'}
              onChange={(e) => setQuery((p) => ({ ...p, clockAvailability: e.target.value as IntelligenceQuery['clockAvailability'] }))}
            >
              <option value="all">Qualquer</option>
              <option value="with_clocks">Apenas com relógios</option>
              <option value="without_clocks">Sem relógios</option>
            </select>
          </div>

          <div className="catalog-field">
            <label htmlFor="intel-window">Janela de jogos</label>
            <select
              id="intel-window"
              value={query.recentGamesLimit ?? ''}
              onChange={(e) => setQuery((p) => ({ ...p, recentGamesLimit: e.target.value ? Number(e.target.value) : null }))}
            >
              <option value="">Todo o período</option>
              <option value="20">Últimas 20 analisadas</option>
              <option value="60">Últimas 60 analisadas</option>
              <option value="100">Últimas 100 analisadas</option>
            </select>
          </div>
        </div>

        <details className="panel-body intel-more-filters">
          <summary><SlidersHorizontal size={14} /> Filtros por período, rating, abertura e adversário</summary>
          <div className="advanced-filters-grid">
            <div className="catalog-field">
              <label htmlFor="intel-from">De</label>
              <input id="intel-from" type="date" value={query.dateFrom ?? ''} onChange={(e) => setQuery((p) => ({ ...p, dateFrom: e.target.value || null }))} />
            </div>
            <div className="catalog-field">
              <label htmlFor="intel-to">Até</label>
              <input id="intel-to" type="date" value={query.dateTo ?? ''} onChange={(e) => setQuery((p) => ({ ...p, dateTo: e.target.value || null }))} />
            </div>
            <div className="catalog-field">
              <label htmlFor="intel-min-rating">Rating mín.</label>
              <input id="intel-min-rating" type="number" placeholder="Ex.: 1500" value={minRatingInput} onChange={(e) => setMinRatingInput(e.target.value)} />
            </div>
            <div className="catalog-field">
              <label htmlFor="intel-max-rating">Rating máx.</label>
              <input id="intel-max-rating" type="number" placeholder="Ex.: 2000" value={maxRatingInput} onChange={(e) => setMaxRatingInput(e.target.value)} />
            </div>
            <div className="catalog-field">
              <label htmlFor="intel-opening">Abertura / ECO</label>
              <input id="intel-opening" type="text" placeholder="Ex.: C65 ou Siciliana" value={openingInput} onChange={(e) => setOpeningInput(e.target.value)} />
            </div>
            <div className="catalog-field">
              <label htmlFor="intel-opponent">Adversário</label>
              <input id="intel-opponent" type="text" placeholder="Nome do adversário" value={opponentInput} onChange={(e) => setOpponentInput(e.target.value)} />
            </div>
            <div className="catalog-field" style={{ alignSelf: 'end' }}>
              <button type="button" className="control accent compact" onClick={applyTextFilters}>Aplicar filtros</button>
            </div>
          </div>
        </details>
      </section>

      {error && <p className="feedback error" role="alert">{error}</p>}

      {q && (
        <>
          {/* Auditoria de cobertura, tamanho da amostra e incerteza */}
          <section className={`panel intel-quality-panel uncertainty-${q.uncertaintyLevel}`}>
            <div className="panel-body row between wrap" style={{ gap: 12 }}>
              <div className="intel-quality-text">
                <div className="row wrap" style={{ gap: 8 }}>
                  <span className={`coverage-pill ${q.analysisCoveragePct < 60 ? 'warn' : ''}`}>
                    Cobertura: {q.analyzedGames}/{q.totalMatchingGames} partidas ({q.analysisCoveragePct.toLocaleString('pt-BR')}%)
                  </span>
                  <span className="coverage-pill">
                    {q.evaluatedComparablePlies} lances comparáveis
                  </span>
                  <span className="coverage-pill">
                    <Clock size={12} /> Relógios: {q.gamesWithClocks}/{q.analyzedGames} ({q.clockCoveragePct.toLocaleString('pt-BR')}%)
                  </span>
                  <span className="coverage-pill">{q.algoVersion} / {q.evalVersion}</span>
                </div>
                <p className="muted" style={{ margin: '6px 0 0' }}>
                  {q.uncertaintyNote}
                  {q.excludedLowConfidencePlies > 0 && ` (${q.excludedLowConfidencePlies} lances de baixa confiança excluídos dos índices.)`}
                  {q.partialAnalyses > 0 && ` (${q.partialAnalyses} análises parciais incluídas com cobertura explícita.)`}
                </p>
              </div>
              {q.analyzedGames < q.totalMatchingGames && (
                <button type="button" className="control compact" onClick={onOpenReviewQueue}>
                  Analisar pendentes <ArrowRight size={14} />
                </button>
              )}
            </div>
            {q.crossPlatformRatingWarning && (
              <div className="panel-body review-banner" role="status">
                <AlertTriangle size={15} />
                <span>{q.crossPlatformRatingWarning}</span>
              </div>
            )}
          </section>

          {q.analyzedGames === 0 ? (
            <section className="panel">
              <div className="panel-body row between wrap">
                <div>
                  <h3>Sem partidas analisadas neste recorte</h3>
                  <p className="muted">
                    {q.totalMatchingGames > 0
                      ? `Existem ${q.totalMatchingGames} partidas no recorte, mas nenhuma foi analisada pelo Stockfish ainda.`
                      : 'Nenhuma partida encontrada para os filtros selecionados. Tente mudar o escopo para "Todo o catálogo analisado" ou ajustar os filtros.'}
                  </p>
                </div>
                <button type="button" className="control accent" onClick={onOpenReviewQueue}>Ir para Revisão e fila</button>
              </div>
            </section>
          ) : agg && report && (
            <>
              {/* KPIs principais */}
              <div className="intel-kpi-grid">
                <div className="panel intel-kpi">
                  <span className="muted">Precisão média</span>
                  <strong>{agg.avgAccuracy != null ? `${agg.avgAccuracy.toLocaleString('pt-BR')}%` : '—'}</strong>
                  <small className="muted">
                    {formatAverageMoveLossLabel(prefs.showAdvancedTechnical)}:{' '}
                    {agg.avgCplAllMoves != null ? agg.avgCplAllMoves.toLocaleString('pt-BR') : '—'}
                  </small>
                </div>
                <div className="panel intel-kpi">
                  <span className="muted">Erros por 100 lances</span>
                  <strong>{agg.errorsPer100Moves.toLocaleString('pt-BR')}</strong>
                  <small className="muted">
                    {agg.totalErrors} erros · {agg.totalBlunders}{' '}
                    {prefs.informalBlunderLabel ? 'capivaradas' : 'erros graves'}
                  </small>
                </div>
                <div className="panel intel-kpi">
                  <span className="muted">
                    {prefs.showAdvancedTechnical ? 'Perda média (ΔW)' : 'Perda média de chance'}
                  </span>
                  <strong>{agg.avgWinLossAllMoves.toLocaleString('pt-BR')} p.p.</strong>
                  <small className="muted">
                    {prefs.showAdvancedTechnical
                      ? `por lance comparável (n=${q.evaluatedComparablePlies})`
                      : `em ${q.evaluatedComparablePlies} lances avaliados`}
                  </small>
                </div>
                <div className="panel intel-kpi">
                  <span className="muted">Conversão de vantagem</span>
                  <strong>{agg.advantageConversion.ratePct != null ? `${agg.advantageConversion.ratePct.toLocaleString('pt-BR')}%` : '—'}</strong>
                  <small className="muted">
                    {agg.advantageConversion.opportunities > 0
                      ? prefs.showAdvancedTechnical
                        ? `${agg.advantageConversion.successes}/${agg.advantageConversion.opportunities} (IC 95%: ${agg.advantageConversion.ci95Low}–${agg.advantageConversion.ci95High}%)`
                        : `${agg.advantageConversion.successes} de ${agg.advantageConversion.opportunities} convertidas`
                      : 'Sem oportunidades ≥ +2,50'}
                  </small>
                </div>
                <div className="panel intel-kpi">
                  <span className="muted">Recuperação defensiva</span>
                  <strong>{agg.recoveryRate.ratePct != null ? `${agg.recoveryRate.ratePct.toLocaleString('pt-BR')}%` : '—'}</strong>
                  <small className="muted">
                    {agg.recoveryRate.opportunities > 0
                      ? prefs.showAdvancedTechnical
                        ? `${agg.recoveryRate.successes}/${agg.recoveryRate.opportunities} salvas (IC 95%: ${agg.recoveryRate.ci95Low}–${agg.recoveryRate.ci95High}%)`
                        : `${agg.recoveryRate.successes} de ${agg.recoveryRate.opportunities} salvas`
                      : 'Sem posições ≤ −2,50'}
                  </small>
                </div>
              </div>

              {/* Evolução longitudinal + comparação consigo mesmo */}
              <section className="panel">
                <header className="panel-heading">
                  <div className="panel-title">
                    <span className="panel-symbol"><TrendingUp size={19} /></span>
                    <div>
                      <h2>Evolução longitudinal e comparação com seu histórico anterior</h2>
                      <p>{agg.selfComparison.summary}</p>
                    </div>
                  </div>
                  {agg.selfComparison.available && (
                    <div className="row wrap">
                      <span className="coverage-pill">Precisão: {formatSigned(agg.selfComparison.accuracyDelta, ' pp')}</span>
                      <span className="coverage-pill">Erros/100: {formatSigned(agg.selfComparison.errorsPer100Delta)}</span>
                      <span className="coverage-pill">
                        {prefs.showAdvancedTechnical ? 'ACPL' : 'Perda média'}: {formatSigned(agg.selfComparison.acplDelta)}
                      </span>
                    </div>
                  )}
                </header>
                {agg.longitudinalWindows.length > 0 && (
                  <div className="panel-body intel-trend-section">
                    <TrendChart windows={agg.longitudinalWindows} />
                    <div className="intel-windows-grid">
                      {agg.longitudinalWindows.map((w) => (
                        <div key={w.label} className="intel-window-card">
                          <div className="row between">
                            <strong>{w.label}</strong>
                            <span className="muted">{w.games} {w.games === 1 ? 'jogo' : 'jogos'}</span>
                          </div>
                          <span className="muted" style={{ fontSize: 11.5 }}>{w.dateRange}</span>
                          <div className="row between" style={{ marginTop: 4 }}>
                            <span>Precisão: <strong>{w.avgAccuracy != null ? `${w.avgAccuracy}%` : '—'}</strong></span>
                            <span>Erros/100: <strong>{w.errorsPer100Moves}</strong></span>
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </section>

              {/* Principais deficiências priorizadas + Evidências clicáveis */}
              <section className="panel">
                <header className="panel-heading">
                  <div className="panel-title">
                    <span className="panel-symbol"><Target size={19} /></span>
                    <div>
                      <h2>Prioridades de estudo e fraquezas recorrentes</h2>
                      <p>Pontuação explicável (0–100) combinando recorrência, gravidade, atualidade, confiança e encolhimento por tamanho de amostra</p>
                    </div>
                  </div>
                </header>
                <div className="panel-body intel-priorities-list">
                  {report.priorities.length === 0 ? (
                    <p className="muted">Nenhum padrão recorrente de erro classificado neste recorte.</p>
                  ) : report.priorities.map((item) => {
                    const isOpen = expandedPattern === item.pattern
                    return (
                      <article key={item.pattern} className="intel-priority-card">
                        <div className="row between wrap" style={{ gap: 10 }}>
                          <div>
                            <div className="row wrap" style={{ gap: 8 }}>
                              <h3>{item.label}</h3>
                              <span className="intel-score-badge">Prioridade {item.priorityScore.toLocaleString('pt-BR')}</span>
                              <span className="coverage-pill">{item.reliabilityLabel}</span>
                            </div>
                            <p className="intel-narrative">{item.narrative}</p>
                            <p className="muted intel-action"><strong>Ação recomendada:</strong> {item.actionHint}</p>
                          </div>
                          <button
                            type="button"
                            className="control compact"
                            onClick={() => setExpandedPattern(isOpen ? null : item.pattern)}
                          >
                            {isOpen ? 'Ocultar posições' : `Consultar ${item.evidences.length} ${item.evidences.length === 1 ? 'posição' : 'posições'}`}
                          </button>
                        </div>

                        <div className="intel-breakdown-strip muted">
                          <span>Recorrência: {(item.breakdown.recurrence * 100).toFixed(0)}%</span>
                          <span>Gravidade: {(item.breakdown.severity * 100).toFixed(0)}%</span>
                          <span>Atualidade: {(item.breakdown.recency * 100).toFixed(0)}%</span>
                          <span>Confiança: {(item.breakdown.confidence * 100).toFixed(0)}%</span>
                          <span>Oportunidade: {(item.breakdown.improvementOpportunity * 100).toFixed(0)}%</span>
                          <span>Fator de amostra: {(item.breakdown.sampleShrinkage * 100).toFixed(0)}% (n={item.occurrences})</span>
                        </div>

                        {isOpen && item.evidences.length > 0 && (
                          <div className="intel-evidence-list">
                            {item.evidences.map((ev: EvidenceItem, idx) => (
                              <div key={`${ev.gameId}-${ev.ply}-${idx}`} className="intel-evidence-row">
                                <div>
                                  <strong>
                                    {ev.white || 'Brancas'} × {ev.black || 'Pretas'} · Lance {Math.ceil(ev.ply / 2)}{ev.side === 'white' ? '.' : '...'} {ev.moveSan}
                                  </strong>
                                  <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
                                    {ev.evidence} · ΔW {ev.winPctLoss.toLocaleString('pt-BR')}% · Confiança {(ev.confidence * 100).toFixed(0)}% · {formatModality(ev.modality)} · {ev.playedOn || `#${ev.gameId}`}
                                  </p>
                                </div>
                                <button
                                  type="button"
                                  className="control accent compact"
                                  onClick={() => onOpenEvidence(ev.gameId, ev.ply)}
                                >
                                  Revisar posição <ArrowRight size={13} />
                                </button>
                              </div>
                            ))}
                          </div>
                        )}
                      </article>
                    )
                  })}
                </div>
              </section>

              {/* Desempenho por fase + Pontos fortes + Modalidade/Plataforma */}
              <div className="intel-bottom-grid">
                <section className="panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Desempenho por fase da partida</h2>
                      <p>Classificação geométrica de abertura, meio-jogo e final</p>
                    </div>
                  </header>
                  <div className="panel-body">
                    <table className="catalog-table">
                      <thead>
                        <tr>
                          <th>Fase</th>
                          <th>Lances</th>
                          <th>Precisão</th>
                          <th>Erros/100</th>
                          <th>{prefs.showAdvancedTechnical ? 'ACPL' : 'Perda média'}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {agg.phasePerformance.map((p) => (
                          <tr key={p.phase}>
                            <td><strong>{p.label}</strong></td>
                            <td className="catalog-number">{p.plies}</td>
                            <td className="catalog-number">{p.avgAccuracy != null ? `${p.avgAccuracy}%` : '—'}</td>
                            <td className="catalog-number">{p.errorsPer100Moves}</td>
                            <td className="catalog-number">{p.avgCpl != null ? p.avgCpl : '—'}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>

                <section className="panel">
                  <header className="panel-heading">
                    <div className="panel-title">
                      <span className="panel-symbol"><Award size={19} /></span>
                      <div>
                        <h2>Pontos fortes observados</h2>
                        <p>Apenas indicadores com amostra mínima verificada</p>
                      </div>
                    </div>
                  </header>
                  <div className="panel-body intel-strengths-list">
                    {report.strengths.length === 0 ? (
                      <p className="muted">Ainda não há áreas com amostra mínima suficiente e desempenho acima dos critérios de ponto forte neste recorte.</p>
                    ) : report.strengths.map((s) => (
                      <div key={s.area} className="intel-strength-card">
                        <div className="row between wrap">
                          <strong>{s.area}</strong>
                          <span className="cat-pill tone-best">{s.metricSummary}</span>
                        </div>
                        <p className="muted" style={{ margin: '4px 0 0', fontSize: 12.5 }}>{s.detail}</p>
                      </div>
                    ))}
                  </div>
                </section>
              </div>

              {/* Quebra por modalidade e plataforma (ratings estritamente separados) */}
              <div className="intel-bottom-grid">
                <section className="panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Por modalidade</h2>
                      <p>Clássica, Rápida, Blitz e demais ritmos normalizados</p>
                    </div>
                  </header>
                  <div className="panel-body">
                    <table className="catalog-table">
                      <thead>
                        <tr>
                          <th>Modalidade</th>
                          <th>Jogos</th>
                          <th>Precisão</th>
                          <th>Erros/100</th>
                        </tr>
                      </thead>
                      <tbody>
                        {agg.modalityBreakdown.map((m) => (
                          <tr key={m.modality}>
                            <td><strong>{formatModality(m.modality)}</strong></td>
                            <td className="catalog-number">{m.games}</td>
                            <td className="catalog-number">{m.avgAccuracy != null ? `${m.avgAccuracy}%` : '—'}</td>
                            <td className="catalog-number">{m.errorsPer100Moves}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>

                <section className="panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Por plataforma</h2>
                      <p>Ratings médios mantidos separados por origem</p>
                    </div>
                  </header>
                  <div className="panel-body">
                    <table className="catalog-table">
                      <thead>
                        <tr>
                          <th>Plataforma</th>
                          <th>Jogos</th>
                          <th>Rating médio</th>
                          <th>Precisão</th>
                          <th>Erros/100</th>
                        </tr>
                      </thead>
                      <tbody>
                        {agg.platformBreakdown.map((p) => (
                          <tr key={p.platform}>
                            <td><strong>{formatPlatform(p.platform)}</strong></td>
                            <td className="catalog-number">{p.games}</td>
                            <td className="catalog-number">{p.avgPlayerRating ?? '—'}</td>
                            <td className="catalog-number">{p.avgAccuracy != null ? `${p.avgAccuracy}%` : '—'}</td>
                            <td className="catalog-number">{p.errorsPer100Moves}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>
              </div>
            </>
          )}
        </>
      )}
    </div>
  )
}

function TrendChart({ windows }: { windows: LongitudinalWindow[] }) {
  const width = 640
  const height = 130
  const padX = 28
  const padY = 16
  const usableW = width - padX * 2
  const usableH = height - padY * 2
  const count = Math.max(1, windows.length - 1)

  const points = windows.map((w, idx) => {
    const x = windows.length === 1 ? width / 2 : padX + (idx / count) * usableW
    const acc = w.avgAccuracy ?? 50
    const y = padY + ((100 - Math.max(0, Math.min(100, acc))) / 100) * usableH
    return { x, y, w }
  })

  const path = points.map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(' ')

  return (
    <div className="eval-chart-wrap">
      <svg viewBox={`0 0 ${width} ${height}`} className="eval-chart-svg" role="img" aria-label="Tendência de precisão nas janelas temporais">
        <line x1={padX} y1={padY + usableH / 2} x2={width - padX} y2={padY + usableH / 2} className="chart-midline" />
        {points.length > 1 && <path d={path} className="chart-line" />}
        {points.map(({ x, y, w }) => (
          <g key={w.label}>
            <circle cx={x} cy={y} r={5} className="chart-dot active">
              <title>{`${w.label} (${w.dateRange}): precisão ${w.avgAccuracy ?? '—'}%, ${w.errorsPer100Moves} erros/100`}</title>
            </circle>
          </g>
        ))}
      </svg>
    </div>
  )
}
