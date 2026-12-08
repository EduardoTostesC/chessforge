import { useEffect, useRef, useState } from 'react'
import { ArrowRight, BookOpen, ChartNoAxesCombined, CloudDownload, Cpu, Crown, Database, FileUp, GraduationCap, History, Library, Settings2, Swords, Trophy } from 'lucide-react'
import { formatModality, formatResultBadge, formatTimeControl, type StudioOverview } from '../domain/catalog'
import type { Study } from '../domain/chess'
import { describeError, desktop, desktopAvailable, type DashboardSnapshotView, type PlatformInfo, type Settings, type Workspace } from '../infrastructure/desktop'
import type { View } from './Sidebar'

function executableBasename(path: string): string {
  const parts = path.split(/[\\/]/)
  return parts.at(-1) || path
}

export function OverviewView({
  active,
  revision,
  study,
  cursor,
  saved,
  settings,
  platformInfo = null,
  onNavigate,
  onOpenNotation,
  onOpenGame,
}: {
  active: boolean
  revision: number
  study: Study
  cursor: number
  saved: Workspace | null
  settings: Settings
  platformInfo?: PlatformInfo | null
  onNavigate: (view: View) => void
  onOpenNotation: () => void
  onOpenGame: (pgn: string) => void
}) {
  const [overview, setOverview] = useState<StudioOverview | null>(null)
  const [snapshot, setSnapshot] = useState<DashboardSnapshotView | null>(null)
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
    ]).then(([data, snap]) => {
      if (mounted) {
        setOverview(data)
        setSnapshot(snap)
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
      : 'Posição inicial'

  return (
    <div className="overview-layout">
      {error && <p className="feedback error" role="alert">{error}</p>}
      <section className="panel" aria-label="Academia Profissional ChessForge">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><GraduationCap size={19} /></span>
            <div>
              <h2>Academia ChessForge · Módulos prioritários</h2>
              <p>Evolua do nível Básico ao Competitivo/Especialista com verificação real de domínio e retenção FSRS-5.</p>
            </div>
          </div>
          <button type="button" className="control subtle compact" onClick={() => onNavigate('library')}>
            <Library size={15} /> Diagnóstico & Biblioteca
          </button>
        </header>
        <div className="panel-body edu-overview-shortcuts">
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('tactics')}>
            <Swords size={18} />
            <div><strong>Táticas</strong><small>Cursos, laboratório e cálculo</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('openings')}>
            <BookOpen size={18} />
            <div><strong>Aberturas</strong><small>Cursos, explorador ECO e repertório</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('endgames')}>
            <Crown size={18} />
            <div><strong>Finais</strong><small>Técnica, laboratório e Syzygy local</small></div>
          </button>
          <button type="button" className="edu-shortcut-card" onClick={() => onNavigate('tournaments')}>
            <Trophy size={18} />
            <div><strong>Campeonatos</strong><small>Planos de torneio e adversários</small></div>
          </button>
        </div>
      </section>
      <div className="overview-cards">
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><ChartNoAxesCombined size={19} /></span>
              <div><h2>Estudo salvo</h2><p>Mesa de análise local</p></div>
            </div>
          </header>
          <div className="panel-body overview-card-body">
            <div className="overview-summary">
              <strong>{activeTitle}</strong>
              <p className="muted">
                {saved
                  ? `Sessão salva no computador após o meio-lance ${saved.cursor}.`
                  : desktopAvailable
                    ? `Nenhum estudo salvo ainda. Posição atual no meio-lance ${cursor}.`
                    : 'A prévia do navegador mantém a sessão aberta até fechar ou recarregar a página.'}
              </p>
            </div>
            <div className="row wrap">
              <button type="button" className="control accent" onClick={() => onNavigate('analysis')}>
                Abrir análise <ArrowRight size={15} />
              </button>
              <button type="button" className="control" onClick={onOpenNotation}>
                <FileUp size={15} /> PGN / FEN
              </button>
            </div>
          </div>
        </section>

        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><Database size={19} /></span>
              <div><h2>Banco de partidas</h2><p>Armazenamento SQLite offline</p></div>
            </div>
          </header>
          <div className="panel-body overview-card-body">
            {desktopAvailable ? (
              <dl className="overview-stats">
                <div><dt>Total</dt><dd>{overview ? overview.totalGames.toLocaleString('pt-BR') : '—'}</dd></div>
                <div><dt>PGN</dt><dd>{overview ? overview.localPgnGames.toLocaleString('pt-BR') : '—'}</dd></div>
                <div><dt>Chess.com</dt><dd>{overview ? overview.chesscomGames.toLocaleString('pt-BR') : '—'}</dd></div>
                <div><dt>Lichess</dt><dd>{overview ? overview.lichessGames.toLocaleString('pt-BR') : '—'}</dd></div>
              </dl>
            ) : (
              <p className="muted">Importação em lotes, deduplicação e sincronização ficam disponíveis no aplicativo Windows.</p>
            )}
            <div className="row wrap">
              <button type="button" className="control" onClick={() => onNavigate('catalog')}>
                <Database size={15} /> Abrir banco
              </button>
              <button type="button" className="control subtle" onClick={() => onNavigate('integrations')}>
                <CloudDownload size={15} /> Sincronizar
              </button>
            </div>
          </div>
        </section>

        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><Cpu size={19} /></span>
              <div><h2>Engine Stockfish</h2><p>Análise local via UCI</p></div>
            </div>
          </header>
          <div className="panel-body overview-card-body">
            <div className="overview-summary">
              <strong>
                {settings.enginePath || platformInfo?.embeddedEngineAvailable
                  ? 'Stockfish 19 pronto'
                  : 'Não configurada'}
              </strong>
              <p className="muted">
                {settings.enginePath
                  ? `Executável ativo: ${executableBasename(settings.enginePath)}`
                  : platformInfo?.embeddedEngineAvailable
                    ? 'Stockfish 19 embutido pronto para uso imediato sem downloads externos.'
                    : desktopAvailable
                      ? 'Selecione um executável oficial do Stockfish em Configurações.'
                      : 'A execução local do Stockfish 19 está integrada ao aplicativo Windows e Android.'}
              </p>
            </div>
            <div className="row wrap">
              <button type="button" className="control" onClick={() => onNavigate('settings')}>
                <Settings2 size={15} /> Ajustes e diagnóstico
              </button>
            </div>
          </div>
        </section>

        <section className="panel" aria-label="Desempenho, revisões e evolução">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><Trophy size={19} /></span>
              <div>
                <h2>Evolução e recomendações</h2>
                <p>{snapshot?.activeProfileName ? `Perfil: ${snapshot.activeProfileName}` : 'Indicadores reais do banco local'}</p>
              </div>
            </div>
          </header>
          <div className="panel-body overview-card-body">
            <dl className="overview-stats">
              <div><dt>Precisão média</dt><dd>{snapshot?.avgAccuracyPct != null ? `${snapshot.avgAccuracyPct}%` : '—'}</dd></div>
              <div><dt>Revisões FSRS-5</dt><dd>{snapshot ? snapshot.dueReviewsTotal : '—'}</dd></div>
              <div><dt>Livros prontos</dt><dd>{snapshot ? snapshot.booksInstalled : 13}</dd></div>
              <div><dt>Campeonatos</dt><dd>{snapshot ? snapshot.tournamentsCount : 0}</dd></div>
            </dl>
            {snapshot && snapshot.personalGamesCount > 0 ? (
              <p className="muted">
                Partidas próprias: <strong>{snapshot.personalGamesCount}</strong> ({snapshot.wins}V / {snapshot.draws}E / {snapshot.losses}D)
                {snapshot.ratings.length > 0 && ` · Ratings: ${snapshot.ratings.slice(0, 3).map((r) => `${r.platform} ${formatModality(r.modality)} ${r.latestRating}`).join(', ')}`}
                {snapshot.topOpenings.length > 0 && ` · Top abertura: ${snapshot.topOpenings[0].eco} ${snapshot.topOpenings[0].name}`}.
              </p>
            ) : (
              <p className="muted">
                {snapshot?.recommendedAction ?? 'Conecte sua conta Chess.com/Lichess em Integrações ou comece imediatamente pelas Academias e Livros offline.'}
              </p>
            )}
            <div className="row wrap">
              <button type="button" className="control accent" onClick={() => onNavigate('coach')}>
                Treinador pessoal <ArrowRight size={15} />
              </button>
              <button type="button" className="control" onClick={() => onNavigate('books')}>
                <BookOpen size={15} /> Livros interativos
              </button>
            </div>
          </div>
        </section>
      </div>

      {desktopAvailable && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><History size={19} /></span>
              <div><h2>Partidas recentes no banco</h2><p>Retome qualquer partida importada ou sincronizada em um clique.</p></div>
            </div>
            <button type="button" className="control subtle" onClick={() => onNavigate('catalog')}>
              Ver todas <ArrowRight size={15} />
            </button>
          </header>
          {!overview ? (
            <p className="panel-body muted">Carregando resumo local…</p>
          ) : overview.recentGames.length === 0 ? (
            <div className="panel-body overview-empty">
              <p className="muted">Seu catálogo local ainda está vazio. Importe um arquivo PGN ou sincronize suas partidas do Chess.com e Lichess.</p>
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
                    <th scope="col"><span className="visually-hidden">Ação</span></th>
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
                          <button
                            type="button"
                            className="control compact"
                            disabled={openingId !== null}
                            aria-label={`Abrir ${game.white || 'Brancas'} × ${game.black || 'Pretas'}`}
                            onClick={() => openRecent(game.id)}
                          >
                            {openingId === game.id ? 'Abrindo…' : 'Abrir'} <ArrowRight size={14} />
                          </button>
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
