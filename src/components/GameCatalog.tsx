import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from 'react'
import { ArrowRight, ChevronLeft, ChevronRight, Database, FileUp, Search } from 'lucide-react'
import { GAME_RESULTS, type GamePage, type GameResult } from '../domain/catalog'
import { desktop, desktopAvailable, describeError } from '../infrastructure/desktop'
import { importCatalogFile, type ImportProgress } from '../infrastructure/import-catalog'

const outcomes: Record<GameResult, string> = {
  '1-0': 'Vitória das brancas',
  '0-1': 'Vitória das pretas',
  '1/2-1/2': 'Empate',
  '*': 'Sem resultado',
}

export function GameCatalog({ active, onlineRevision, onOpen }: { active: boolean; onlineRevision: number; onOpen: (pgn: string) => void }) {
  const [filter, setFilter] = useState<{ search: string; result: GameResult | null }>({ search: '', result: null })
  const [cursors, setCursors] = useState<(number | null)[]>([null])
  const [revision, setRevision] = useState(0)
  const [page, setPage] = useState<GamePage | null>(null)
  const [listError, setListError] = useState('')
  const [openError, setOpenError] = useState('')
  const [opening, setOpening] = useState<number | null>(null)
  const [job, setJob] = useState<AbortController | null>(null)
  const [cancellingImport, setCancellingImport] = useState(false)
  const [progress, setProgress] = useState<ImportProgress | null>(null)
  const [importStatus, setImportStatus] = useState('')
  const [importError, setImportError] = useState('')
  const currentView = useRef(active)
  const beforeId = cursors.at(-1) ?? null

  useEffect(() => { currentView.current = active }, [active])

  useEffect(() => {
    if (onlineRevision > 0) setCursors([null])
  }, [onlineRevision])

  useEffect(() => {
    if (!desktopAvailable || !active) return
    let current = true
    setListError('')
    setPage(null)
    desktop.listCatalogGames({ ...filter, beforeId }).then((result) => {
      if (current) setPage(result)
    }).catch((error: unknown) => {
      if (current) setListError(describeError(error))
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
    }
  }

  function search(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    setCursors([null])
    setOpenError('')
    setFilter({ search: String(data.get('search') ?? ''), result: (data.get('result') as GameResult) || null })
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

  if (!desktopAvailable) {
    return <p className="feedback">O catálogo SQLite está disponível no aplicativo para Windows.</p>
  }

  return <div className="catalog-layout">
    <section className="panel">
      <header className="panel-heading">
        <div className="panel-title"><span className="panel-symbol"><FileUp size={19} /></span>
          <div><h2>Importar arquivo PGN</h2><p>Adicione uma ou várias partidas no mesmo arquivo UTF-8.</p></div>
        </div>
        <div className="row wrap">
          {job
            ? <button className="control" disabled={cancellingImport} onClick={() => {
              setCancellingImport(true)
              setImportStatus('Cancelando após o lote em gravação…')
              job.abort()
            }}>Cancelar importação</button>
            : <label className="control accent"><FileUp size={16} /> Selecionar PGN
              <input aria-label="Selecionar PGN" type="file" accept=".pgn" className="visually-hidden" onChange={importFile} />
            </label>}
        </div>
      </header>
      {progress && <div className="panel-body catalog-progress" role="status">
        <strong>{importStatus}</strong>
        <dl>
          <div><dt>Importadas</dt><dd>{progress.inserted}</dd></div>
          <div><dt>Duplicadas</dt><dd>{progress.duplicates}</dd></div>
          <div><dt>Rejeitadas</dt><dd>{progress.rejected}</dd></div>
        </dl>
        {(job || importError || importStatus === 'Importação cancelada.') && <p className="muted">Os lotes já gravados permanecem no catálogo.</p>}
        {importError && <p className="error">{importError}</p>}
        {progress.errors.length > 0 && <details>
          <summary>Primeiros registros rejeitados</summary>
          <ul>{progress.errors.map((error) => <li key={error}>{error}</li>)}</ul>
        </details>}
      </div>}
    </section>
    <section className="panel" aria-label="Partidas salvas">
      <header className="panel-heading">
        <div className="panel-title"><span className="panel-symbol"><Database size={19} /></span>
          <div><h2>Partidas salvas</h2><p>A partida escolhida substitui o tabuleiro atual.</p></div>
        </div>
      </header>
      <form className="panel-body catalog-filters" onSubmit={search}>
        <div className="catalog-field">
          <label htmlFor="catalog-search">Jogador ou evento</label>
          <input id="catalog-search" type="search" name="search" placeholder="Buscar pelo nome" maxLength={128} />
        </div>
        <div className="catalog-field">
          <label htmlFor="catalog-result">Resultado</label>
          <select id="catalog-result" name="result">
            <option value="">Todos</option>
            {GAME_RESULTS.map((result) => <option value={result} key={result}>{outcomes[result]}</option>)}
          </select>
        </div>
        <button className="control" type="submit"><Search size={16} /> Buscar</button>
      </form>
      {openError && <p className="panel-body error" role="alert">{openError}</p>}
      {listError
        ? <div className="panel-body"><p className="error" role="alert">{listError}</p>
          <button className="control" onClick={() => setRevision((value) => value + 1)}>Recarregar partidas</button></div>
        : !page ? <p className="panel-body muted" role="status">Carregando partidas…</p>
        : !page.games.length ? <p className="panel-body muted">{filter.search || filter.result
          ? 'Nenhuma partida corresponde à busca.' : 'Nenhuma partida no catálogo. Importe um PGN para começar.'}</p>
        : <div className="catalog-table-wrap">
          <table className="catalog-table">
            <thead><tr><th scope="col">Brancas</th><th scope="col">Pretas</th><th scope="col">Evento</th><th scope="col">Data</th><th scope="col">Resultado</th><th scope="col">Origem</th><th scope="col">Meios-lances</th><th scope="col"><span className="visually-hidden">Ação</span></th></tr></thead>
            <tbody>{page.games.map((game) => <tr key={game.id}>
              <td>{game.white || '—'}</td><td>{game.black || '—'}</td><td>{game.event || '—'}</td>
              <td className="catalog-number">{game.playedOn || '—'}</td>
              <td className="catalog-number" title={outcomes[game.result]}>{game.result === '*' ? '—' : game.result}</td>
              <td>{game.sources.length ? game.sources.map((source) => source === 'chesscom' ? 'Chess.com' : 'Lichess').join(', ') : 'PGN'}</td>
              <td className="catalog-number">{game.plyCount}</td>
              <td><button className="control" disabled={opening !== null} onClick={() => open(game.id)}
                aria-label={`Abrir ${game.white || 'Brancas'} × ${game.black || 'Pretas'}`}>{opening === game.id ? 'Abrindo…' : 'Abrir'} <ArrowRight size={15} /></button></td>
            </tr>)}</tbody>
          </table>
        </div>}
      {page && (cursors.length > 1 || page.nextCursor !== null) && <footer className="catalog-pagination">
        <button className="control" disabled={cursors.length <= 1} onClick={() => setCursors((value) => value.slice(0, -1))}><ChevronLeft size={16} /> Anterior</button>
        <span>Página {cursors.length}</span>
        <button className="control" disabled={page.nextCursor === null} onClick={() => setCursors((value) => [...value, page.nextCursor])}>Próxima <ChevronRight size={16} /></button>
      </footer>}
    </section>
  </div>
}
