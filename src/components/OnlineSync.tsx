import { useState, type FormEvent } from 'react'
import { ArrowRight, CloudDownload, RefreshCw } from 'lucide-react'
import { desktopAvailable, describeError } from '../infrastructure/desktop'
import { syncPublicGames, type Platform, type SyncCounts } from '../infrastructure/sync'

const platforms = { chesscom: 'Chess.com', lichess: 'Lichess' }
const empty: SyncCounts = { inserted: 0, duplicates: 0, skipped: 0, rejected: 0, cachedArchives: 0, cancelled: false }

export function OnlineSync({ onCatalog, onRefresh }: { onCatalog: () => void; onRefresh: () => void }) {
  const [job, setJob] = useState<AbortController>()
  const [cancelling, setCancelling] = useState(false)
  const [status, setStatus] = useState('')
  const [counts, setCounts] = useState<SyncCounts>()
  const [error, setError] = useState('')

  async function start(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (job) return
    const data = new FormData(event.currentTarget)
    const platform = data.get('platform') as Platform
    const username = String(data.get('username') ?? '').trim()
    if (!username) {
      setError('Informe o nome de usuário da plataforma.')
      return
    }
    if (!/^[A-Za-z0-9_-]{1,50}$/.test(username) || !/[A-Za-z0-9]/.test(username)) {
      setError('Informe um nome de usuário com letras, números, hífen ou sublinhado.')
      return
    }
    const controller = new AbortController()
    setJob(controller)
    setCancelling(false)
    setStatus(`Consultando ${platforms[platform]}…`)
    setError('')
    setCounts(empty)
    try {
      const summary = await syncPublicGames({ platform, username, fullHistory: data.has('full') },
        controller.signal, setStatus, setCounts)
      setCounts(summary)
      setStatus(summary.cancelled ? 'Sincronização cancelada.' : 'Sincronização concluída.')
    } catch (error) {
      setStatus('Sincronização interrompida.')
      setError(describeError(error))
    } finally {
      setJob(undefined)
      setCancelling(false)
      onRefresh()
    }
  }

  return <section className="panel sync-panel">
    <header className="panel-heading">
      <div className="panel-title"><span className="panel-symbol"><CloudDownload size={19} /></span>
        <div><h2>Partidas públicas</h2><p>Importe partidas concluídas de xadrez clássico usando o nome de usuário.</p></div>
      </div>
      <button type="button" className="control" onClick={onCatalog}>Banco de partidas <ArrowRight size={15} /></button>
    </header>
    {!desktopAvailable ? <p className="panel-body muted">A sincronização está disponível no aplicativo para Windows.</p> : <>
      <form className="panel-body sync-form" noValidate onSubmit={start}>
        <fieldset disabled={Boolean(job)} className="sync-fields">
          <div className="catalog-field">
            <label htmlFor="sync-platform">Plataforma</label>
            <select id="sync-platform" name="platform">
              {Object.entries(platforms).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
            </select>
          </div>
          <div className="catalog-field">
            <label htmlFor="sync-username">Nome de usuário</label>
            <input type="text" autoComplete="off" spellCheck={false} id="sync-username" name="username"
              placeholder="Ex.: MagnusCarlsen" maxLength={64} />
          </div>
          <label className="sync-history"><input name="full" type="checkbox" /> Revisar histórico completo</label>
        </fieldset>
        {job
          ? <button key="cancel" type="button" className="control" disabled={cancelling} onClick={() => {
            setCancelling(true)
            setStatus('Cancelando sincronização…')
            job.abort()
          }}>Cancelar sincronização</button>
          : <button key="start" className="control accent" type="submit"><RefreshCw size={15} /> Sincronizar partidas</button>}
      </form>
      {(counts || error) && <div className="panel-body catalog-progress sync-progress">
        <div role="status" className="catalog-progress">
          {status && <strong>{status}</strong>}
          {counts && <dl>
            <div><dt>Importadas</dt><dd>{counts.inserted}</dd></div>
            <div><dt>Duplicadas</dt><dd>{counts.duplicates}</dd></div>
            <div><dt>Ignoradas</dt><dd>{counts.skipped}</dd></div>
            <div><dt>Rejeitadas</dt><dd>{counts.rejected}</dd></div>
            {counts.cachedArchives > 0 && <div><dt>Arquivos reaproveitados</dt><dd>{counts.cachedArchives}</dd></div>}
          </dl>}
        </div>
        {counts && (counts.cancelled || error) && <p className="muted">As partidas dos lotes já gravados continuam no catálogo.</p>}
        {error && <p className="error" role="alert">{error}</p>}
      </div>}
    </>}
  </section>
}
