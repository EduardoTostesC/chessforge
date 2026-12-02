import { useCallback, useEffect, useState } from 'react'
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  Database,
  Download,
  FileText,
  FolderOpen,
  Play,
  Plus,
  RefreshCw,
  Scale,
  Search,
  ShieldCheck,
  Swords,
  Trash2,
  Trophy,
  Users,
} from 'lucide-react'
import {
  describeError,
  desktop,
  desktopAvailable,
  exportTextDocument,
  initialPlatformCapabilities,
  type ConfiguredEngine,
  type EngineComparisonReport,
  type ExportReportRequest,
  type GeneratedReport,
  type OpponentPrepReport,
  type OpponentProfile,
  type PlatformCapabilities,
  type ProIndexStatus,
  type ProSearchResult,
  type SparringMoveResponse,
  type SyzygyInventory,
  type SyzygyProbeResult,
  type SyzygyWdl,
  type TournamentDetail,
  type TournamentSummary,
} from '../infrastructure/desktop'
import { catalogGame } from '../domain/catalog'

type ProTab = 'prodb' | 'tournaments' | 'opponents' | 'engines' | 'syzygy' | 'reports'

function formatWdlLabel(wdl: SyzygyWdl): string {
  switch (wdl) {
    case 'win':
      return 'Vitória (WDL)'
    case 'cursed_win':
      return 'Vitória amaldiçoada (Empate pelos 50 lances)'
    case 'draw':
      return 'Empate teórico'
    case 'blessed_loss':
      return 'Derrota abençoada (Salva pelos 50 lances)'
    case 'loss':
      return 'Derrota (WDL)'
    default:
      return 'Não disponível localmente'
  }
}

function formatScore(score: { kind: 'cp' | 'mate'; value: number } | null): string {
  if (!score) return '—'
  if (score.kind === 'mate') return score.value > 0 ? `#${score.value}` : `#${score.value}`
  return `${score.value >= 0 ? '+' : ''}${(score.value / 100).toFixed(2)}`
}

