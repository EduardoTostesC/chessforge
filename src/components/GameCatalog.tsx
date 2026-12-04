import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from 'react'
import { Activity, ArrowRight, ChevronLeft, ChevronRight, Clock, Database, FileUp, Play, RotateCcw, Search, SlidersHorizontal, Trash2 } from 'lucide-react'
import {
  formatModality,
  formatModalityTooltip,
  formatOwnership,
  formatResultBadge,
  formatTimeControl,
  GAME_RESULTS,
  NORMALIZED_MODALITIES,
  type AnalysisStatusFilter,
  type CatalogSort,
  type GameOwnership,
  type GamePage,
  type GameQuery,
  type GameResult,
  type NormalizedModality,
  type PageCursor,
  type PlayerColor,
  type PlayerOutcomeFilter,
  type PlayerProfile,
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

const sortOptions: { value: CatalogSort; label: string }[] = [
  { value: 'played_desc', label: 'Data da partida (mais recentes)' },
  { value: 'played_asc', label: 'Data da partida (mais antigas)' },
  { value: 'rating_desc', label: 'Maior rating' },
  { value: 'imported_desc', label: 'Ordem de importação' },
]

const ownershipTabs: { value: GameOwnership | null; label: string }[] = [
  { value: null, label: 'Todas' },
  { value: 'personal', label: 'Minhas partidas' },
  { value: 'reference', label: 'Referência' },
  { value: 'opponent', label: 'Adversários' },
]

type FilterState = Omit<GameQuery, 'beforeId' | 'cursor'>

const defaultFilter: FilterState = {
  search: '',
  result: null,
  source: null,
  sortBy: 'played_desc',
  ownership: null,
  profileId: null,
  accountId: null,
  modality: null,
  dateFrom: null,
  dateTo: null,
  playerOutcome: null,
  playerColor: null,
  minRating: null,
  maxRating: null,
  opening: null,
  opponent: null,
  analysisStatus: null,
}

export function GameCatalog({
  active,
  onlineRevision,
  onOpen,
  onReview,
  onAnalyzeBatch,
  onCatalogChange,
}: {
  active: boolean
  onlineRevision: number
  onOpen: (pgn: string, gameId: number) => void
  onReview?: (gameId: number) => void
  onAnalyzeBatch?: (gameIds: number[] | 'unanalyzed') => void
  onCatalogChange?: () => void
}) {
  const [profiles, setProfiles] = useState<PlayerProfile[]>([])
  const [selectedIds, setSelectedIds] = useState<number[]>([])
  const [importOwnership, setImportOwnership] = useState<'auto' | GameOwnership>('auto')
  const [searchInput, setSearchInput] = useState('')
  const [openingInput, setOpeningInput] = useState('')
  const [opponentInput, setOpponentInput] = useState('')
  const [minRatingInput, setMinRatingInput] = useState('')
  const [maxRatingInput, setMaxRatingInput] = useState('')
  const [filter, setFilter] = useState<FilterState>(defaultFilter)
  const [cursors, setCursors] = useState<(PageCursor | null)[]>([null])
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
  const currentCursor = cursors.at(-1) ?? null
  const hasFilters = Boolean(
    filter.search
    || filter.result
    || filter.source
    || filter.ownership
    || filter.profileId
    || filter.accountId
    || filter.modality
    || filter.dateFrom
    || filter.dateTo
    || filter.playerOutcome
    || filter.playerColor
    || filter.minRating
    || filter.maxRating
    || filter.opening
    || filter.opponent
    || filter.analysisStatus,
  )

  useEffect(() => { currentView.current = active }, [active])

  useEffect(() => {
    if (!desktopAvailable || !active) return
    let mounted = true
    desktop.listPlayerProfiles().then((list) => {
      if (mounted && Array.isArray(list)) setProfiles(list)
    }).catch(() => {})
    return () => { mounted = false }
  }, [active, onlineRevision, revision])

  useEffect(() => {
    if (onlineRevision > 0) setCursors([null])
  }, [onlineRevision])

  useEffect(() => {
    if (!desktopAvailable || !active) return
    let current = true
    setListError('')
    setLoadingPage(true)
    const query: GameQuery = {
      ...filter,
      cursor: currentCursor,
      beforeId: filter.sortBy === 'imported_desc' ? (currentCursor?.id ?? null) : null,
    }
    desktop.listCatalogGames(query).then((result) => {
      if (current) setPage(result)
    }).catch((error: unknown) => {
      if (current) setListError(describeError(error))
    }).finally(() => {
      if (current) setLoadingPage(false)
    })
    return () => { current = false }
  }, [active, currentCursor, filter, revision, onlineRevision])

  function updateFilter(patch: Partial<FilterState>) {
    setCursors([null])
    setConfirmDelete(null)
    setOpenError('')
    setFilter((current) => ({ ...current, ...patch }))
  }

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
      const primaryProfile = profiles.find((p) => p.isPrimary) ?? profiles[0] ?? null
      const result = await importCatalogFile(
        file,
        controller.signal,
        setProgress,
        importOwnership === 'auto'
          ? undefined
          : { ownership: importOwnership, profileId: importOwnership === 'personal' ? (primaryProfile?.id ?? null) : null },
      )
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
    const parseNum = (raw: string) => {
      const trimmed = raw.trim()
      if (!/^\d{2,4}$/.test(trimmed)) return null
      const n = Number(trimmed)
      return n <= 4000 ? n : null
    }
    updateFilter({
      search: searchInput.trim(),
      opening: openingInput.trim() || null,
      opponent: opponentInput.trim() || null,
      minRating: parseNum(minRatingInput),
      maxRating: parseNum(maxRatingInput),
    })
  }

  function clearFilters() {
    setSearchInput('')
    setOpeningInput('')
    setOpponentInput('')
    setMinRatingInput('')
    setMaxRatingInput('')
    setCursors([null])
    setOpenError('')
    setConfirmDelete(null)
    setFilter(defaultFilter)
  }

  async function open(id: number) {
    setOpening(id)
    setOpenError('')
    try {
      const pgn = await desktop.loadCatalogGame(id)
      if (currentView.current) onOpen(pgn, id)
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

  const allAccounts = profiles.flatMap((profile) => profile.accounts)
  const totalCount = page?.totalCount ?? page?.games.length
  const totalLabel = totalCount === undefined
    ? 'A partida escolhida substitui o tabuleiro atual.'
    : totalCount === 0
      ? 'Nenhuma partida listada.'
      : `${totalCount.toLocaleString('pt-BR')} ${totalCount === 1 ? 'partida' : 'partidas'}${hasFilters ? (totalCount === 1 ? ' encontrada' : ' encontradas') : ' no catálogo'} · A partida escolhida substitui o tabuleiro atual.`
  const nextCursor: PageCursor | null = page?.nextPageCursor
    ?? (page?.nextCursor != null ? { sortValue: page.nextCursor, id: page.nextCursor } : null)

  return (
    <div className="catalog-layout">
      <section className="panel">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><FileUp size={19} /></span>
            <div><h2>Importar arquivo PGN</h2><p>Adicione uma ou várias partidas presenciais ou online no mesmo arquivo UTF-8.</p></div>
          </div>
          <div className="row wrap">
            <select
              aria-label="Classificação da importação PGN"
              value={importOwnership}
              disabled={Boolean(job)}
              onChange={(event) => setImportOwnership(event.target.value as 'auto' | GameOwnership)}
            >
              <option value="auto">Classificação automática</option>
              <option value="personal">Minhas partidas</option>
              <option value="reference">Referência</option>
              <option value="opponent">Adversários</option>
            </select>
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
          <div className="segmented" role="group" aria-label="Tipo de partida">
            {ownershipTabs.map((tab) => (
              <button
                key={tab.label}
                type="button"
                aria-pressed={filter.ownership === tab.value}
                onClick={() => updateFilter({ ownership: tab.value })}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </header>
        <form className="panel-body catalog-filters-wrap" onSubmit={submitSearch}>
          <div className="catalog-filters">
            <div className="catalog-field">
              <label htmlFor="catalog-search">Jogador, evento, abertura ou ECO</label>
              <input
                id="catalog-search"
                type="search"
                name="search"
                value={searchInput}
                onChange={(event) => setSearchInput(event.target.value)}
                placeholder="Ex.: Caruana, C88, Siciliana ou Candidatos"
                maxLength={128}
              />
            </div>
            <div className="catalog-field">
              <label htmlFor="catalog-modality">Modalidade</label>
              <select
                id="catalog-modality"
                value={filter.modality ?? ''}
                onChange={(event) => updateFilter({ modality: (event.target.value as NormalizedModality) || null })}
              >
                <option value="">Todas</option>
                {NORMALIZED_MODALITIES.map((mod) => (
                  <option key={mod} value={mod}>{formatModality(mod)}</option>
                ))}
              </select>
            </div>
            <div className="catalog-field">
              <label htmlFor="catalog-source">Origem</label>
              <select
                id="catalog-source"
                name="source"
                value={filter.source ?? ''}
                onChange={(event) => updateFilter({ source: (event.target.value as SourceFilter) || null })}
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
                onChange={(event) => updateFilter({ result: (event.target.value as GameResult) || null })}
              >
                <option value="">Todos</option>
                {GAME_RESULTS.map((result) => <option value={result} key={result}>{outcomes[result]}</option>)}
              </select>
            </div>
            <div className="catalog-field">
              <label htmlFor="catalog-sort">Ordenação</label>
              <select
                id="catalog-sort"
                value={filter.sortBy ?? 'played_desc'}
                onChange={(event) => updateFilter({ sortBy: event.target.value as CatalogSort })}
              >
                {sortOptions.map((opt) => <option key={opt.value} value={opt.value}>{opt.label}</option>)}
              </select>
            </div>
            <button className="control" type="submit"><Search size={16} /> Buscar</button>
            {(hasFilters || searchInput || openingInput || opponentInput || minRatingInput || maxRatingInput) && (
              <button className="control subtle" type="button" onClick={clearFilters}>
                <RotateCcw size={14} /> Limpar
              </button>
            )}
          </div>

          <details className="advanced-filters">
            <summary><SlidersHorizontal size={14} /> Filtros avançados (perfil, conta, cor, período, rating, abertura, adversário e análise)</summary>
            <div className="advanced-filters-grid">
              {profiles.length > 0 && (
                <div className="catalog-field">
                  <label htmlFor="catalog-profile">Perfil</label>
                  <select
                    id="catalog-profile"
                    value={filter.profileId ?? ''}
                    onChange={(event) => updateFilter({ profileId: event.target.value ? Number(event.target.value) : null })}
                  >
                    <option value="">Todos</option>
                    {profiles.map((p) => <option key={p.id} value={p.id}>{p.displayName}</option>)}
                  </select>
                </div>
              )}
              {allAccounts.length > 0 && (
                <div className="catalog-field">
                  <label htmlFor="catalog-account">Conta vinculada</label>
                  <select
                    id="catalog-account"
                    value={filter.accountId ?? ''}
                    onChange={(event) => updateFilter({ accountId: event.target.value ? Number(event.target.value) : null })}
                  >
                    <option value="">Todas</option>
                    {allAccounts.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.platform === 'chesscom' ? 'Chess.com' : 'Lichess'} · {a.displayUsername || a.username}
                      </option>
                    ))}
                  </select>
                </div>
              )}
              <div className="catalog-field">
                <label htmlFor="catalog-outcome">Resultado do jogador</label>
                <select
                  id="catalog-outcome"
                  value={filter.playerOutcome ?? ''}
                  onChange={(event) => updateFilter({ playerOutcome: (event.target.value as PlayerOutcomeFilter) || null })}
                >
                  <option value="">Qualquer</option>
                  <option value="win">Vitória</option>
                  <option value="draw">Empate</option>
                  <option value="loss">Derrota</option>
                </select>
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-color">Cor do jogador</label>
                <select
                  id="catalog-color"
                  value={filter.playerColor ?? ''}
                  onChange={(event) => updateFilter({ playerColor: (event.target.value as PlayerColor) || null })}
                >
                  <option value="">Ambas</option>
                  <option value="white">Brancas</option>
                  <option value="black">Pretas</option>
                </select>
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-date-from">De</label>
                <input
                  id="catalog-date-from"
                  type="date"
                  value={filter.dateFrom ?? ''}
                  onChange={(event) => updateFilter({ dateFrom: event.target.value || null })}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-date-to">Até</label>
                <input
                  id="catalog-date-to"
                  type="date"
                  value={filter.dateTo ?? ''}
                  onChange={(event) => updateFilter({ dateTo: event.target.value || null })}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-min-rating">Rating mín.</label>
                <input
                  id="catalog-min-rating"
                  type="number"
                  min={100}
                  max={4000}
                  placeholder="Ex.: 1500"
                  value={minRatingInput}
                  onChange={(event) => setMinRatingInput(event.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-max-rating">Rating máx.</label>
                <input
                  id="catalog-max-rating"
                  type="number"
                  min={100}
                  max={4000}
                  placeholder="Ex.: 2200"
                  value={maxRatingInput}
                  onChange={(event) => setMaxRatingInput(event.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-opening">Abertura / ECO</label>
                <input
                  id="catalog-opening"
                  type="text"
                  placeholder="Ex.: B90 ou Najdorf"
                  value={openingInput}
                  onChange={(event) => setOpeningInput(event.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-opponent">Adversário</label>
                <input
                  id="catalog-opponent"
                  type="text"
                  placeholder="Nome do oponente"
                  value={opponentInput}
                  onChange={(event) => setOpponentInput(event.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="catalog-analysis">Status de análise</label>
                <select
                  id="catalog-analysis"
                  value={filter.analysisStatus ?? ''}
                  onChange={(event) => updateFilter({ analysisStatus: (event.target.value as AnalysisStatusFilter) || null })}
                >
                  <option value="">Todos</option>
                  <option value="pending">Pendente</option>
                  <option value="analyzed">Analisada</option>
                </select>
              </div>
            </div>
          </details>
        </form>

        {openError && <p className="panel-body error" role="alert">{openError}</p>}
        {onAnalyzeBatch && page && page.games.length > 0 && (
          <div className="panel-body row between wrap catalog-batch-bar">
            <span className="muted">
              {selectedIds.length > 0
                ? `${selectedIds.length} ${selectedIds.length === 1 ? 'partida selecionada' : 'partidas selecionadas'}`
                : 'Selecione partidas para análise em lote com Stockfish ou analise todas as pendentes.'}
            </span>
            <div className="row wrap">
              {selectedIds.length > 0 && (
                <>
                  <button
                    type="button"
                    className="control accent compact"
                    onClick={() => {
                      onAnalyzeBatch(selectedIds)
                      setSelectedIds([])
                    }}
                  >
                    <Play size={14} /> Analisar selecionadas ({selectedIds.length})
                  </button>
                  <button type="button" className="control subtle compact" onClick={() => setSelectedIds([])}>
                    Limpar seleção
                  </button>
                </>
              )}
              <button type="button" className="control compact" onClick={() => onAnalyzeBatch('unanalyzed')}>
                <Activity size={14} /> Analisar não avaliadas
              </button>
            </div>
          </div>
        )}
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
                  {onAnalyzeBatch && (
                    <th scope="col" className="catalog-check-col">
                      <input
                        type="checkbox"
                        aria-label="Selecionar todas da página"
                        checked={page.games.length > 0 && page.games.every((g) => selectedIds.includes(g.id))}
                        onChange={(event) => {
                          const pageIds = page.games.map((g) => g.id)
                          if (event.target.checked) {
                            setSelectedIds((prev) => Array.from(new Set([...prev, ...pageIds])))
                          } else {
                            setSelectedIds((prev) => prev.filter((id) => !pageIds.includes(id)))
                          }
                        }}
                      />
                    </th>
                  )}
                  <th scope="col">Brancas</th>
                  <th scope="col">Pretas</th>
                  <th scope="col">Abertura, ritmo e evento</th>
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
                  const tc = formatTimeControl(game.timeControlNormalized || game.timeControlRaw || game.timeControl)
                  const modalityLabel = game.normalizedModality && game.normalizedModality !== 'Unknown'
                    ? formatModality(game.normalizedModality)
                    : formatModality(game.modality)
                  const tempoInfo = [modalityLabel, tc, game.termination].filter(Boolean).join(' · ')
                  return (
                    <tr key={game.id}>
                      {onAnalyzeBatch && (
                        <td className="catalog-check-col">
                          <input
                            type="checkbox"
                            aria-label={`Selecionar ${game.white || 'Brancas'} × ${game.black || 'Pretas'}`}
                            checked={selectedIds.includes(game.id)}
                            onChange={(event) => {
                              setSelectedIds((prev) => event.target.checked
                                ? [...prev, game.id]
                                : prev.filter((id) => id !== game.id))
                            }}
                          />
                        </td>
                      )}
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
                          <span>{game.openingName || game.event || '—'}</span>
                          {game.hasClocks && (
                            <span className="clock-pill" title="Contém relógios por lance ([%clk])">
                              <Clock size={12} />
                            </span>
                          )}
                        </div>
                        {tempoInfo && (
                          <span className="catalog-sub" title={formatModalityTooltip(game)}>
                            {tempoInfo}
                          </span>
                        )}
                      </td>
                      <td className="catalog-number">{game.playedOn || '—'}</td>
                      <td className="catalog-number" title={outcomes[game.result]}>
                        <span className="result-pill">{formatResultBadge(game.result)}</span>
                      </td>
                      <td>
                        <div className="source-pills">
                          {game.ownership && (
                            <span className={`source-pill ownership-${game.ownership}`}>
                              {formatOwnership(game.ownership, game.playerColor)}
                            </span>
                          )}
                          {game.analysisStatus === 'analyzed' && (
                            <span className="source-pill status-analyzed-pill">Analisada</span>
                          )}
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
                          {onReview && (
                            <button
                              type="button"
                              className="control subtle compact"
                              disabled={opening !== null || deleting !== null}
                              onClick={() => onReview(game.id)}
                              title="Abrir revisão e análise lance a lance desta partida"
                            >
                              <Activity size={14} /> {game.analysisStatus === 'analyzed' ? 'Revisar' : 'Analisar'}
                            </button>
                          )}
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
        {page && (cursors.length > 1 || nextCursor !== null) && (
          <footer className="catalog-pagination">
            <button type="button" className="control" disabled={cursors.length <= 1} onClick={() => { setConfirmDelete(null); setCursors((value) => value.slice(0, -1)) }}>
              <ChevronLeft size={16} /> Anterior
            </button>
            <span>Página {cursors.length}</span>
            <button type="button" className="control" disabled={nextCursor === null} onClick={() => { setConfirmDelete(null); setCursors((value) => [...value, nextCursor]) }}>
              Próxima <ChevronRight size={16} />
            </button>
          </footer>
        )}
      </section>
    </div>
  )
}
