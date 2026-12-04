import { useCallback, useEffect, useState, type FormEvent } from 'react'
import {
  AlertTriangle,
  ArrowRight,
  CloudDownload,
  History,
  Link2,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Trash2,
  UserPlus,
} from 'lucide-react'
import {
  catalogGame,
  type DeletedTombstone,
  type NormalizedModality,
  type PlayerAccount,
  type PlayerProfile,
} from '../domain/catalog'
import { desktop, desktopAvailable, describeError } from '../infrastructure/desktop'
import {
  syncPublicGames,
  type Platform,
  type RejectedSyncGame,
  type SyncCounts,
  type SyncMode,
  type SyncRunRecord,
} from '../infrastructure/sync'

const platforms: Record<Platform, string> = { chesscom: 'Chess.com', lichess: 'Lichess' }
const modeLabels: Record<SyncMode, string> = {
  incremental: 'Incremental',
  full: 'Histórico completo',
  reconcile: 'Reconciliação',
  startup: 'Ao abrir',
}
const statusLabels: Record<SyncRunRecord['status'], string> = {
  running: 'Em andamento',
  completed: 'Concluída',
  cancelled: 'Cancelada',
  failed: 'Interrompida',
}
const PRIORITY_MODALITIES: NormalizedModality[] = ['Classical', 'Rapid', 'Blitz']
const empty: SyncCounts = { inserted: 0, duplicates: 0, skipped: 0, rejected: 0, cachedArchives: 0, cancelled: false }

function formatDateTime(ms: number | null): string {
  if (!ms) return 'Nunca'
  return new Date(ms).toLocaleString('pt-BR', { dateStyle: 'short', timeStyle: 'short' })
}