export function CompetitivePrepView({
  currentFen,
  platformCaps = initialPlatformCapabilities,
  initialTab = 'prodb',
  onOpenGame,
}: {
  currentFen: string
  platformCaps?: PlatformCapabilities
  initialTab?: ProTab
  onOpenGame?: (gameId: number, targetPly?: number) => void
}) {
  const [tab, setTab] = useState<ProTab>(initialTab)
  useEffect(() => {
    setTab(initialTab)
  }, [initialTab])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)

  // 1. Banco Profissional
  const [indexStatus, setIndexStatus] = useState<ProIndexStatus | null>(null)
  const [exactFen, setExactFen] = useState('')
  const [pawnFen, setPawnFen] = useState('')
  const [moveSeq, setMoveSeq] = useState('')
  const [moveSeqMode, setMoveSeqMode] = useState<'prefix' | 'subsequence'>('prefix')
  const [openingQuery, setOpeningQuery] = useState('')
  const [textQuery, setTextQuery] = useState('')
  const [playerQuery, setPlayerQuery] = useState('')
  const [playerColor, setPlayerColor] = useState<'any' | 'white' | 'black'>('any')
  const [modality, setModality] = useState('all')
  const [ownership, setOwnership] = useState<'all' | 'personal' | 'opponent' | 'reference'>('all')
  const [minRating, setMinRating] = useState('')
  const [searchResult, setSearchResult] = useState<ProSearchResult | null>(null)

  // 2. Torneios
  const [tournaments, setTournaments] = useState<TournamentSummary[]>([])
  const [selectedTournament, setSelectedTournament] = useState<TournamentDetail | null>(null)
  const [tName, setTName] = useState('')
  const [tDate, setTDate] = useState('2027-01-15')
  const [tModality, setTModality] = useState('Classical')
  const [tRounds, setTRounds] = useState(7)
  const [tDailyMins, setTDailyMins] = useState(60)
  const [tObjectives, setTObjectives] = useState('')

  // 3. Adversários
  const [opponents, setOpponents] = useState<OpponentProfile[]>([])
  const [oppName, setOppName] = useState('')
  const [oppPlatform, setOppPlatform] = useState<'manual' | 'chesscom' | 'lichess'>('lichess')
  const [oppUsername, setOppUsername] = useState('')
  const [oppPgnText, setOppPgnText] = useState('')
  const [selectedOpponentId, setSelectedOpponentId] = useState<number | null>(null)
  const [oppModality, setOppModality] = useState('all')
  const [oppReport, setOppReport] = useState<OpponentPrepReport | null>(null)

  // 4. Multi-Engine UCI
  const [engines, setEngines] = useState<ConfiguredEngine[]>([])
  const [engName, setEngName] = useState('')
  const [engPath, setEngPath] = useState('')
  const [engProfile, setEngProfile] = useState<'leve' | 'equilibrado' | 'profundo'>('equilibrado')
  const [engThreads, setEngThreads] = useState(2)
  const [engHash, setEngHash] = useState(64)
  const [engLimitStrength, setEngLimitStrength] = useState(false)
  const [engElo, setEngElo] = useState(1800)
  const [engSkill, setEngSkill] = useState(10)
  const [compareFen, setCompareFen] = useState(currentFen)
  const [compareReport, setCompareReport] = useState<EngineComparisonReport | null>(null)
  const [sparringResp, setSparringResp] = useState<SparringMoveResponse | null>(null)

  // 5. Syzygy
  const [syzInventory, setSyzInventory] = useState<SyzygyInventory | null>(null)
  const [syzProbeLimit, setSyzProbeLimit] = useState(5)
  const [syzFiftyRule, setSyzFiftyRule] = useState(true)
  const [syzFen, setSyzFen] = useState('8/8/8/8/8/5k2/2Q5/2K5 w - - 0 1')
  const [syzResult, setSyzResult] = useState<SyzygyProbeResult | null>(null)

  // 6. Relatórios
  const [reportKind, setReportKind] = useState<ExportReportRequest['reportKind']>('competitive_performance')
  const [reportFormat, setReportFormat] = useState<'markdown' | 'html' | 'json'>('markdown')
  const [generatedReport, setGeneratedReport] = useState<GeneratedReport | null>(null)

  const refreshAll = useCallback(async () => {
    if (!desktopAvailable) return
    try {
      const [idx, tourns, opps, engs, syz] = await Promise.all([
        desktop.getProIndexStatus(),
        desktop.listTournaments(),
        desktop.listOpponents(),
        desktop.listConfiguredEngines(),
        desktop.inspectSyzygyInventory(),
      ])
      setIndexStatus(idx)
      setTournaments(tourns)
      setOpponents(opps)
      setEngines(engs)
      setSyzInventory(syz)
      setSyzProbeLimit(syz.settings.probeLimit)
      setSyzFiftyRule(syz.settings.fiftyMoveRule)
      if (tourns.length > 0 && !selectedTournament) {
        const det = await desktop.getTournamentDetail(tourns[0]!.id)
        setSelectedTournament(det)
      }
      if (opps.length > 0 && selectedOpponentId == null) {
        setSelectedOpponentId(opps[0]!.id)
      }
    } catch (err) {
      setError(describeError(err))
    }
  }, [selectedOpponentId, selectedTournament])

  useEffect(() => {
    void refreshAll()
  }, [refreshAll])

  async function runIndexBatch() {
    setError(null)
    setNotice(null)
    setBusy(true)
    try {
      const rep = await desktop.indexProDatabase(1000)
      const st = await desktop.getProIndexStatus()
      setIndexStatus(st)
      setNotice(
        `Indexação incremental concluída em ${rep.elapsedMs} ms: ${rep.newlyIndexedGames} partida(s) e ${rep.newlyIndexedPositions} posição(ões) indexadas (restantes: ${rep.remainingGames}).`,
      )
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function runProSearch(cursorGameId: number | null = null) {
    setError(null)
    setBusy(true)
    try {
      const res = await desktop.searchProDatabase({
        exactFen: exactFen.trim() || null,
        pawnStructureFen: pawnFen.trim() || null,
        moveSequence: moveSeq.trim() || null,
        moveSequenceMode: moveSeqMode,
        openingQuery: openingQuery.trim() || null,
        textQuery: textQuery.trim() || null,
        player: playerQuery.trim() || null,
        playerColor,
        modality: modality === 'all' ? null : modality,
        ownership,
        minRating: minRating.trim() ? Number(minRating) : null,
        limit: 30,
        cursorGameId,
      })
      setSearchResult(res)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleCreateTournament() {
    if (!tName.trim()) {
      setError('Informe o nome do torneio.')
      return
    }
    setError(null)
    setBusy(true)
    try {
      const detail = await desktop.saveTournament({
        name: tName.trim(),
        startDate: tDate,
        modality: tModality,
        roundsCount: tRounds,
        dailyTrainingMinutes: tDailyMins,
        objectives: tObjectives.trim(),
      })
      setSelectedTournament(detail)
      setTName('')
      setTObjectives('')
      setTournaments(await desktop.listTournaments())
      setNotice(`Torneio "${detail.tournament.name}" salvo com plano pré-torneio gerado por evidências.`)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleTogglePrepItem(id: number, completed: boolean) {
    setError(null)
    try {
      const detail = await desktop.updateTournamentPrepItem({ id, completed })
      setSelectedTournament(detail)
      setTournaments(await desktop.listTournaments())
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleCreateOpponent() {
    if (!oppName.trim()) {
      setError('Informe o nome do adversário.')
      return
    }
    setError(null)
    setBusy(true)
    try {
      const saved = await desktop.saveOpponent({
        displayName: oppName.trim(),
        platform: oppPlatform,
        username: oppUsername.trim(),
      })
      setOppName('')
      setOppUsername('')
      setOpponents(await desktop.listOpponents())
      setSelectedOpponentId(saved.id)
      setNotice(`Perfil isolado de adversário "${saved.displayName}" cadastrado.`)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleImportOpponentPgn() {
    if (!selectedOpponentId || !oppPgnText.trim()) {
      setError('Selecione um adversário e cole um ou mais PGNs públicos para importar.')
      return
    }
    setError(null)
    setBusy(true)
    try {
      const blocks = oppPgnText
        .split(/\r?\n\r?\n(?=\[Event\s)/)
        .map((b) => b.trim())
        .filter(Boolean)
      const parsedGames = blocks
        .map((block) => {
          try {
            return catalogGame(block, { ownership: 'opponent' })
          } catch {
            return null
          }
        })
        .filter((g): g is NonNullable<typeof g> => g !== null)
      if (!parsedGames.length) {
        setError('Nenhum PGN válido foi encontrado no texto colado.')
        return
      }
      const rep = await desktop.importOpponentGames(selectedOpponentId, parsedGames)
      setOppPgnText('')
      setOpponents(await desktop.listOpponents())
      const prep = await desktop.generateOpponentPrepReport(
        selectedOpponentId,
        oppModality === 'all' ? null : oppModality,
      )
      setOppReport(prep)
      setNotice(
        `${rep.gamesImportedAsOpponent} partida(s) importada(s) e ${rep.gamesLinked} vinculada(s) como adversário (100% separadas das estatísticas pessoais).`,
      )
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleLoadOpponentReport(oid: number) {
    setError(null)
    setBusy(true)
    try {
      setSelectedOpponentId(oid)
      const rep = await desktop.generateOpponentPrepReport(oid, oppModality === 'all' ? null : oppModality)
      setOppReport(rep)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleAddEngine() {
    if (!engName.trim() || !engPath.trim()) {
      setError('Informe o nome e o executável da engine UCI.')
      return
    }
    setError(null)
    setBusy(true)
    try {
      await desktop.saveConfiguredEngine({
        name: engName.trim(),
        executablePath: engPath.trim(),
        resourceProfile: engProfile,
        threads: engThreads,
        hashMb: engHash,
        limitStrength: engLimitStrength,
        uciElo: engLimitStrength ? engElo : null,
        skillLevel: engSkill,
        isPrimary: engines.length === 0,
      })
      setEngName('')
      setEngPath('')
      setEngines(await desktop.listConfiguredEngines())
      setNotice('Engine UCI adicionada com sucesso.')
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleCompareEngines() {
    setError(null)
    setBusy(true)
    try {
      const rep = await desktop.compareEnginesOnPosition({
        fen: compareFen.trim(),
        engineIds: engines.map((e) => e.id),
        depth: 12,
        timeMs: 1200,
        multiPv: 2,
      })
      setCompareReport(rep)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleSparringMove() {
    setError(null)
    setBusy(true)
    try {
      const resp = await desktop.playSparringMove({
        engineId: engines[0]?.id ?? null,
        fen: compareFen.trim(),
        limitStrength: true,
        uciElo: engElo,
        skillLevel: engSkill,
        timeMs: 700,
      })
      setSparringResp(resp)
      setCompareFen(resp.nextFen)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleAddSyzygyDir() {
    setError(null)
    try {
      const chosen = await desktop.chooseSyzygyDirectory()
      if (!chosen || Array.isArray(chosen)) return
      const currentPaths = syzInventory?.settings.paths ?? []
      if (currentPaths.includes(chosen)) return
      const inv = await desktop.saveSyzygySettings({
        paths: [...currentPaths, chosen],
        probeLimit: syzProbeLimit,
        fiftyMoveRule: syzFiftyRule,
      })
      setSyzInventory(inv)
      setNotice(`Pasta Syzygy adicionada (${inv.validWdlFiles} arquivos WDL válidos detectados).`)
    } catch (err) {
      setError(describeError(err))
    }
  }

  async function handleProbeSyzygy() {
    setError(null)
    setBusy(true)
    try {
      const res = await desktop.probeSyzygyPosition(syzFen.trim(), syzFiftyRule)
      setSyzResult(res)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  async function handleGenerateReport(exportToFile: boolean) {
    setError(null)
    setNotice(null)
    setBusy(true)
    try {
      const req: ExportReportRequest = {
        reportKind,
        format: reportFormat,
        modality: modality === 'all' ? null : modality,
        tournamentId: reportKind === 'tournament_prep' ? selectedTournament?.tournament.id ?? null : null,
        opponentId: reportKind === 'opponent_prep' ? selectedOpponentId : null,
      }
      if (exportToFile) {
        const preview = await desktop.generateCompetitiveReport(req)
        setGeneratedReport(preview)
        if (platformCaps.isMobile) {
          await exportTextDocument(preview.suggestedFilename, preview.content, preview.mimeType)
          setNotice(`Relatório pronto para compartilhamento (${preview.suggestedFilename}).`)
        } else {
          const ext = reportFormat === 'html' ? 'html' : reportFormat === 'json' ? 'json' : 'md'
          const path = await desktop.chooseReportSavePath(preview.suggestedFilename, ext)
          if (path) {
            await desktop.saveCompetitiveReportToFile(req, path)
            setNotice(`Relatório exportado para ${path}.`)
          }
        }
      } else {
        const rep = await desktop.generateCompetitiveReport(req)
        setGeneratedReport(rep)
      }
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="proprep-shell">
      <div className="backup-alert backup-alert-ok" role="note">
        <ShieldCheck size={16} />
        <span>
          <strong>Uso exclusivo para estudo offline e preparação prévia:</strong> estes módulos não oferecem
          sugestões durante partidas competitivas em andamento e mantêm o núcleo 100% local-first.
        </span>
      </div>

      <div className="proprep-tabs" role="tablist" aria-label="Módulos de Preparação Pro">
        {[
          { key: 'prodb', label: 'Banco Profissional', Icon: Database },
          { key: 'tournaments', label: 'Torneios', Icon: Trophy },
          { key: 'opponents', label: 'Adversários', Icon: Users },
          { key: 'engines', label: 'Engines UCI', Icon: Cpu },
          { key: 'syzygy', label: 'Syzygy', Icon: Scale },
          { key: 'reports', label: 'Relatórios', Icon: FileText },
        ].map(({ key, label, Icon }) => (
          <button
            key={key}
            type="button"
            role="tab"
            aria-selected={tab === key}
            className={tab === key ? 'control accent' : 'control'}
            onClick={() => {
              setTab(key as ProTab)
              setError(null)
            }}
          >
            <Icon size={16} /> {label}
          </button>
        ))}
      </div>

      {error && (
        <div className="backup-alert backup-alert-error" role="alert">
          <AlertTriangle size={16} />
          <span>{error}</span>
        </div>
      )}
      {notice && (
        <div className="backup-alert backup-alert-ok" role="status">
          <CheckCircle2 size={16} />
          <span>{notice}</span>
        </div>
      )}

      {/* TAB 1: BANCO PROFISSIONAL */}
      {tab === 'prodb' && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol">
                <Database size={18} />
              </span>
              <div>
                <h2>Banco Profissional (Posição Exata, Peões, Sequências e SQLite FTS5)</h2>
                <p>
                  {indexStatus
                    ? `${indexStatus.indexedGames}/${indexStatus.totalGames} partidas indexadas · ${indexStatus.totalPositionsIndexed} posições · FTS5 ${indexStatus.fts5Enabled ? 'ativo' : 'fallback'}`
                    : 'Indexação incremental com chaves posicionais e verificação exata contra colisões'}
                </p>
              </div>
            </div>
            <button
              type="button"
              className="control accent"
              disabled={!desktopAvailable || busy}
              onClick={() => void runIndexBatch()}
            >
              <RefreshCw size={15} /> Indexar incrementalmente
            </button>
          </header>
          <div className="panel-body settings-body">
            <div className="proprep-form-grid">
              <div className="catalog-field">
                <label htmlFor="pro-exact-fen">Posição exata (FEN)</label>
                <input
                  id="pro-exact-fen"
                  placeholder="Cole uma FEN ou use o tabuleiro atual"
                  value={exactFen}
                  onChange={(e) => setExactFen(e.target.value)}
                />
                <button
                  type="button"
                  className="control"
                  style={{ marginTop: 4 }}
                  onClick={() => setExactFen(currentFen)}
                >
                  Usar FEN do tabuleiro atual
                </button>
              </div>
              <div className="catalog-field">
                <label htmlFor="pro-pawn-fen">Estrutura de peões (FEN)</label>
                <input
                  id="pro-pawn-fen"
                  placeholder="Busca partidas com os mesmos peões"
                  value={pawnFen}
                  onChange={(e) => setPawnFen(e.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="pro-move-seq">Sequência de lances (SAN ou UCI)</label>
                <input
                  id="pro-move-seq"
                  placeholder="Ex.: 1. e4 c5 2. Nf3 d6"
                  value={moveSeq}
                  onChange={(e) => setMoveSeq(e.target.value)}
                />
                <select
                  aria-label="Modo da sequência de lances"
                  value={moveSeqMode}
                  onChange={(e) => setMoveSeqMode(e.target.value as 'prefix' | 'subsequence')}
                >
                  <option value="prefix">Desde o início (prefixo)</option>
                  <option value="subsequence">Qualquer trecho (subsequência)</option>
                </select>
              </div>
              <div className="catalog-field">
                <label htmlFor="pro-fts">Busca textual indexada (SQLite FTS5)</label>
                <input
                  id="pro-fts"
                  placeholder="Evento, jogador, local, abertura…"
                  value={textQuery}
                  onChange={(e) => setTextQuery(e.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="pro-opening">Abertura / ECO</label>
                <input
                  id="pro-opening"
                  placeholder="Ex.: B90 ou Sicilian Najdorf"
                  value={openingQuery}
                  onChange={(e) => setOpeningQuery(e.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="pro-player">Jogador e cor</label>
                <div className="row wrap">
                  <input
                    id="pro-player"
                    placeholder="Nome do jogador"
                    value={playerQuery}
                    onChange={(e) => setPlayerQuery(e.target.value)}
                  />
                  <select
                    aria-label="Cor do jogador"
                    value={playerColor}
                    onChange={(e) => setPlayerColor(e.target.value as 'any' | 'white' | 'black')}
                  >
                    <option value="any">Qualquer cor</option>
                    <option value="white">Brancas</option>
                    <option value="black">Pretas</option>
                  </select>
                </div>
              </div>
              <div className="catalog-field">
                <label htmlFor="pro-modality">Modalidade / Propriedade / Rating mín.</label>
                <div className="row wrap">
                  <select id="pro-modality" value={modality} onChange={(e) => setModality(e.target.value)}>
                    <option value="all">Todas modalidades</option>
                    <option value="Classical">Clássicas</option>
                    <option value="Rapid">Rápidas</option>
                    <option value="Blitz">Blitz</option>
                    <option value="Bullet">Bullet</option>
                  </select>
                  <select
                    aria-label="Propriedade da partida"
                    value={ownership}
                    onChange={(e) =>
                      setOwnership(e.target.value as 'all' | 'personal' | 'opponent' | 'reference')
                    }
                  >
                    <option value="all">Todas origens</option>
                    <option value="personal">Pessoais</option>
                    <option value="opponent">Adversários</option>
                    <option value="reference">Referência</option>
                  </select>
                  <input
                    type="number"
                    placeholder="Rating mín."
                    value={minRating}
                    onChange={(e) => setMinRating(e.target.value)}
                    style={{ width: 110 }}
                  />
                </div>
              </div>
            </div>

            <div className="row wrap">
              <button
                type="button"
                className="control accent"
                disabled={!desktopAvailable || busy}
                onClick={() => void runProSearch(null)}
              >
                <Search size={15} /> Executar busca profissional
              </button>
              {searchResult && (
                <span className="muted" data-testid="prodb-search-meta">
                  {searchResult.totalMatches} partida(s) em {searchResult.elapsedMs} ms
                  {searchResult.usedFts5 ? ' · FTS5' : ''}
                  {searchResult.usedPositionHash ? ' · Hash Posicional (colisão verificada)' : ''}
                  {searchResult.usedPawnHash ? ' · Estrutura de Peões (colisão verificada)' : ''}
                </span>
              )}
            </div>

            {searchResult && (
              <div className="proprep-results" data-testid="prodb-results">
                {searchResult.items.map((hit) => (
                  <div key={hit.gameId} className="backup-summary-box">
                    <div className="row wrap" style={{ justifyContent: 'space-between' }}>
                      <strong>
                        {hit.white} ({hit.whiteElo ?? '?'}) vs {hit.black} ({hit.blackElo ?? '?'}) · {hit.result}
                      </strong>
                      {onOpenGame && (
                        <button
                          type="button"
                          className="control"
                          onClick={() => onOpenGame(hit.gameId, hit.matchedPly ?? undefined)}
                        >
                          Abrir {hit.matchedPly != null ? `(lance ${Math.ceil(hit.matchedPly / 2)})` : ''}
                        </button>
                      )}
                    </div>
                    <span className="muted" style={{ fontSize: '0.82rem' }}>
                      {hit.playedOn} · {hit.modality} · {hit.eco || '—'} {hit.openingName} · origem: {hit.ownership}
                    </span>
                  </div>
                ))}
                {searchResult.hasMore && searchResult.nextCursor != null && (
                  <button
                    type="button"
                    className="control"
                    disabled={busy}
                    onClick={() => void runProSearch(searchResult.nextCursor)}
                  >
                    Próxima página (cursor #{searchResult.nextCursor})
                  </button>
                )}
              </div>
            )}
          </div>
        </section>
      )}

      {/* TAB 2: TORNEIOS */}
      {tab === 'tournaments' && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol">
                <Trophy size={18} />
              </span>
              <div>
                <h2>Preparação para Torneios</h2>
                <p>Planos pré-torneio baseados em evidências reais e revisão pós-rodada</p>
              </div>
            </div>
          </header>
          <div className="panel-body settings-body">
            <div className="proprep-form-grid">
              <div className="catalog-field">
                <label htmlFor="t-name">Nome do torneio</label>
                <input
                  id="t-name"
                  placeholder="Ex.: Aberto Estadual Clássico"
                  value={tName}
                  onChange={(e) => setTName(e.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="t-date">Data de início</label>
                <input id="t-date" type="date" value={tDate} onChange={(e) => setTDate(e.target.value)} />
              </div>
              <div className="catalog-field">
                <label htmlFor="t-modality">Modalidade / Rodadas / Min. diários</label>
                <div className="row wrap">
                  <select id="t-modality" value={tModality} onChange={(e) => setTModality(e.target.value)}>
                    <option value="Classical">Clássico</option>
                    <option value="Rapid">Rápido</option>
                    <option value="Blitz">Blitz</option>
                  </select>
                  <input
                    type="number"
                    min={1}
                    max={30}
                    aria-label="Número de rodadas"
                    value={tRounds}
                    onChange={(e) => setTRounds(Number(e.target.value))}
                    style={{ width: 85 }}
                  />
                  <input
                    type="number"
                    min={10}
                    max={480}
                    aria-label="Minutos diários de treino"
                    value={tDailyMins}
                    onChange={(e) => setTDailyMins(Number(e.target.value))}
                    style={{ width: 95 }}
                  />
                </div>
              </div>
              <div className="catalog-field">
                <label htmlFor="t-obj">Objetivos competitivos</label>
                <input
                  id="t-obj"
                  placeholder="Ex.: Sólido de pretas, zero apuro antes do lance 35"
                  value={tObjectives}
                  onChange={(e) => setTObjectives(e.target.value)}
                />
              </div>
            </div>

            <div className="row wrap">
              <button
                type="button"
                className="control accent"
                disabled={!desktopAvailable || busy}
                onClick={() => void handleCreateTournament()}
              >
                <Plus size={15} /> Cadastrar torneio e gerar plano pré-torneio
              </button>
            </div>

            {tournaments.length > 0 && (
              <div className="row wrap">
                {tournaments.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={selectedTournament?.tournament.id === t.id ? 'control accent' : 'control'}
                    onClick={async () => setSelectedTournament(await desktop.getTournamentDetail(t.id))}
                  >
                    {t.name} ({t.prepCompletionPct}%)
                  </button>
                ))}
              </div>
            )}

            {selectedTournament && (
              <div className="backup-summary-box" data-testid="tournament-detail">
                <div className="row wrap" style={{ justifyContent: 'space-between' }}>
                  <h3>
                    {selectedTournament.tournament.name} · {selectedTournament.tournament.modality} · Início:{' '}
                    {selectedTournament.tournament.startDate}
                  </h3>
                  <span className="pill pill-ok">
                    Progresso: {selectedTournament.tournament.prepCompletedItems}/
                    {selectedTournament.tournament.prepTotalItems} ({selectedTournament.tournament.prepCompletionPct}%)
                  </span>
                </div>
                <p className="muted">{selectedTournament.studyOnlyDisclaimer}</p>
                <h4>Blocos do Plano Pré-Torneio</h4>
                {selectedTournament.prepItems.map((item) => (
                  <label key={item.id} className="backup-mode-option">
                    <input
                      type="checkbox"
                      checked={item.completed}
                      onChange={(e) => void handleTogglePrepItem(item.id, e.target.checked)}
                    />
                    <span>
                      <strong>{item.title}</strong> ({item.targetMinutes} min) — {item.evidenceNote}
                    </span>
                  </label>
                ))}
                <h4>Rodadas e Revisão Pós-Rodada ({selectedTournament.rounds.length})</h4>
                <div className="backup-metrics-grid">
                  {selectedTournament.rounds.map((r) => (
                    <div key={r.id}>
                      <strong>
                        Rodada {r.roundNumber} ({r.playerColor === 'white' ? 'Brancas' : 'Pretas'})
                      </strong>
                      <span>
                        {r.opponentName || 'Adversário a definir'} · Resultado: {r.result} · Revisada:{' '}
                        {r.reviewed ? 'Sim' : 'Pendente'}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </section>
      )}

      {/* TAB 3: ADVERSÁRIOS */}
      {tab === 'opponents' && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol">
                <Users size={18} />
              </span>
              <div>
                <h2>Preparação contra Adversários (Isolada das Estatísticas Pessoais)</h2>
                <p>Repertório por cor, modalidade, desvios recorrentes e padrões com tamanho da amostra</p>
              </div>
            </div>
          </header>
          <div className="panel-body settings-body">
            <div className="proprep-form-grid">
              <div className="catalog-field">
                <label htmlFor="opp-name">Nome do adversário</label>
                <input
                  id="opp-name"
                  placeholder="Ex.: GM Rival Exemplo"
                  value={oppName}
                  onChange={(e) => setOppName(e.target.value)}
                />
              </div>
              <div className="catalog-field">
                <label htmlFor="opp-user">Plataforma e usuário público</label>
                <div className="row wrap">
                  <select
                    aria-label="Plataforma do adversário"
                    value={oppPlatform}
                    onChange={(e) => setOppPlatform(e.target.value as 'manual' | 'chesscom' | 'lichess')}
                  >
                    <option value="lichess">Lichess</option>
                    <option value="chesscom">Chess.com</option>
                    <option value="manual">PGN Local</option>
                  </select>
                  <input
                    id="opp-user"
                    placeholder="username público"
                    value={oppUsername}
                    onChange={(e) => setOppUsername(e.target.value)}
                  />
                </div>
              </div>
            </div>
            <div className="row wrap">
              <button
                type="button"
                className="control accent"
                disabled={!desktopAvailable || busy}
                onClick={() => void handleCreateOpponent()}
              >
                <Plus size={15} /> Cadastrar adversário
              </button>
              {opponents.map((o) => (
                <button
                  key={o.id}
                  type="button"
                  className={selectedOpponentId === o.id ? 'control accent' : 'control'}
                  onClick={() => void handleLoadOpponentReport(o.id)}
                >
                  {o.displayName} ({o.linkedGamesCount})
                </button>
              ))}
            </div>

            {selectedOpponentId && (
              <div className="backup-card">
                <label htmlFor="opp-pgn">
                  Importar PGNs públicos deste adversário (salvos estritamente como <code>opponent</code>)
                </label>
                <textarea
                  id="opp-pgn"
                  rows={4}
                  placeholder="Cole um ou mais PGNs públicos do adversário…"
                  value={oppPgnText}
                  onChange={(e) => setOppPgnText(e.target.value)}
                />
                <div className="row wrap">
                  <button
                    type="button"
                    className="control accent"
                    disabled={busy}
                    onClick={() => void handleImportOpponentPgn()}
                  >
                    Importar como adversário e gerar relatório
                  </button>
                  <select
                    aria-label="Filtrar modalidade do adversário"
                    value={oppModality}
                    onChange={(e) => setOppModality(e.target.value)}
                  >
                    <option value="all">Todas modalidades</option>
                    <option value="Classical">Clássicas</option>
                    <option value="Rapid">Rápidas</option>
                    <option value="Blitz">Blitz</option>
                  </select>
                  <button
                    type="button"
                    className="control"
                    disabled={busy}
                    onClick={() => void handleLoadOpponentReport(selectedOpponentId)}
                  >
                    Atualizar relatório
                  </button>
                </div>
              </div>
            )}

            {oppReport && (
              <div className="backup-summary-box" data-testid="opponent-prep-report">
                <h3>
                  {oppReport.opponent.displayName} — Amostra: {oppReport.totalGames} partida(s) (
                  {oppReport.analyzedGames} analisadas)
                </h3>
                <p className="muted">{oppReport.uncertaintyDisclaimer}</p>
                {oppReport.sampleWarning && (
                  <div className="backup-alert backup-alert-error">{oppReport.sampleWarning}</div>
                )}
                <div className="backup-columns">
                  <div className="backup-card">
                    <h4>De Brancas ({oppReport.whiteGames} partidas · {oppReport.whiteScorePct}%)</h4>
                    {oppReport.whiteRepertoire.map((o, i) => (
                      <div key={i} style={{ fontSize: '0.84rem' }}>
                        <strong>
                          {o.eco} {o.openingName}
                        </strong>{' '}
                        — {o.games} ({o.sharePct}%) · Score {o.scorePct}% (IC95%: {o.scoreCiLow}%–{o.scoreCiHigh}%)
                      </div>
                    ))}
                  </div>
                  <div className="backup-card">
                    <h4>De Pretas ({oppReport.blackGames} partidas · {oppReport.blackScorePct}%)</h4>
                    {oppReport.blackRepertoire.map((o, i) => (
                      <div key={i} style={{ fontSize: '0.84rem' }}>
                        <strong>
                          {o.eco} {o.openingName}
                        </strong>{' '}
                        — {o.games} ({o.sharePct}%) · Score {o.scorePct}% (IC95%: {o.scoreCiLow}%–{o.scoreCiHigh}%)
                      </div>
                    ))}
                  </div>
                </div>
                {oppReport.observablePatterns.length > 0 && (
                  <div>
                    <h4>Padrões enxadrísticos observáveis</h4>
                    <ul className="backup-warnings">
                      {oppReport.observablePatterns.map((p, i) => (
                        <li key={i}>
                          <strong>{p.label}</strong> (n={p.sampleSize}): {p.summary}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            )}
          </div>
        </section>
      )}

      {/* TAB 4: ENGINES UCI */}
      {tab === 'engines' && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol">
                <Cpu size={18} />
              </span>
              <div>
                <h2>Múltiplas Engines UCI, Comparação e Sparring com Força Ajustável</h2>
                <p>Compare análises lado a lado ou treine posições contra motores limitados por UCI_Elo / Skill Level</p>
              </div>
            </div>
          </header>
          <div className="panel-body settings-body">
            {!platformCaps.isMobile && (
              <div className="backup-card">
                <h3>Adicionar engine UCI (Windows)</h3>
                <div className="proprep-form-grid">
                  <div className="catalog-field">
                    <label htmlFor="eng-name">Nome da engine</label>
                    <input
                      id="eng-name"
                      placeholder="Ex.: Stockfish 19 / Berserk / Ethereal"
                      value={engName}
                      onChange={(e) => setEngName(e.target.value)}
                    />
                  </div>
                  <div className="catalog-field">
                    <label htmlFor="eng-path">Executável (.exe)</label>
                    <div className="row wrap">
                      <input
                        id="eng-path"
                        placeholder="C:\Engines\engine.exe"
                        value={engPath}
                        onChange={(e) => setEngPath(e.target.value)}
                      />
                      <button
                        type="button"
                        className="control"
                        onClick={async () => {
                          const p = await desktop.chooseStockfish()
                          if (p && !Array.isArray(p)) setEngPath(p)
                        }}
                      >
                        <FolderOpen size={15} /> Procurar
                      </button>
                    </div>
                  </div>
                  <div className="catalog-field">
                    <label htmlFor="eng-profile">Perfil de recursos / Threads / Hash</label>
                    <div className="row wrap">
                      <select
                        id="eng-profile"
                        value={engProfile}
                        onChange={(e) => setEngProfile(e.target.value as 'leve' | 'equilibrado' | 'profundo')}
                      >
                        <option value="leve">Leve</option>
                        <option value="equilibrado">Equilibrado</option>
                        <option value="profundo">Profundo</option>
                      </select>
                      <input
                        type="number"
                        min={1}
                        max={16}
                        aria-label="Threads da engine"
                        value={engThreads}
                        onChange={(e) => setEngThreads(Number(e.target.value))}
                        style={{ width: 70 }}
                      />
                      <input
                        type="number"
                        min={16}
                        max={2048}
                        aria-label="Hash MB da engine"
                        value={engHash}
                        onChange={(e) => setEngHash(Number(e.target.value))}
                        style={{ width: 85 }}
                      />
                    </div>
                  </div>
                  <div className="catalog-field">
                    <label className="auto-analyze-toggle">
                      <input
                        type="checkbox"
                        checked={engLimitStrength}
                        onChange={(e) => setEngLimitStrength(e.target.checked)}
                      />
                      Limitar força (UCI_LimitStrength)
                    </label>
                    <div className="row wrap">
                      <input
                        type="number"
                        min={1000}
                        max={3200}
                        aria-label="UCI Elo"
                        value={engElo}
                        onChange={(e) => setEngElo(Number(e.target.value))}
                        style={{ width: 95 }}
                      />
                      <input
                        type="number"
                        min={0}
                        max={20}
                        aria-label="Skill Level"
                        value={engSkill}
                        onChange={(e) => setEngSkill(Number(e.target.value))}
                        style={{ width: 80 }}
                      />
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  className="control accent"
                  disabled={!desktopAvailable || busy}
                  onClick={() => void handleAddEngine()}
                >
                  <Plus size={15} /> Salvar engine UCI
                </button>
              </div>
            )}

            {engines.length > 0 && (
              <div className="backup-metrics-grid">
                {engines.map((e) => (
                  <div key={e.id}>
                    <strong>
                      {e.name} {e.isPrimary ? '★' : ''}
                    </strong>
                    <span>
                      {e.resourceProfile} · {e.threads}t / {e.hashMb}MB
                      {e.limitStrength && e.uciElo ? ` · Elo ${e.uciElo}` : ''}
                    </span>
                    <button
                      type="button"
                      className="control"
                      onClick={async () => {
                        await desktop.deleteConfiguredEngine(e.id)
                        setEngines(await desktop.listConfiguredEngines())
                      }}
                    >
                      <Trash2 size={13} /> Remover
                    </button>
                  </div>
                ))}
              </div>
            )}

            <div className="backup-card">
              <h3>Comparar engines ou praticar posição (Sparring)</h3>
              <input
                aria-label="FEN para comparação ou sparring"
                value={compareFen}
                onChange={(e) => setCompareFen(e.target.value)}
              />
              <div className="row wrap">
                <button
                  type="button"
                  className="control accent"
                  disabled={!desktopAvailable || busy || engines.length === 0}
                  onClick={() => void handleCompareEngines()}
                >
                  <Swords size={15} /> Comparar engines configuradas
                </button>
                <button
                  type="button"
                  className="control"
                  disabled={!desktopAvailable || busy}
                  onClick={() => void handleSparringMove()}
                >
                  <Play size={15} /> Lance de prática (Elo {engElo})
                </button>
              </div>

              {compareReport && (
                <div className="backup-summary-box" data-testid="engine-compare-report">
                  <p>
                    <strong>{compareReport.summary}</strong>
                  </p>
                  {compareReport.entries.map((entry) => (
                    <div key={entry.engineId} style={{ fontSize: '0.84rem' }}>
                      <strong>{entry.engineLabel}</strong> ({entry.resourceProfile}): lance{' '}
                      <code>{entry.bestMove ?? '—'}</code> · eval {formatScore(entry.score)} · prof. {entry.depth}
                      {entry.error ? ` · Erro: ${entry.error}` : ''}
                    </div>
                  ))}
                </div>
              )}

              {sparringResp && (
                <div className="backup-summary-box" data-testid="sparring-response">
                  <strong>
                    {sparringResp.engineName} respondeu: <code>{sparringResp.moveUci}</code>
                  </strong>
                  <span className="muted">
                    Elo aplicado: {sparringResp.appliedElo ?? 'Máximo'} · Skill: {sparringResp.appliedSkillLevel ?? '—'} ·{' '}
                    {sparringResp.studyOnlyNotice}
                  </span>
                </div>
              )}
            </div>
          </div>
        </section>
      )}

      {/* TAB 5: TABLEBASES SYZYGY */}
      {tab === 'syzygy' && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol">
                <Scale size={18} />
              </span>
              <div>
                <h2>Tablebases Syzygy Locais (WDL, DTZ, Mate e Regra dos 50 Lances)</h2>
                <p>Suporte a conjuntos compactos (3–5 peças) sem exigir download completo de 7 peças</p>
              </div>
            </div>
          </header>
          <div className="panel-body settings-body">
            {syzInventory && (
              <div className="backup-summary-box">
                <div className="backup-badges">
                  <span className="pill">WDL válidos: {syzInventory.validWdlFiles}</span>
                  <span className="pill">DTZ válidos: {syzInventory.validDtzFiles}</span>
                  <span className="pill">Máx. peças local: {syzInventory.maxPiecesInstalled || '—'}</span>
                  <span className="pill">Limite de consulta: {syzInventory.settings.probeLimit} peças</span>
                </div>
                <p className="muted" style={{ fontSize: '0.82rem' }}>
                  {syzInventory.licensingNote}
                </p>
                <div className="backup-metrics-grid">
                  {syzInventory.recommendedPacks.map((pack) => (
                    <div key={pack.id}>
                      <strong>{pack.label}</strong>
                      <span>
                        {pack.approxSize} — {pack.recommendedFor}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            <div className="row wrap">
              {!platformCaps.isMobile && (
                <button
                  type="button"
                  className="control"
                  disabled={!desktopAvailable || busy}
                  onClick={() => void handleAddSyzygyDir()}
                >
                  <FolderOpen size={15} /> Adicionar pasta Syzygy local
                </button>
              )}
              <label className="auto-analyze-toggle">
                <input
                  type="checkbox"
                  checked={syzFiftyRule}
                  onChange={(e) => setSyzFiftyRule(e.target.checked)}
                />
                Aplicar regra FIDE dos 50 lances (diferenciar Vitória amaldiçoada / Derrota abençoada)
              </label>
            </div>

            <div className="backup-card">
              <label htmlFor="syz-fen">Consultar posição de final (FEN com relógio de 50 lances)</label>
              <input id="syz-fen" value={syzFen} onChange={(e) => setSyzFen(e.target.value)} />
              <div className="row wrap">
                <button
                  type="button"
                  className="control accent"
                  disabled={!desktopAvailable || busy}
                  onClick={() => void handleProbeSyzygy()}
                >
                  <Search size={15} /> Consultar Syzygy / Oráculo de Finais
                </button>
                <button
                  type="button"
                  className="control"
                  onClick={() => setSyzFen(currentFen)}
                >
                  Usar posição do tabuleiro
                </button>
              </div>

              {syzResult && (
                <div className="backup-summary-box" data-testid="syzygy-probe-result">
                  <div className="backup-badges">
                    <span className="pill pill-ok">{formatWdlLabel(syzResult.wdl)}</span>
                    <span className="pill">Assinatura: {syzResult.materialSignature}</span>
                    <span className="pill">DTZ: {syzResult.dtz ?? '—'}</span>
                    <span className="pill">Mate: {syzResult.mateInMoves ?? '—'}</span>
                    <span className="pill">Relógio 50 lances: {syzResult.halfmoveClock}/100</span>
                    {syzResult.fiftyMoveRuleApplies && (
                      <span className="pill">Regra dos 50 lances ativa</span>
                    )}
                  </div>
                  <p className="muted">{syzResult.explanation}</p>
                  {syzResult.bestMoves.length > 0 && (
                    <ul className="backup-warnings">
                      {syzResult.bestMoves.map((m) => (
                        <li key={m.moveUci}>
                          <code>{m.moveUci}</code> — {m.note}
                          {m.zeroesFiftyMoveClock ? ' (zera relógio de 50 lances)' : ''}
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              )}
            </div>
          </div>
        </section>
      )}

      {/* TAB 6: RELATÓRIOS EXPORTÁVEIS */}
      {tab === 'reports' && (
        <section className="panel">
          <header className="panel-heading">
            <div className="panel-title">
              <span className="panel-symbol">
                <FileText size={18} />
              </span>
              <div>
                <h2>Relatórios Competitivos Exportáveis</h2>
                <p>Data, filtros, cobertura de análise, metodologia e procedência explícitas em todo relatório</p>
              </div>
            </div>
          </header>
          <div className="panel-body settings-body">
            <div className="proprep-form-grid">
              <div className="catalog-field">
                <label htmlFor="rep-kind">Tipo de relatório</label>
                <select
                  id="rep-kind"
                  value={reportKind}
                  onChange={(e) => setReportKind(e.target.value as ExportReportRequest['reportKind'])}
                >
                  <option value="competitive_performance">Desempenho competitivo</option>
                  <option value="openings">Aberturas e repertório</option>
                  <option value="evolution">Evolução longitudinal</option>
                  <option value="weaknesses">Fraquezas e diagnóstico</option>
                  <option value="study_plan">Plano de estudo adaptativo</option>
                  <option value="tournament_prep">Preparação de torneio</option>
                  <option value="opponent_prep">Preparação contra adversário</option>
                </select>
              </div>
              <div className="catalog-field">
                <label htmlFor="rep-format">Formato de exportação</label>
                <select
                  id="rep-format"
                  value={reportFormat}
                  onChange={(e) => setReportFormat(e.target.value as 'markdown' | 'html' | 'json')}
                >
                  <option value="markdown">Markdown (.md)</option>
                  <option value="html">HTML imprimível (.html)</option>
                  <option value="json">JSON estruturado (.json)</option>
                </select>
              </div>
            </div>

            <div className="row wrap">
              <button
                type="button"
                className="control"
                disabled={!desktopAvailable || busy}
                onClick={() => void handleGenerateReport(false)}
              >
                <FileText size={15} /> Visualizar relatório
              </button>
              <button
                type="button"
                className="control accent"
                disabled={!desktopAvailable || busy}
                onClick={() => void handleGenerateReport(true)}
              >
                <Download size={15} /> Exportar relatório ({reportFormat.toUpperCase()})
              </button>
            </div>

            {generatedReport && (
              <div className="backup-summary-box" data-testid="generated-report-preview">
                <div className="backup-badges">
                  <span className="pill pill-ok">{generatedReport.metadata.title}</span>
                  <span className="pill">Data: {generatedReport.metadata.generatedAtIso.slice(0, 10)}</span>
                  <span className="pill">
                    Cobertura: {generatedReport.metadata.analyzedGamesInScope}/
                    {generatedReport.metadata.totalGamesInScope} ({generatedReport.metadata.analysisCoveragePct}%)
                  </span>
                </div>
                <p className="muted" style={{ fontSize: '0.82rem' }}>
                  <strong>Filtros:</strong> {generatedReport.metadata.filtersSummary} ·{' '}
                  <strong>Metodologia:</strong> {generatedReport.metadata.methodology} ·{' '}
                  <strong>Fonte:</strong> {generatedReport.metadata.dataSource}
                </p>
                <pre className="proprep-report-pre">{generatedReport.content}</pre>
              </div>
            )}
          </div>
        </section>
      )}
    </div>
  )
}
