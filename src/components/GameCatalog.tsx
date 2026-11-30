import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from 'react'
import { ArrowRight, ChevronLeft, ChevronRight, Database, FileUp, RotateCcw, Search, Trash2 } from 'lucide-react'
import {
  formatModality,
  formatResultBadge,
  formatTimeControl,
  GAME_RESULTS,
  type GamePage,
  type GameResult,
  type SourceFilter,
} from '../domain/catalog'
import { desktop, desktopAvailable, describeError } from '../infrastructure/desktop'
import { importCatalogFile, type ImportProgress } from '../infrastructure/import-catalog'

const outcomes: Record<GameResult, string> = {
  '1-0': 'Vitória das brancas',
  '0-1': 'Vitória das pretas',
  '1/2-1/2': 'Empate',
  '*': 'Sem resultado',
}

const sourceOptions: { value: SourceFilter; label: string }[] = [
  { value: 'pgn', label: 'PGN local' },
  { value: 'chesscom', label: 'Chess.com' },
  { value: 'lichess', label: 'Lichess' },
]

export function GameCatalog({
  active,
  onlineRevision,
  onOpen,
  onCatalogChange,
}: {
  active: boolean
  onlineRevision: number
  onOpen: (pgn: string) => void
  onCatalogChange?: () => void
}) {
  const [searchInput, setSearchInput] = useState('')
  const [filter, setFilter] = useState<{ search: string; result: GameResult | null; source: SourceFilter | null }>({
    search: '',
    result: null,
    source: null,
  })
  const [cursors, setCursors] = useState<(number | null)[]>([null])
  const [revision, setRevision] = useState(0)
  const [page, setPage] = useState<GamePage | null>(null)
  const [loadingPage, setLoadingPage] = useState(false)
  const [listError, setListError] = useState('')
  const [openError, setOpenError] = useState('')
  const [opening, setOpening] = useState<number | null>(null)
  const [confirmDelete, setConfirmDelete] = useState<number | null>(null)
  const [deleting, setDeleting] = useState<number | null>(null)
  const [job, setJob] = useState<AbortController | null>(null)
  const [cancellingImport, setCancellingImport] = useState(false)
  const [progress, setProgress] = useState<ImportProgress | null>(null)
  const [importStatus, setImportStatus] = useState('')
  const [importError, setImportError] = useState('')
  const currentView = useRef(active)
  const beforeId = cursors.at(-1) ?? null
  const hasFilters = Boolean(filter.search || filter.result || filter.source)

  useEffect(() => { currentView.current = active }, [active])

  useEffect(() => {
    if (onlineRevision > 0) setCursors([null])
  }, [onlineRevision])

  useEffect(() => {
    if (!desktopAvailable || !active) return
    let current = true
    setListError('')
    setLoadingPage(true)
    desktop.listCatalogGames({ ...filter, beforeId }).then((result) => {
      if (current) setPage(result)
    }).catch((error: unknown) => {
      if (current) setListError(describeError(error))
    }).finally(() => {
      if (current) setLoadingPage(false)
    })
    return () => { current = false }
  }, [active, beforeId, filter, revision, onlineRevision])

  async function importFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.currentTarget.files?.[0]
    event.currentTarget.value = ''
    if (!file || job) return
    const controller = new AbortController()
    setJob(controller)
    setCancellingImport(false)
    setImportStatus(`Importando ${file.name}…`)
    setImportError('')
    setProgress({ inserted: 0, duplicates: 0, rejected: 0, errors: [] })
    try {
      const result = await importCatalogFile(file, controller.signal, setProgress)
      if (result.error) {
        setImportError(result.error)
        setImportStatus('Importação interrompida.')
      } else {
        setImportStatus(result.cancelled ? 'Importação cancelada.' : 'Importação concluída.')
      }
    } catch (error) {
      setImportError(describeError(error))
      setImportStatus('Importação interrompida.')
    } finally {
      setJob(null)
      setCancellingImport(false)
      setCursors([null])
      setRevision((value) => value + 1)
      onCatalogChange?.()
    }
  }

  function submitSearch(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setCursors([null])
    setOpenError('')
    setConfirmDelete(null)
    setFilter((current) => ({ ...current, search: searchInput.trim() }))
  }

  function clearFilters() {
    setSearchInput('')
    setCursors([null])
    setOpenError('')
    setConfirmDelete(null)
    setFilter({ search: '', result: null, source: null })
  }

  async function open(id: number) {
    setOpening(id)
    setOpenError('')
    try {
      const pgn = await desktop.loadCatalogGame(id)
      if (currentView.current) onOpen(pgn)
    } catch (error) {
      setOpenError(describeError(error))
    } finally {
      setOpening(null)
    }
  }

  async function remove(id: number) {
    setDeleting(id)
    setOpenError('')
    try {
      await desktop.deleteCatalogGame(id)
      setConfirmDelete(null)
      if (page && page.games.length === 1 && cursors.length > 1) {
        setCursors((value) => value.slice(0, -1))
      }
      setRevision((value) => value + 1)
      onCatalogChange?.()
    } catch (error) {
      setOpenError(describeError(error))
    } finally {
      setDeleting(null)
    }
  }

  if (!desktopAvailable) {
    return <p className="feedback">O catálogo SQLite está disponível no aplicativo para Windows.</p>
  }

  const totalCount = page?.totalCount ?? page?.games.length
  const totalLabel = totalCount === undefined
    ? 'A partida escolhida substitui o tabuleiro atual.'
    : totalCount === 0
      ? 'Nenhuma partida listada.'
      : `${totalCount.toLocaleString('pt-BR')} ${totalCount === 1 ? 'partida' : 'partidas'}${hasFilters ? (totalCount === 1 ? ' encontrada' : ' encontradas') : ' no catálogo'} · A partida escolhida substitui o tabuleiro atual.`

  return (
    <div className="catalog-layout">
      <section className="panel">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><FileUp size={19} /></span>
            <div><h2>Importar arquivo PGN</h2><p>Adicione uma ou várias partidas no mesmo arquivo UTF-8.</p></div>
          </div>
          <div className="row wrap">
            {job
              ? (
                <button
                  type="button"
                  className="control"
                  disabled={cancellingImport}
                  onClick={() => {
                    setCancellingImport(true)
                    setImportStatus('Cancelando após o lote em gravação…')
                    job.abort()
                  }}
                >
                  Cancelar importação
                </button>
              )
              : (
                <label className="control accent">
                  <FileUp size={16} /> Selecionar PGN
                  <input aria-label="Selecionar PGN" type="file" accept=".pgn" className="visually-hidden" onChange={importFile} />
                </label>
              )}
          </div>
        </header>
        {progress && (
          <div className="panel-body catalog-progress" role="status">
            <strong>{importStatus}</strong>
            <dl>
              <div><dt>Importadas</dt><dd>{progress.inserted}</dd></div>
              <div><dt>Duplicadas</dt><dd>{progress.duplicates}</dd></div>
              <div><dt>Rejeitadas</dt><dd>{progress.rejected}</dd></div>
            </dl>
            {(job || importError || importStatus === 'Importação cancelada.') && (
              <p className="muted">Os lotes já gravados permanecem no catálogo.</p>
            )}
            {importError && <p className="error">{importError}</p>}
            {progress.errors.length > 0 && (
              <details>
                <summary>Primeiros registros rejeitados</summary>
                <ul>{progress.errors.map((error) => <li key={error}>{error}</li>)}</ul>
              </details>
            )}
          </div>
        )}
      </section>

      <section className="panel" aria-label="Partidas salvas" aria-busy={loadingPage}>
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><Database size={19} /></span>
            <div><h2>Partidas salvas</h2><p>{totalLabel}</p></div>
          </div>
        </header>
        <form className="panel-body catalog-filters" onSubmit={submitSearch}>
          <div className="catalog-field">
            <label htmlFor="catalog-search">Jogador, evento ou ECO</label>
            <input
              id="catalog-search"
              type="search"
              name="search"
              value={searchInput}
              onChange={(event) => setSearchInput(event.target.value)}
              placeholder="Ex.: Caruana, C88 ou Candidatos"
              maxLength={128}
            />
          </div>
          <div className="catalog-field">
            <label htmlFor="catalog-source">Origem</label>
            <select
              id="catalog-source"
              name="source"
              value={filter.source ?? ''}
              onChange={(event) => {
                setCursors([null])
                setConfirmDelete(null)
                setFilter((current) => ({ ...current, source: (event.target.value as SourceFilter) || null }))
              }}
            >
              <option value="">Todas</option>
              {sourceOptions.map((option) => <option value={option.value} key={option.value}>{option.label}</option>)}
            </select>
          </div>
          <div className="catalog-field">
            <label htmlFor="catalog-result">Resultado</label>
            <select
              id="catalog-result"
              name="result"
              value={filter.result ?? ''}
              onChange={(event) => {
                setCursors([null])
                setConfirmDelete(null)
                setFilter((current) => ({ ...current, result: (event.target.value as GameResult) || null }))
              }}
            >
              <option value="">Todos</option>
              {GAME_RESULTS.map((result) => <option value={result} key={result}>{outcomes[result]}</option>)}
            </select>
          </div>
          <button className="control" type="submit"><Search size={16} /> Buscar</button>
          {(hasFilters || searchInput) && (
            <button className="control subtle" type="button" onClick={clearFilters}>
              <RotateCcw size={14} /> Limpar
            </button>
          )}
        </form>
        {openError && <p className="panel-body error" role="alert">{openError}</p>}
        {listError ? (
          <div className="panel-body">
            <p className="error" role="alert">{listError}</p>
            <button type="button" className="control" onClick={() => setRevision((value) => value + 1)}>Recarregar partidas</button>
          </div>
        ) : !page ? (
          <p className="panel-body muted" role="status">Carregando partidas…</p>
        ) : !page.games.length ? (
          <p className="panel-body muted">
            {hasFilters
              ? 'Nenhuma partida corresponde aos filtros aplicados.'
              : 'Nenhuma partida no catálogo. Importe um PGN ou sincronize uma conta para começar.'}
          </p>
        ) : (
          <div className="catalog-table-wrap">
            <table className="catalog-table">
              <thead>
                <tr>
                  <th scope="col">Brancas</th>
                  <th scope="col">Pretas</th>
                  <th scope="col">Evento e ritmo</th>
                  <th scope="col">Data</th>
                  <th scope="col">Resultado</th>
                  <th scope="col">Origem</th>
                  <th scope="col">Lances</th>
                  <th scope="col"><span className="visually-hidden">Ação</span></th>
                </tr>
              </thead>
              <tbody>
                {page.games.map((game) => {
                  const fullMoves = Math.ceil(game.plyCount / 2)
                  const tc = formatTimeControl(game.timeControl)
                  const modality = formatModality(game.modality)
                  const tempoInfo = [modality, tc].filter(Boolean).join(' · ')
                  return (
                    <tr key={game.id}>
                      <td>
                        <span className="catalog-player">{game.white || '—'}</span>
                        {game.whiteRating != null && <span className="catalog-elo">{game.whiteRating}</span>}
                      </td>
                      <td>
                        <span className="catalog-player">{game.black || '—'}</span>
                        {game.blackRating != null && <span className="catalog-elo">{game.blackRating}</span>}
                      </td>
                      <td>
                        <div className="catalog-event">
                          {game.eco && <span className="eco-badge compact-eco">{game.eco}</span>}
                          <span>{game.event || '—'}</span>
                        </div>
                        {tempoInfo && <span className="catalog-sub">{tempoInfo}</span>}
                      </td>
                      <td className="catalog-number">{game.playedOn || '—'}</td>
                      <td className="catalog-number" title={outcomes[game.result]}>
                        <span className="result-pill">{formatResultBadge(game.result)}</span>
                      </td>
                      <td>
                        <div className="source-pills">
                          {game.sources.length
                            ? game.sources.map((source) => (
                              <span key={source} className={`source-pill source-${source}`}>
                                {source === 'chesscom' ? 'Chess.com' : 'Lichess'}
                              </span>
                            ))
                            : <span className="source-pill">PGN</span>}
                        </div>
                      </td>
                      <td className="catalog-number" title={`${game.plyCount} meios-lances`}>{fullMoves}</td>
                      <td>
                        <div className="row catalog-row-actions">
                          <button
                            type="button"
                            className="control compact"
                            disabled={opening !== null || deleting !== null}
                            onClick={() => open(game.id)}
                            aria-label={`Abrir ${game.white || 'Brancas'} × ${game.black || 'Pretas'}`}
                          >
                            {opening === game.id ? 'Abrindo…' : 'Abrir'} <ArrowRight size={14} />
                          </button>
                          {confirmDelete === game.id ? (
                            <>
                              <button
                                type="button"
                                className="control compact danger-control"
                                disabled={deleting !== null}
                                onClick={() => remove(game.id)}
                              >
                                {deleting === game.id ? 'Excluindo…' : 'Confirmar'}
                              </button>
                              <button
                                type="button"
                                className="control subtle compact"
                                disabled={deleting !== null}
                                onClick={() => setConfirmDelete(null)}
                              >
                                Cancelar
                              </button>
                            </>
                          ) : (
                            <button
                              type="button"
                              className="icon-button compact-icon"
                              disabled={opening !== null || deleting !== null}
                              title="Excluir partida do catálogo"
                              aria-label={`Excluir ${game.white || 'Brancas'} × ${game.black || 'Pretas'}`}
                              onClick={() => setConfirmDelete(game.id)}
                            >
                              <Trash2 size={15} />
                            </button>
                          )}
                        </div>
                      </td>
                    </tr>
                  )
                })}
              </tbody>
            </table>
          </div>
        )}
        {page && (cursors.length > 1 || page.nextCursor !== null) && (
          <footer className="catalog-pagination">
            <button type="button" className="control" disabled={cursors.length <= 1} onClick={() => { setConfirmDelete(null); setCursors((value) => value.slice(0, -1)) }}>
              <ChevronLeft size={16} /> Anterior
            </button>
            <span>Página {cursors.length}</span>
            <button type="button" className="control" disabled={page.nextCursor === null} onClick={() => { setConfirmDelete(null); setCursors((value) => [...value, page.nextCursor]) }}>
              Próxima <ChevronRight size={16} />
            </button>
          </footer>
        )}
      </section>
    </div>
  )
}