export function OnlineSync({ onCatalog, onRefresh }: { onCatalog: () => void; onRefresh: () => void }) {
  const [profiles, setProfiles] = useState<PlayerProfile[]>([])
  const [selectedProfileId, setSelectedProfileId] = useState<number | null>(null)
  const [newProfileName, setNewProfileName] = useState('')
  const [accountPlatform, setAccountPlatform] = useState<Platform>('chesscom')
  const [accountUsername, setAccountUsername] = useState('')
  const [accountAutoSync, setAccountAutoSync] = useState(true)
  const [modalityScope, setModalityScope] = useState<'all' | 'priority'>('all')
  const [runs, setRuns] = useState<SyncRunRecord[]>([])
  const [rejectedGames, setRejectedGames] = useState<RejectedSyncGame[]>([])
  const [tombstones, setTombstones] = useState<DeletedTombstone[]>([])
  const [manageError, setManageError] = useState('')
  const [manageNotice, setManageNotice] = useState('')
  const [busyAction, setBusyAction] = useState(false)

  const [job, setJob] = useState<AbortController>()
  const [cancelling, setCancelling] = useState(false)
  const [status, setStatus] = useState('')
  const [counts, setCounts] = useState<SyncCounts>()
  const [error, setError] = useState('')

  const refreshMetadata = useCallback(async () => {
    if (!desktopAvailable) return
    const [profRes, runsRes, rejRes, tombRes] = await Promise.allSettled([
      desktop.listPlayerProfiles(),
      desktop.listSyncRuns(20),
      desktop.listRejectedSyncGames(50),
      desktop.listDeletedTombstones(50),
    ])
    if (profRes.status === 'fulfilled' && Array.isArray(profRes.value)) {
      const list = profRes.value
      setProfiles(list)
      setSelectedProfileId((current) => {
        if (current && list.some((p) => p.id === current)) return current
        return list.find((p) => p.isPrimary)?.id ?? list[0]?.id ?? null
      })
    }
    if (runsRes.status === 'fulfilled' && Array.isArray(runsRes.value)) setRuns(runsRes.value)
    if (rejRes.status === 'fulfilled' && Array.isArray(rejRes.value)) setRejectedGames(rejRes.value)
    if (tombRes.status === 'fulfilled' && Array.isArray(tombRes.value)) setTombstones(tombRes.value)
  }, [])

  useEffect(() => {
    void refreshMetadata()
  }, [refreshMetadata])

  async function runSync(options: {
    platform: Platform
    username: string
    mode: SyncMode
    accountId?: number | null
    resumeRunId?: number | null
  }) {
    if (job) return
    const cleanUser = options.username.trim()
    if (!cleanUser) {
      setError('Informe o nome de usuário da plataforma.')
      return
    }
    if (!/^[A-Za-z0-9_-]{1,50}$/.test(cleanUser) || !/[A-Za-z0-9]/.test(cleanUser)) {
      setError('Informe um nome de usuário com letras, números, hífen ou sublinhado.')
      return
    }
    const controller = new AbortController()
    setJob(controller)
    setCancelling(false)
    setStatus(`Consultando ${platforms[options.platform]}…`)
    setError('')
    setCounts(empty)
    try {
      const summary = await syncPublicGames(
        {
          platform: options.platform,
          username: cleanUser,
          fullHistory: options.mode === 'full',
          accountId: options.accountId ?? null,
          mode: options.mode,
          resumeRunId: options.resumeRunId ?? null,
          modalities: modalityScope === 'priority' ? PRIORITY_MODALITIES : null,
        },
        controller.signal,
        setStatus,
        setCounts,
      )
      setCounts(summary)
      setStatus(summary.cancelled ? 'Sincronização cancelada.' : 'Sincronização concluída.')
    } catch (err) {
      setStatus('Sincronização interrompida.')
      setError(describeError(err))
    } finally {
      setJob(undefined)
      setCancelling(false)
      onRefresh()
      void refreshMetadata()
    }
  }

  async function startAdHoc(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (job) return
    const data = new FormData(event.currentTarget)
    const platform = data.get('platform') as Platform
    const username = String(data.get('username') ?? '')
    const full = data.has('full')
    await runSync({
      platform,
      username,
      mode: full ? 'full' : 'incremental',
    })
  }

  async function handleCreateProfile(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const displayName = newProfileName.trim()
    if (!displayName) {
      setManageError('Informe um nome para o perfil de jogador.')
      return
    }
    setBusyAction(true)
    setManageError('')
    setManageNotice('')
    try {
      const created = await desktop.savePlayerProfile({ displayName, isPrimary: profiles.length === 0 })
      setNewProfileName('')
      setSelectedProfileId(created.id)
      setManageNotice(`Perfil "${created.displayName}" salvo.`)
      await refreshMetadata()
      onRefresh()
    } catch (err) {
      setManageError(describeError(err))
    } finally {
      setBusyAction(false)
    }
  }

  async function handleLinkAccount(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!selectedProfileId) {
      setManageError('Crie ou selecione um perfil local antes de vincular uma conta.')
      return
    }
    const cleanUser = accountUsername.trim()
    if (!cleanUser) {
      setManageError('Informe o nome de usuário público da conta.')
      return
    }
    setBusyAction(true)
    setManageError('')
    setManageNotice('')
    try {
      const linked = await desktop.upsertPlayerAccount({
        profileId: selectedProfileId,
        platform: accountPlatform,
        username: cleanUser,
        autoSync: accountAutoSync,
      })
      setAccountUsername('')
      setManageNotice(`Conta ${platforms[linked.platform]} (${linked.displayUsername || linked.username}) vinculada.`)
      await refreshMetadata()
      onRefresh()
    } catch (err) {
      setManageError(describeError(err))
    } finally {
      setBusyAction(false)
    }
  }

  async function handleToggleAutoSync(account: PlayerAccount) {
    setBusyAction(true)
    setManageError('')
    try {
      await desktop.upsertPlayerAccount({
        id: account.id,
        profileId: account.profileId,
        platform: account.platform,
        username: account.displayUsername || account.username,
        autoSync: !account.autoSync,
      })
      await refreshMetadata()
    } catch (err) {
      setManageError(describeError(err))
    } finally {
      setBusyAction(false)
    }
  }

  async function handleRemoveAccount(account: PlayerAccount) {
    setBusyAction(true)
    setManageError('')
    setManageNotice('')
    try {
      await desktop.deletePlayerAccount(account.id)
      setManageNotice(`Vínculo com ${account.displayUsername || account.username} removido.`)
      await refreshMetadata()
      onRefresh()
    } catch (err) {
      setManageError(describeError(err))
    } finally {
      setBusyAction(false)
    }
  }

  async function handleRetryRejected(entry: RejectedSyncGame) {
    setBusyAction(true)
    setManageError('')
    setManageNotice('')
    try {
      let parsed = null
      if (entry.rawPgn.trim()) {
        try {
          parsed = catalogGame(entry.rawPgn)
        } catch {
          parsed = null
        }
      }
      const ok = await desktop.retryRejectedSyncGame(entry.id, parsed)
      setManageNotice(ok
        ? `Partida ${entry.externalId} importada com sucesso na nova tentativa.`
        : `A partida ${entry.externalId} ainda não pôde ser validada; motivo atualizado.`)
      await refreshMetadata()
      onRefresh()
    } catch (err) {
      setManageError(describeError(err))
    } finally {
      setBusyAction(false)
    }
  }

  async function handleDismissRejected(id: number) {
    setBusyAction(true)
    setManageError('')
    try {
      await desktop.dismissRejectedSyncGame(id)
      await refreshMetadata()
    } catch (err) {
      setManageError(describeError(err))
    } finally {
      setBusyAction(false)
    }
  }

  async function handleRestoreTombstone(tombstone: DeletedTombstone, immediate: boolean) {
    setBusyAction(true)
    setManageError('')
    setManageNotice('')
    try {
      let parsed = null
      if (immediate && tombstone.pgn.trim()) {
        parsed = catalogGame(tombstone.pgn)
      }
      const restored = await desktop.restoreDeletedTombstone(tombstone.platform, tombstone.externalId, parsed)
      setManageNotice(restored
        ? `Partida ${tombstone.externalId} restaurada imediatamente no banco.`
        : `Bloqueio removido para ${tombstone.externalId}. Ela será reimportada na próxima sincronização.`)
      await refreshMetadata()
      onRefresh()
    } catch (err) {
      setManageError(describeError(err))
    } finally {
      setBusyAction(false)
    }
  }

  const activeProfile = profiles.find((p) => p.id === selectedProfileId) ?? profiles[0] ?? null

  return (
    <div className="sync-layout">
      {manageError && <p className="feedback error" role="alert">{manageError}</p>}
      {manageNotice && <p className="feedback" role="status">{manageNotice}</p>}

      {desktopAvailable && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><UserPlus size={19} /></span>
              <div>
                <h2>Perfis locais e contas vinculadas</h2>
                <p>Cadastre suas contas Chess.com e Lichess uma única vez para identificar automaticamente suas cores e seu histórico pessoal.</p>
              </div>
            </div>
            <div className="catalog-field compact-field">
              <label htmlFor="sync-modality-scope">Ritmos importados</label>
              <select
                id="sync-modality-scope"
                value={modalityScope}
                disabled={Boolean(job)}
                onChange={(event) => setModalityScope(event.target.value as 'all' | 'priority')}
              >
                <option value="all">Todos os ritmos (priorizando Clássicas, Rápidas e Blitz)</option>
                <option value="priority">Somente Clássicas, Rápidas e Blitz</option>
              </select>
            </div>
          </header>
          <div className="panel-body sync-profiles-body">
            <form className="row wrap sync-inline-form" onSubmit={handleCreateProfile}>
              <div className="catalog-field">
                <label htmlFor="profile-name">Novo perfil local</label>
                <input
                  id="profile-name"
                  type="text"
                  value={newProfileName}
                  maxLength={80}
                  placeholder="Ex.: Eduardo (Principal)"
                  onChange={(event) => setNewProfileName(event.target.value)}
                />
              </div>
              <button type="submit" className="control" disabled={busyAction || !newProfileName.trim()}>
                <Plus size={15} /> Criar perfil
              </button>
              {profiles.length > 0 && (
                <div className="catalog-field">
                  <label htmlFor="profile-select">Perfil ativo</label>
                  <select
                    id="profile-select"
                    value={activeProfile?.id ?? ''}
                    onChange={(event) => setSelectedProfileId(Number(event.target.value) || null)}
                  >
                    {profiles.map((profile) => (
                      <option key={profile.id} value={profile.id}>
                        {profile.displayName} {profile.isPrimary ? '(Principal)' : ''} · {profile.personalGameCount} partidas
                      </option>
                    ))}
                  </select>
                </div>
              )}
            </form>

            {activeProfile && (
              <>
                <form className="row wrap sync-inline-form" onSubmit={handleLinkAccount}>
                  <div className="catalog-field compact-field">
                    <label htmlFor="link-platform">Plataforma da conta</label>
                    <select
                      id="link-platform"
                      value={accountPlatform}
                      onChange={(event) => setAccountPlatform(event.target.value as Platform)}
                    >
                      <option value="chesscom">Chess.com</option>
                      <option value="lichess">Lichess</option>
                    </select>
                  </div>
                  <div className="catalog-field">
                    <label htmlFor="link-username">Usuário para vincular a {activeProfile.displayName}</label>
                    <input
                      id="link-username"
                      type="text"
                      value={accountUsername}
                      maxLength={50}
                      autoComplete="off"
                      spellCheck={false}
                      placeholder="Ex.: meu_usuario"
                      onChange={(event) => setAccountUsername(event.target.value)}
                    />
                  </div>
                  <label className="sync-history">
                    <input
                      type="checkbox"
                      checked={accountAutoSync}
                      onChange={(event) => setAccountAutoSync(event.target.checked)}
                    />
                    Atualizar ao abrir
                  </label>
                  <button type="submit" className="control accent" disabled={busyAction || !accountUsername.trim()}>
                    <Link2 size={15} /> Vincular conta
                  </button>
                </form>

                {activeProfile.accounts.length > 0 ? (
                  <div className="account-list">
                    {activeProfile.accounts.map((account) => (
                      <article key={account.id} className="account-card">
                        <div className="account-meta">
                          <div className="row wrap">
                            <span className={`source-pill source-${account.platform}`}>
                              {platforms[account.platform]}
                            </span>
                            <strong>{account.displayUsername || account.username}</strong>
                            <span className="muted">{account.gameCount} {account.gameCount === 1 ? 'partida' : 'partidas'}</span>
                          </div>
                          <p className="muted account-sub">
                            Última sinc.: {formatDateTime(account.lastSyncedAtMs)} · Reconciliação: {formatDateTime(account.lastReconciledAtMs)}
                          </p>
                        </div>
                        <div className="row wrap">
                          <label className="auto-analyze-toggle">
                            <input
                              type="checkbox"
                              checked={account.autoSync}
                              disabled={busyAction || Boolean(job)}
                              onChange={() => handleToggleAutoSync(account)}
                            />
                            Ao abrir
                          </label>
                          <button
                            type="button"
                            className="control compact accent"
                            disabled={Boolean(job)}
                            onClick={() => runSync({
                              platform: account.platform,
                              username: account.username,
                              mode: 'incremental',
                              accountId: account.id,
                            })}
                          >
                            <RefreshCw size={14} /> Sincronizar
                          </button>
                          <button
                            type="button"
                            className="control compact"
                            disabled={Boolean(job)}
                            onClick={() => runSync({
                              platform: account.platform,
                              username: account.username,
                              mode: 'full',
                              accountId: account.id,
                            })}
                          >
                            Histórico completo
                          </button>
                          <button
                            type="button"
                            className="control compact subtle"
                            disabled={Boolean(job)}
                            title="Revalida arquivos mensais antigos (ETag/304) ou janela ampliada de 90 dias"
                            onClick={() => runSync({
                              platform: account.platform,
                              username: account.username,
                              mode: 'reconcile',
                              accountId: account.id,
                            })}
                          >
                            <RotateCcw size={13} /> Reconciliar
                          </button>
                          <button
                            type="button"
                            className="icon-button compact-icon"
                            disabled={busyAction || Boolean(job)}
                            aria-label={`Remover vínculo de ${account.username}`}
                            title="Remover vínculo"
                            onClick={() => handleRemoveAccount(account)}
                          >
                            <Trash2 size={15} />
                          </button>
                        </div>
                      </article>
                    ))}
                  </div>
                ) : (
                  <p className="muted">Nenhuma conta vinculada a {activeProfile.displayName} ainda. Vincule suas contas Chess.com ou Lichess acima.</p>
                )}
              </>
            )}
          </div>
        </section>
      )}

      <section className="panel sync-panel">
        <header className="panel-heading">
          <div className="panel-title"><span className="panel-symbol"><CloudDownload size={19} /></span>
            <div>
              <h2>Partidas públicas</h2>
              <p>Sincronize uma conta pública avulsa (marcada como adversário caso não esteja vinculada ao seu perfil).</p>
            </div>
          </div>
          <button type="button" className="control" onClick={onCatalog}>Banco de partidas <ArrowRight size={15} /></button>
        </header>
        {!desktopAvailable ? <p className="panel-body muted">A sincronização está disponível no aplicativo para Windows.</p> : <>
          <form className="panel-body sync-form" noValidate onSubmit={startAdHoc}>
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
            {counts && (counts.cancelled || error) && <p className="muted">As partidas dos lotes já gravados continuam no catálogo e podem ser retomadas pelo histórico abaixo.</p>}
            {error && <p className="error" role="alert">{error}</p>}
          </div>}
        </>}
      </section>

      {desktopAvailable && runs.length > 0 && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol"><History size={19} /></span>
              <div><h2>Histórico de sincronizações</h2><p>Progresso, erros e retomada de importações interrompidas.</p></div>
            </div>
          </header>
          <div className="catalog-table-wrap">
            <table className="catalog-table">
              <thead>
                <tr>
                  <th scope="col">Conta</th>
                  <th scope="col">Modo</th>
                  <th scope="col">Situação</th>
                  <th scope="col">Contagem</th>
                  <th scope="col">Início</th>
                  <th scope="col"><span className="visually-hidden">Ação</span></th>
                </tr>
              </thead>
              <tbody>
                {runs.map((entry) => {
                  const canResume = (entry.status === 'failed' || entry.status === 'cancelled') && Boolean(entry.resumeCursor)
                  return (
                    <tr key={entry.id}>
                      <td>
                        <span className={`source-pill source-${entry.platform}`}>{platforms[entry.platform]}</span>{' '}
                        <strong>{entry.username}</strong>
                        {entry.errorMessage && <p className="catalog-sub error">{entry.errorMessage}</p>}
                      </td>
                      <td>{modeLabels[entry.mode]}</td>
                      <td>
                        <span className={`status-pill status-${entry.status}`}>{statusLabels[entry.status]}</span>
                      </td>
                      <td className="catalog-number">
                        +{entry.inserted} · dup {entry.duplicates} · ign {entry.skipped} · rej {entry.rejected}
                      </td>
                      <td className="catalog-number">{formatDateTime(entry.startedAtMs)}</td>
                      <td>
                        {canResume && (
                          <button
                            type="button"
                            className="control compact accent"
                            disabled={Boolean(job)}
                            onClick={() => runSync({
                              platform: entry.platform,
                              username: entry.username,
                              mode: entry.mode,
                              accountId: entry.accountId,
                              resumeRunId: entry.id,
                            })}
                          >
                            <Play size={13} /> Retomar
                          </button>
                        )}
                      </td>
                    </tr>
                  )
                })}
              </tbody>
            </table>
          </div>
        </section>
      )}

      {desktopAvailable && (rejectedGames.length > 0 || tombstones.length > 0) && (
        <div className="sync-secondary-panels">
          {rejectedGames.length > 0 && (
            <details className="panel sync-details">
              <summary className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol"><AlertTriangle size={18} /></span>
                  <div>
                    <h2>Partidas rejeitadas ({rejectedGames.length})</h2>
                    <p>Registros com falha de validação ou NDJSON, com motivo e opção de nova tentativa.</p>
                  </div>
                </div>
              </summary>
              <div className="catalog-table-wrap">
                <table className="catalog-table">
                  <thead>
                    <tr>
                      <th scope="col">Origem</th>
                      <th scope="col">Motivo</th>
                      <th scope="col">Tentativas</th>
                      <th scope="col"><span className="visually-hidden">Ações</span></th>
                    </tr>
                  </thead>
                  <tbody>
                    {rejectedGames.map((item) => (
                      <tr key={item.id}>
                        <td>
                          <span className={`source-pill source-${item.platform}`}>{platforms[item.platform]}</span>{' '}
                          <span className="mono-tag">{item.externalId}</span>
                        </td>
                        <td>{item.reason}</td>
                        <td className="catalog-number">{item.attempts}</td>
                        <td>
                          <div className="row">
                            <button
                              type="button"
                              className="control compact"
                              disabled={busyAction || !item.rawPgn}
                              title={item.rawPgn ? 'Revalidar e importar novamente' : 'Sem PGN bruto para nova tentativa local'}
                              onClick={() => handleRetryRejected(item)}
                            >
                              Tentar novamente
                            </button>
                            <button
                              type="button"
                              className="control compact subtle"
                              disabled={busyAction}
                              onClick={() => handleDismissRejected(item.id)}
                            >
                              Descartar
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </details>
          )}

          {tombstones.length > 0 && (
            <details className="panel sync-details">
              <summary className="panel-heading">
                <div className="panel-title">
                  <span className="panel-symbol"><RotateCcw size={18} /></span>
                  <div>
                    <h2>Partidas sincronizadas excluídas ({tombstones.length})</h2>
                    <p>Tombstones evitam ressurreição automática; restaure quando desejar trazê-las de volta.</p>
                  </div>
                </div>
              </summary>
              <div className="catalog-table-wrap">
                <table className="catalog-table">
                  <thead>
                    <tr>
                      <th scope="col">Partida</th>
                      <th scope="col">Origem</th>
                      <th scope="col">Data</th>
                      <th scope="col"><span className="visually-hidden">Ações</span></th>
                    </tr>
                  </thead>
                  <tbody>
                    {tombstones.map((tomb) => (
                      <tr key={`${tomb.platform}:${tomb.externalId}`}>
                        <td>
                          <strong>{tomb.white || 'Brancas'}</strong> × <strong>{tomb.black || 'Pretas'}</strong>
                        </td>
                        <td>
                          <span className={`source-pill source-${tomb.platform}`}>{platforms[tomb.platform]}</span>{' '}
                          <span className="mono-tag">{tomb.externalId}</span>
                        </td>
                        <td className="catalog-number">{tomb.playedOn || '—'}</td>
                        <td>
                          <div className="row">
                            {tomb.hasPgnSnapshot && (
                              <button
                                type="button"
                                className="control compact accent"
                                disabled={busyAction}
                                onClick={() => handleRestoreTombstone(tomb, true)}
                              >
                                Restaurar agora
                              </button>
                            )}
                            <button
                              type="button"
                              className="control compact"
                              disabled={busyAction}
                              onClick={() => handleRestoreTombstone(tomb, false)}
                            >
                              Liberar reimportação
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </details>
          )}
        </div>
      )}
    </div>
  )
}
