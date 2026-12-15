import { useEffect, useRef, useState } from 'react'
import {
  Activity,
  ArrowRight,
  BookMarked,
  BookOpen,
  ChartNoAxesCombined,
  CloudDownload,
  Compass,
  Crown,
  FileUp,
  History,
  Library,
  Play,
  Shield,
  Sparkles,
  Swords,
  Trophy,
} from 'lucide-react'
import { formatModality, formatResultBadge, formatTimeControl, type StudioOverview } from '../domain/catalog'
import type { Study } from '../domain/chess'
import {
  describeError,
  desktop,
  desktopAvailable,
  type DashboardSnapshotView,
  type OnboardingStateView,
  type PlatformInfo,
  type Settings,
  type TodayWorkoutView as TodayWorkoutData,
  type Workspace,
} from '../infrastructure/desktop'
import type { View } from './Sidebar'

export function OverviewView({
  active,
  revision,
  study,
  cursor,
  saved,
  onboardingState,
  onStartOnboarding,
  onOpenTodayWorkout,
  onNavigate,
  onOpenNotation,
  onOpenGame,
  onReviewGame,
}: {
  active: boolean
  revision: number
  study: Study
  cursor: number
  saved: Workspace | null
  settings: Settings
  platformInfo?: PlatformInfo | null
  onboardingState?: OnboardingStateView | null
  onStartOnboarding?: () => void
  onOpenTodayWorkout?: () => void
  onNavigate: (view: View) => void
  onOpenNotation: () => void
  onOpenGame: (pgn: string) => void
  onReviewGame?: (gameId: number) => void
}) {
  const [overview, setOverview] = useState<StudioOverview | null>(null)
  const [snapshot, setSnapshot] = useState<DashboardSnapshotView | null>(null)
  const [todayWorkout, setTodayWorkout] = useState<TodayWorkoutData | null>(null)
  const [error, setError] = useState('')
  const [openingId, setOpeningId] = useState<number | null>(null)
  const activeRef = useRef(active)
  activeRef.current = active

  useEffect(() => {
    if (!desktopAvailable || !active) return
    let mounted = true
    setError('')
    Promise.all([
      desktop.loadStudioOverview(),
      desktop.loadDashboardSnapshot().catch(() => null),
      desktop.getTodayWorkout().catch(() => null),
    ]).then(([data, snap, today]) => {
      if (mounted) {
        setOverview(data)
        setSnapshot(snap)
        setTodayWorkout(today)
      }
    }).catch((err) => {
      if (mounted) setError(describeError(err))
    })
    return () => { mounted = false }
  }, [active, revision])

  async function openRecent(id: number) {
    setOpeningId(id)
    setError('')
    try {
      const pgn = await desktop.loadCatalogGame(id)
      if (activeRef.current) onOpenGame(pgn)
    } catch (err) {
      if (activeRef.current) setError(describeError(err))
    } finally {
      if (activeRef.current) setOpeningId(null)
    }
  }

  const activeTitle = study.white || study.black
    ? `${study.white || 'Brancas'} × ${study.black || 'Pretas'}`
    : study.moves.length > 0
      ? `Sessão aberta (${study.moves.length} ${study.moves.length === 1 ? 'meio-lance' : 'meios-lances'})`
      : 'Tabuleiro livre pronto para jogar'

  return (
    <div className="overview-layout">
      {error && <p className="feedback error" role="alert">{error}</p>}

      {onboardingState?.status !== 'completed' && onStartOnboarding && (
        <section className="panel onboarding-invite-banner" aria-label="Personalizar plano de treinamento">
          <div className="panel-body onboarding-invite-body">
            <div>
              <strong><Sparkles size={16} /> Crie seu plano de treinamento personalizado</strong>
              <p className="muted">
                Informe seus objetivos, nível, metas e dias disponíveis para receber um Treino de hoje sob medida — seus dados atuais não serão alterados.
              </p>
            </div>
            <button type="button" className="control accent" onClick={onStartOnboarding}>
              Personalizar plano <ArrowRight size={15} />
            </button>
          </div>
        </section>
      )}

      {/* Linha principal orientada à ação: Treino de hoje + Continuar de onde parou */}
      <div className="overview-hero-grid">
        <section className="panel" aria-label="Treino de hoje">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><Play size={19} /></span>
              <div>
                <h2>Treino de hoje</h2>
                <p>
                  {todayWorkout?.isRestDay
                    ? 'Dia de descanso planejado'
                    : todayWorkout
                      ? `${todayWorkout.plannedTotalMinutes} min planejados · ${todayWorkout.completedTasks}/${todayWorkout.totalTasks} atividades`
                      : snapshot?.activeProfileName
                        ? `Perfil: ${snapshot.activeProfileName}`
                        : 'Sua rotina diária adaptada ao seu tempo'}
                </p>
              </div>
            </div>
          </header>
          <div className="panel-body overview-card-body">
            <dl className="overview-stats">
              <div><dt>Revisões pendentes</dt><dd>{snapshot ? snapshot.dueReviewsTotal : '—'}</dd></div>
              <div><dt>Precisão média</dt><dd>{snapshot?.avgAccuracyPct != null ? `${snapshot.avgAccuracyPct}%` : '—'}</dd></div>
              <div><dt>Livros prontos</dt><dd>{snapshot ? snapshot.booksInstalled : 13}</dd></div>
              <div><dt>Campeonatos</dt><dd>{snapshot ? snapshot.tournamentsCount : 0}</dd></div>
            </dl>
            <p className="muted">
              {todayWorkout?.isRestDay
                ? 'Hoje é sua folga planejada — sua sequência segue protegida. Se preferir, faça uma revisão leve.'
                : todayWorkout?.tasks[0]
                  ? `Próxima atividade: ${todayWorkout.tasks[0].title} (${todayWorkout.tasks[0].plannedMinutes} min).`
                  : snapshot?.recommendedAction
                    ?? 'Comece com uma sessão rápida de táticas, continue um livro interativo ou importe suas partidas.'}
            </p>
            <div className="row wrap">
              <button
                type="button"
                className="control accent"
                onClick={() => (onOpenTodayWorkout ? onOpenTodayWorkout() : onNavigate('coach'))}
              >
                Abrir Treino de hoje <ArrowRight size={15} />
              </button>
              <button type="button" className="control subtle" onClick={() => onNavigate('reviews')}>
                <Activity size={15} /> Revisões
              </button>
            </div>
          </div>
        </section>

        <section className="panel" aria-label="Continuar de onde parou">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><ChartNoAxesCombined size={19} /></span>
              <div>
                <h2>Continuar de onde parou</h2>
                <p>Seu tabuleiro e estudos recentes</p>
              </div>
            </div>
          </header>
          <div className="panel-body overview-card-body">
            <div className="overview-summary">
              <strong>{activeTitle}</strong>
              <p className="muted">
                {saved
                  ? `Estudo salvo após o meio-lance ${saved.cursor}.`
                  : desktopAvailable
                    ? `Posição atual no meio-lance ${cursor}. Stockfish 19 pronto para analisar.`
                    : 'Mova peças livremente, importe um PGN ou explore as academias.'}
              </p>
            </div>
            <div className="row wrap">
              <button type="button" className="control accent" onClick={() => onNavigate('analysis')}>
                Continuar análise <ArrowRight size={15} />
              </button>
              <button type="button" className="control subtle" onClick={onOpenNotation}>
                <FileUp size={15} /> Importar PGN / FEN
              </button>
            </div>
          </div>
        </section>
      </div>

      {/* Atalhos rápidos de treino e estudo */}
      <section className="panel" aria-label="Treinar e estudar agora">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><Swords size={19} /></span>
            <div>
              <h2>Treinar e estudar agora</h2>
              <p>Escolha o tema que deseja praticar hoje</p>
            </div>
          </div>
          <button type="button" className="control subtle compact" onClick={() => onNavigate('library')}>
            <Library size={15} /> Biblioteca histórica
          </button>
        </header>
        <div className="panel-body edu-overview-shortcuts">
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('tactics')}>
            <Swords size={18} />
            <div><strong>Táticas</strong><small>Temas, velocidade, cálculo e seus erros</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('openings')}>
            <BookOpen size={18} />
            <div><strong>Aberturas</strong><small>Aprender, meu repertório e prática</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('middlegame')}>
            <Shield size={18} />
            <div><strong>Meio-jogo</strong><small>Estratégia, cálculo e partidas modelo</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('endgames')}>
            <Crown size={18} />
            <div><strong>Finais</strong><small>Finais essenciais e prática orientada</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('books')}>
            <BookMarked size={18} />
            <div><strong>Livros</strong><small>Leitura acompanhada e exercícios</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('tournaments')}>
            <Trophy size={18} />
            <div><strong>Campeonatos</strong><small>Plano competitivo e preparação</small></div>
          </button>
        </div>
      </section>

      {/* Evolução resumida */}
      <section className="panel" aria-label="Evolução resumida">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><Trophy size={19} /></span>
            <div>
              <h2>Sua evolução</h2>
              <p>Resumo das suas partidas pessoais e desempenho</p>
            </div>
          </div>
          <div className="row wrap">
            <button type="button" className="control subtle compact" onClick={() => onNavigate('catalog')}>
              Minhas partidas
            </button>
            <button type="button" className="control subtle compact" onClick={() => onNavigate('integrations')}>
              <CloudDownload size={14} /> Conectar contas
            </button>
          </div>
        </header>
        <div className="panel-body overview-card-body">
          {snapshot && snapshot.personalGamesCount > 0 ? (
            <>
              <dl className="overview-stats">
                <div><dt>Suas partidas</dt><dd>{snapshot.personalGamesCount.toLocaleString('pt-BR')}</dd></div>
                <div><dt>Vitórias</dt><dd>{snapshot.wins.toLocaleString('pt-BR')}</dd></div>
                <div><dt>Empates</dt><dd>{snapshot.draws.toLocaleString('pt-BR')}</dd></div>
                <div><dt>Derrotas</dt><dd>{snapshot.losses.toLocaleString('pt-BR')}</dd></div>
              </dl>
              <p className="muted">
                {snapshot.ratings.length > 0 && `Ratings recentes: ${snapshot.ratings.slice(0, 3).map((r) => `${r.platform} ${formatModality(r.modality)} ${r.latestRating}`).join(' · ')}`}
                {snapshot.topOpenings.length > 0 && ` · Abertura mais jogada: ${snapshot.topOpenings[0].eco} ${snapshot.topOpenings[0].name}`}
              </p>
            </>
          ) : overview && overview.totalGames > 0 ? (
            <dl className="overview-stats">
              <div><dt>Partidas salvas</dt><dd>{overview.totalGames.toLocaleString('pt-BR')}</dd></div>
              <div><dt>PGN local</dt><dd>{overview.localPgnGames.toLocaleString('pt-BR')}</dd></div>
              <div><dt>Chess.com</dt><dd>{overview.chesscomGames.toLocaleString('pt-BR')}</dd></div>
              <div><dt>Lichess</dt><dd>{overview.lichessGames.toLocaleString('pt-BR')}</dd></div>
            </dl>
          ) : (
            <div className="overview-empty">
              <p className="muted">
                Primeiro acesso? Conecte sua conta do Chess.com ou Lichess (opcional) para importar suas partidas e receber diagnósticos personalizados, ou comece agora mesmo pelas academias e livros offline.
              </p>
              <div className="row wrap">
                <button type="button" className="control accent compact" onClick={() => onNavigate('integrations')}>
                  <CloudDownload size={15} /> Conectar Chess.com / Lichess
                </button>
                <button type="button" className="control compact" onClick={() => onNavigate('tactics')}>
                  <Swords size={15} /> Começar treino de táticas
                </button>
              </div>
            </div>
          )}
        </div>
      </section>

      {desktopAvailable && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><History size={19} /></span>
              <div><h2>Partidas recentes no banco</h2><p>Abra no tabuleiro ou inicie a revisão lance a lance em um clique.</p></div>
            </div>
            <button type="button" className="control subtle" onClick={() => onNavigate('catalog')}>
              Ver todas <ArrowRight size={15} />
            </button>
          </header>
          {!overview ? (
            <p className="panel-body muted">Carregando suas partidas recentes…</p>
          ) : overview.recentGames.length === 0 ? (
            <div className="panel-body overview-empty">
              <p className="muted">Nenhuma partida salva ainda. Importe um arquivo PGN ou sincronize suas partidas públicas do Chess.com e Lichess.</p>
              <div className="row wrap">
                <button type="button" className="control accent" onClick={() => onNavigate('catalog')}><FileUp size={15} /> Importar PGN</button>
                <button type="button" className="control" onClick={() => onNavigate('integrations')}><CloudDownload size={15} /> Sincronizar conta</button>
              </div>
            </div>
          ) : (
            <div className="catalog-table-wrap">
              <table className="catalog-table">
                <thead>
                  <tr>
                    <th scope="col">Partida</th>
                    <th scope="col">Evento e ritmo</th>
                    <th scope="col">Data</th>
                    <th scope="col">Resultado</th>
                    <th scope="col">Origem</th>
                    <th scope="col"><span className="visually-hidden">Ações</span></th>
                  </tr>
                </thead>
                <tbody>
                  {overview.recentGames.map((game) => {
                    const tempo = [formatModality(game.modality), formatTimeControl(game.timeControl)].filter(Boolean).join(' · ')
                    return (
                      <tr key={game.id}>
                        <td>
                          <strong>{game.white || 'Brancas'}</strong>
                          {game.whiteRating != null && <span className="catalog-elo">{game.whiteRating}</span>}
                          <span className="muted"> × </span>
                          <strong>{game.black || 'Pretas'}</strong>
                          {game.blackRating != null && <span className="catalog-elo">{game.blackRating}</span>}
                        </td>
                        <td>
                          <div className="catalog-event">
                            {game.eco && <span className="eco-badge compact-eco">{game.eco}</span>}
                            <span>{game.event || '—'}</span>
                          </div>
                          {tempo && <span className="catalog-sub">{tempo}</span>}
                        </td>
                        <td className="catalog-number">{game.playedOn || '—'}</td>
                        <td className="catalog-number">
                          <span className="result-pill">{formatResultBadge(game.result)}</span>
                        </td>
                        <td>
                          <div className="source-pills">
                            {game.sources.length
                              ? game.sources.map((src) => (
                                <span key={src} className={`source-pill source-${src}`}>
                                  {src === 'chesscom' ? 'Chess.com' : 'Lichess'}
                                </span>
                              ))
                              : <span className="source-pill">PGN</span>}
                          </div>
                        </td>
                        <td>
                          <div className="row" style={{ gap: 6, justifyContent: 'flex-end' }}>
                            {onReviewGame && (
                              <button
                                type="button"
                                className="control subtle compact"
                                aria-label={`Revisar ${game.white || 'Brancas'} × ${game.black || 'Pretas'}`}
                                onClick={() => onReviewGame(game.id)}
                              >
                                Revisar
                              </button>
                            )}
                            <button
                              type="button"
                              className="control compact"
                              disabled={openingId !== null}
                              aria-label={`Abrir ${game.white || 'Brancas'} × ${game.black || 'Pretas'}`}
                              onClick={() => openRecent(game.id)}
                            >
                              {openingId === game.id ? 'Abrindo…' : 'Abrir'} <ArrowRight size={14} />
                            </button>
                          </div>
                        </td>
                      </tr>
                    )
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}
    </div>
  )
}
