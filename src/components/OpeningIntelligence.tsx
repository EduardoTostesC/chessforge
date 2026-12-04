import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  AlertTriangle,
  ArrowDownUp,
  ArrowRight,
  ArrowUp,
  BookOpen,
  Check,
  ChevronLeft,
  Download,
  GitBranch,
  GraduationCap,
  Link2,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Star,
  Trash2,
  Upload,
  X,
} from 'lucide-react'
import { Chess, DEFAULT_POSITION, type Square } from 'chess.js'
import { Board } from './Board'
import { parseUciArrow, type Promotion } from '../domain/chess'
import { formatModality, NORMALIZED_MODALITIES } from '../domain/catalog'
import {
  describeError,
  desktop,
  desktopAvailable,
  type OpeningDatasetMetadata,
  type OpeningExplorerQuery,
  type OpeningExplorerResult,
  type RepertoireEdge,
  type RepertoireNode,
  type RepertoireSummary,
  type RepertoireTree,
  type SrsCard,
  type SrsDeckSummary,
  type SubmitSrsReviewResult,
} from '../infrastructure/desktop'

type TabKey = 'explorer' | 'repertoire' | 'training'

function formatIntervalPt(days: number): string {
  if (days < 1 / 24) return `${Math.max(1, Math.round(days * 1440))} min`
  if (days < 1) return `${Math.max(1, Math.round(days * 24))} h`
  const rounded = Math.round(days)
  return rounded === 1 ? '1 dia' : `${rounded} dias`
}

function downloadPgn(filename: string, text: string) {
  const blob = new Blob([text], { type: 'application/x-chess-pgn;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = filename
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(url), 1000)
}

export function OpeningIntelligence({
  active,
  revision,
  onOpenGameReview,
  onOpenGameBoard,
}: {
  active: boolean
  revision: number
  onOpenGameReview: (gameId: number, ply?: number | null) => void
  onOpenGameBoard: (gameId: number) => void
}) {
  const [tab, setTab] = useState<TabKey>('explorer')
  const [datasetMeta, setDatasetMeta] = useState<OpeningDatasetMetadata | null>(null)
  const [repertoires, setRepertoires] = useState<RepertoireSummary[]>([])
  const [selectedRepId, setSelectedRepId] = useState<number | null>(null)
  const [tree, setTree] = useState<RepertoireTree | null>(null)
  const [feedback, setFeedback] = useState<{ text: string; error?: boolean } | null>(null)

  // Estado de navegação do Explorador / Repertório
  const [historyFens, setHistoryFens] = useState<string[]>([DEFAULT_POSITION])
  const [flipped, setFlipped] = useState(false)
  const currentFen = historyFens.at(-1) ?? DEFAULT_POSITION

  const board = useMemo(() => {
    try {
      return new Chess(currentFen)
    } catch {
      return new Chess()
    }
  }, [currentFen])

  // Filtros do Explorador
  const [ownership, setOwnership] = useState<'personal' | 'reference' | 'all'>('personal')
  const [modality, setModality] = useState<string>('')
  const [platform, setPlatform] = useState<string>('')
  const [playerColor, setPlayerColor] = useState<'' | 'white' | 'black'>('')
  const [explorer, setExplorer] = useState<OpeningExplorerResult | null>(null)
  const [loadingExplorer, setLoadingExplorer] = useState(false)

  // Formulários do Repertório editável
  const [newRepName, setNewRepName] = useState('')
  const [newRepColor, setNewRepColor] = useState<'white' | 'black'>('white')
  const [nodeComment, setNodeComment] = useState('')
  const [importPgnText, setImportPgnText] = useState('')
  const [showImportPgn, setShowImportPgn] = useState(false)
  const [refGameIdInput, setRefGameIdInput] = useState('')
  const [refNoteInput, setRefNoteInput] = useState('')

  // Estado do Treino Ativo FSRS-5
  const [deck, setDeck] = useState<SrsDeckSummary | null>(null)
  const [includeUpcoming, setIncludeUpcoming] = useState(false)
  const [activeCardIndex, setActiveCardIndex] = useState(0)
  const [playedAttempt, setPlayedAttempt] = useState<{ uci: string; san: string; correct: boolean } | null>(null)
  const [reviewOutcome, setReviewOutcome] = useState<SubmitSrsReviewResult | null>(null)
  const cardShownAtRef = useRef<number>(Date.now())

  const loadRepertoiresList = useCallback(async () => {
    if (!desktopAvailable) return
    try {
      const list = await desktop.listRepertoires()
      if (Array.isArray(list)) {
        setRepertoires(list)
        setSelectedRepId((prev) => (prev && list.some((r) => r.id === prev) ? prev : (list[0]?.id ?? null)))
      }
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }, [])

  const loadTree = useCallback(async (repId: number | null) => {
    if (!desktopAvailable || repId == null) {
      setTree(null)
      return
    }
    try {
      const loaded = await desktop.loadRepertoireTree(repId)
      setTree(loaded)
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }, [])

  const loadExplorer = useCallback(async (fen: string) => {
    if (!desktopAvailable) return
    setLoadingExplorer(true)
    try {
      const q: OpeningExplorerQuery = {
        fen,
        repertoireId: selectedRepId,
        ownership,
        modality: modality || null,
        platform: platform || null,
        playerColor: playerColor || null,
      }
      const data = await desktop.exploreOpening(q)
      setExplorer(data)
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    } finally {
      setLoadingExplorer(false)
    }
  }, [selectedRepId, ownership, modality, platform, playerColor])

  const loadDeck = useCallback(async () => {
    if (!desktopAvailable) return
    try {
      const data = await desktop.listSrsDeck(selectedRepId, null, includeUpcoming)
      setDeck(data)
      setActiveCardIndex(0)
      setPlayedAttempt(null)
      setReviewOutcome(null)
      cardShownAtRef.current = Date.now()
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }, [selectedRepId, includeUpcoming])

  useEffect(() => {
    if (!active || !desktopAvailable) return
    desktop.getOpeningDatasetMetadata().then(setDatasetMeta).catch(() => {})
    void loadRepertoiresList()
  }, [active, revision, loadRepertoiresList])

  useEffect(() => {
    if (!active || !desktopAvailable) return
    void loadTree(selectedRepId)
  }, [active, selectedRepId, loadTree])

  useEffect(() => {
    if (!active || !desktopAvailable || tab === 'training') return
    void loadExplorer(currentFen)
  }, [active, tab, currentFen, loadExplorer, revision])

  useEffect(() => {
    if (!active || !desktopAvailable || tab !== 'training') return
    void loadDeck()
  }, [active, tab, loadDeck])

  const currentPosKey = useMemo(() => currentFen.split(' ').slice(0, 4).join(' '), [currentFen])

  const currentRepNode: RepertoireNode | undefined = useMemo(
    () => tree?.nodes.find((n) => n.posKey === currentPosKey || n.fen.split(' ').slice(0, 4).join(' ') === currentPosKey),
    [tree, currentPosKey],
  )

  const currentRepEdges: RepertoireEdge[] = useMemo(() => {
    if (!tree) return []
    const key = currentRepNode?.posKey ?? currentPosKey
    return tree.edges.filter((e) => e.parentPosKey === key)
  }, [tree, currentRepNode, currentPosKey])

  const currentNodeRefs = useMemo(() => {
    if (!tree) return []
    const key = currentRepNode?.posKey ?? currentPosKey
    return tree.referenceGames.filter((r) => r.posKey === key)
  }, [tree, currentRepNode, currentPosKey])

  useEffect(() => {
    setNodeComment(currentRepNode?.comment ?? '')
  }, [currentRepNode?.posKey, currentRepNode?.comment])

  async function playOnBoard(from: Square, to: Square, promotion?: Promotion) {
    try {
      const nextBoard = new Chess(currentFen)
      const moved = nextBoard.move({ from, to, promotion })
      const uci = `${moved.from}${moved.to}${moved.promotion ?? ''}`
      const nextFen = nextBoard.fen()
      if (tab === 'repertoire' && selectedRepId != null) {
        await desktop.addRepertoireMove({
          repertoireId: selectedRepId,
          parentFen: currentFen,
          moveUci: uci,
        })
        await loadTree(selectedRepId)
      }
      setHistoryFens((prev) => [...prev, nextFen])
    } catch {
      // Lance ilegal ignorado.
    }
  }

  function stepMoveUci(uci: string) {
    const parsed = parseUciArrow(uci)
    if (!parsed) return
    const promo = uci.length === 5 ? (uci[4] as Promotion) : undefined
    try {
      const nextBoard = new Chess(currentFen)
      nextBoard.move({ from: parsed.from, to: parsed.to, promotion: promo })
      setHistoryFens((prev) => [...prev, nextBoard.fen()])
    } catch {
      // Ignora lance inválido.
    }
  }

  async function handleCreateRepertoire() {
    if (!newRepName.trim()) return
    setFeedback(null)
    try {
      const created = await desktop.saveRepertoire({
        name: newRepName.trim(),
        color: newRepColor,
        description: '',
      })
      setNewRepName('')
      await loadRepertoiresList()
      setSelectedRepId(created.id)
      setFlipped(created.color === 'black')
      setHistoryFens([created.rootFen])
      setFeedback({ text: `Repertório "${created.name}" criado.` })
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }

  async function handleSaveNodeComment() {
    if (selectedRepId == null || !currentRepNode) return
    try {
      await desktop.updateRepertoireNode(selectedRepId, currentRepNode.posKey, nodeComment, currentRepNode.markings)
      await loadTree(selectedRepId)
      setFeedback({ text: 'Comentário da posição salvo no repertório.' })
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }

  async function handleImportPgn() {
    if (selectedRepId == null || !importPgnText.trim()) return
    try {
      const rep = await desktop.importRepertoirePgn(selectedRepId, importPgnText)
      setImportPgnText('')
      setShowImportPgn(false)
      await loadTree(selectedRepId)
      await loadRepertoiresList()
      setFeedback({
        text: `PGN importado: ${rep.movesAdded} lances adicionados, ${rep.transpositionsMerged} transposições unificadas, ${rep.commentsImported} comentários.`,
      })
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }

  async function handleExportPgn() {
    if (selectedRepId == null) return
    try {
      const pgn = await desktop.exportRepertoirePgn(selectedRepId)
      const name = (tree?.repertoire.name ?? 'repertorio').toLowerCase().replace(/[^a-z0-9]+/g, '-')
      downloadPgn(`chessforge-repertorio-${name}.pgn`, pgn)
      setFeedback({ text: 'Repertório exportado em PGN com variantes e comentários.' })
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }

  async function handleLinkRefGame() {
    if (selectedRepId == null || !currentRepNode || !refGameIdInput.trim()) return
    const gid = Number(refGameIdInput)
    if (!Number.isFinite(gid) || gid <= 0) return
    try {
      await desktop.linkRepertoireReferenceGame(selectedRepId, currentRepNode.posKey, gid, refNoteInput)
      setRefGameIdInput('')
      setRefNoteInput('')
      await loadTree(selectedRepId)
      setFeedback({ text: `Partida #${gid} vinculada como referência.` })
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }

  async function handleSyncSrs() {
    setFeedback(null)
    try {
      const counts = await desktop.syncSrsTrainingCards(selectedRepId, null)
      await loadDeck()
      setFeedback({
        text: `Cartões FSRS sincronizados: ${counts.repertoireCardsSynced} de repertório + ${counts.openingErrorCardsSynced} de erros reais de abertura.`,
      })
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }

  const activeCard: SrsCard | undefined = deck?.cards[activeCardIndex]
  const trainingBoard = useMemo(() => {
    if (!activeCard) return new Chess()
    try {
      const b = new Chess(activeCard.fen)
      if (playedAttempt?.correct) {
        const p = parseUciArrow(playedAttempt.uci)
        if (p) {
          b.move({
            from: p.from,
            to: p.to,
            promotion: playedAttempt.uci.length === 5 ? (playedAttempt.uci[4] as Promotion) : undefined,
          })
        }
      }
      return b
    } catch {
      return new Chess()
    }
  }, [activeCard, playedAttempt])

  function handleTrainingMove(from: Square, to: Square, promotion?: Promotion) {
    if (!activeCard || playedAttempt) return
    try {
      const testBoard = new Chess(activeCard.fen)
      const mv = testBoard.move({ from, to, promotion })
      const uci = `${mv.from}${mv.to}${mv.promotion ?? ''}`
      const correct = activeCard.expectedMoves.some((m) => m.moveUci.toLowerCase() === uci.toLowerCase())
      setPlayedAttempt({ uci, san: mv.san, correct })
    } catch {
      // Ignora lance ilegal.
    }
  }

  async function handleRateSrs(rating: number) {
    if (!activeCard || !playedAttempt) return
    const elapsed = Math.max(0, Date.now() - cardShownAtRef.current)
    try {
      const res = await desktop.submitSrsReview({
        cardId: activeCard.id,
        playedMoveUci: playedAttempt.uci,
        rating,
        responseTimeMs: elapsed,
      })
      setReviewOutcome(res)
    } catch (error) {
      setFeedback({ text: describeError(error), error: true })
    }
  }

  function advanceNextCard() {
    setPlayedAttempt(null)
    setReviewOutcome(null)
    cardShownAtRef.current = Date.now()
    if (deck && activeCardIndex + 1 < deck.cards.length) {
      setActiveCardIndex((i) => i + 1)
    } else {
      void loadDeck()
    }
  }

  if (!desktopAvailable) {
    return (
      <section className="panel">
        <div className="panel-body">
          <p className="muted">O ChessForge Opening Intelligence e o treino espaçado FSRS-5 requerem o banco SQLite local.</p>
        </div>
      </section>
    )
  }

  const expectedArrow = playedAttempt && !playedAttempt.correct && activeCard?.expectedMoves[0]
    ? parseUciArrow(activeCard.expectedMoves[0].moveUci)
    : null

  return (
    <div className="openings-layout">
      {feedback && (
        <div className={`feedback feedback-row ${feedback.error ? 'error' : ''}`} role={feedback.error ? 'alert' : 'status'}>
          <span>{feedback.text}</span>
          <button type="button" className="icon-button compact-icon" aria-label="Fechar aviso" onClick={() => setFeedback(null)}>
            <X size={15} />
          </button>
        </div>
      )}

      {/* Cabeçalho e abas principais */}
      <section className="panel">
        <header className="panel-heading">
          <div className="panel-title">
            <span className="panel-symbol"><BookOpen size={19} /></span>
            <div>
              <h2>ChessForge Opening Intelligence</h2>
              <p>
                {datasetMeta
                  ? `Base oficial lichess-org/chess-openings (${datasetMeta.license} · ${datasetMeta.entryCount.toLocaleString('pt-BR')} linhas ECO · commit ${datasetMeta.commit.slice(0, 7)})`
                  : 'Explorador local, árvore persistente de repertórios com transposições e revisão ativa FSRS-5'}
              </p>
            </div>
          </div>
          <div className="segmented" role="tablist" aria-label="Módulos de Opening Intelligence">
            <button type="button" role="tab" aria-selected={tab === 'explorer'} aria-pressed={tab === 'explorer'} onClick={() => setTab('explorer')}>
              Explorador
            </button>
            <button type="button" role="tab" aria-selected={tab === 'repertoire'} aria-pressed={tab === 'repertoire'} onClick={() => setTab('repertoire')}>
              Repertório editável
            </button>
            <button type="button" role="tab" aria-selected={tab === 'training'} aria-pressed={tab === 'training'} onClick={() => setTab('training')}>
              <GraduationCap size={14} /> Treino FSRS-5
            </button>
          </div>
        </header>
      </section>

      {/* ABA 1 e ABA 2 compartilham o tabuleiro interativo + identificação ECO por transposição */}
      {tab !== 'training' && (
        <div className="studio-grid openings-main-grid">
          <section className="panel board-panel">
            <header className="panel-heading">
              <div>
                <h2>
                  {explorer?.opening
                    ? `${explorer.opening.eco} · ${explorer.opening.openingName}`
                    : 'Posição de abertura'}
                </h2>
                <p>
                  {explorer?.opening
                    ? [explorer.opening.variation, explorer.opening.subvariation].filter(Boolean).join(' · ') || explorer.opening.fullName
                    : 'Mova peças no tabuleiro ou clique em uma continuação para explorar transposições'}
                </p>
              </div>
              {currentRepNode?.isTransposition && (
                <span className="coverage-pill" title="Esta posição é alcançada por múltiplos caminhos no repertório sem duplicação">
                  <GitBranch size={12} /> Transposição ({currentRepNode.inDegree} caminhos)
                </span>
              )}
            </header>
            <div className="board-content">
              <div className="board-stage">
                <div className="board-row">
                  <Board
                    position={board}
                    flipped={flipped}
                    editable
                    engineArrow={explorer?.repertoirePreferredMoves[0] ? parseUciArrow(explorer.repertoirePreferredMoves[0]) : null}
                    onMove={playOnBoard}
                  />
                </div>
              </div>
            </div>
            <footer className="board-actions">
              <div className="row wrap">
                <button
                  type="button"
                  className="control subtle compact"
                  disabled={historyFens.length <= 1}
                  onClick={() => setHistoryFens((prev) => (prev.length > 1 ? prev.slice(0, -1) : prev))}
                >
                  <ChevronLeft size={15} /> Voltar lance
                </button>
                <button
                  type="button"
                  className="control subtle compact"
                  disabled={historyFens.length <= 1}
                  onClick={() => setHistoryFens([tree?.repertoire.rootFen ?? DEFAULT_POSITION])}
                >
                  <RotateCcw size={14} /> Início
                </button>
                <button type="button" className="control subtle compact" onClick={() => setFlipped(!flipped)}>
                  <ArrowDownUp size={14} /> Inverter
                </button>
              </div>
              <span className="muted mono-tag">Lance {Math.ceil((historyFens.length - 1) / 2)}</span>
            </footer>
          </section>

          <div className="inspector openings-inspector">
            {tab === 'explorer' ? (
              <>
                {/* Filtros do explorador local */}
                <section className="panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Explorador sobre o banco local</h2>
                      <p>
                        {explorer
                          ? `${explorer.totalGames} ${explorer.totalGames === 1 ? 'partida' : 'partidas'} nesta posição (${explorer.analyzedGames} analisadas)`
                          : 'Carregando posição…'}
                      </p>
                    </div>
                    <button type="button" className="control subtle compact" disabled={loadingExplorer} onClick={() => loadExplorer(currentFen)}>
                      <RefreshCw size={14} /> Atualizar
                    </button>
                  </header>

                  <div className="panel-body intel-filters-grid">
                    <div className="catalog-field">
                      <label htmlFor="exp-rep">Repertório</label>
                      <select id="exp-rep" value={selectedRepId ?? ''} onChange={(e) => setSelectedRepId(e.target.value ? Number(e.target.value) : null)}>
                        <option value="">Sem sobreposição</option>
                        {repertoires.map((r) => (
                          <option key={r.id} value={r.id}>{r.name} ({r.color === 'white' ? 'Brancas' : 'Pretas'})</option>
                        ))}
                      </select>
                    </div>
                    <div className="catalog-field">
                      <label htmlFor="exp-mod">Modalidade</label>
                      <select id="exp-mod" value={modality} onChange={(e) => setModality(e.target.value)}>
                        <option value="">Todas (separadas abaixo)</option>
                        {NORMALIZED_MODALITIES.filter((m) => m !== 'Unknown').map((m) => (
                          <option key={m} value={m}>{formatModality(m)}</option>
                        ))}
                      </select>
                    </div>
                    <div className="catalog-field">
                      <label htmlFor="exp-plat">Plataforma</label>
                      <select id="exp-plat" value={platform} onChange={(e) => setPlatform(e.target.value)}>
                        <option value="">Todas</option>
                        <option value="chesscom">Chess.com</option>
                        <option value="lichess">Lichess</option>
                        <option value="pgn">PGN local</option>
                      </select>
                    </div>
                    <div className="catalog-field">
                      <label htmlFor="exp-color">Cor do jogador</label>
                      <select id="exp-color" value={playerColor} onChange={(e) => setPlayerColor(e.target.value as '' | 'white' | 'black')}>
                        <option value="">Ambas</option>
                        <option value="white">Brancas</option>
                        <option value="black">Pretas</option>
                      </select>
                    </div>
                    <div className="catalog-field">
                      <label htmlFor="exp-own">Escopo</label>
                      <select id="exp-own" value={ownership} onChange={(e) => setOwnership(e.target.value as 'personal' | 'reference' | 'all')}>
                        <option value="personal">Minhas partidas</option>
                        <option value="reference">Referência</option>
                        <option value="all">Todas</option>
                      </select>
                    </div>
                  </div>

                  {explorer?.smallSampleWarning && (
                    <div className="panel-body review-banner" role="status">
                      <AlertTriangle size={15} />
                      <span>{explorer.smallSampleWarning}</span>
                    </div>
                  )}
                  {explorer?.crossPlatformWarning && (
                    <div className="panel-body review-banner" role="status">
                      <AlertTriangle size={15} />
                      <span>{explorer.crossPlatformWarning}</span>
                    </div>
                  )}

                  {/* Tabela de continuações observadas */}
                  <div className="panel-body">
                    {!explorer || explorer.continuations.length === 0 ? (
                      <p className="muted">Nenhuma partida do banco local atingiu esta posição neste recorte.</p>
                    ) : (
                      <div className="catalog-table-wrap">
                        <table className="catalog-table">
                          <thead>
                            <tr>
                              <th>Lance</th>
                              <th>Jogos</th>
                              <th>Pontuação (V/E/D)</th>
                              <th>Precisão / ΔW</th>
                              <th>Adv. Elo</th>
                              <th>Repertório</th>
                            </tr>
                          </thead>
                          <tbody>
                            {explorer.continuations.map((c) => (
                              <tr key={c.moveUci}>
                                <td>
                                  <button type="button" className="control subtle compact" onClick={() => stepMoveUci(c.moveUci)}>
                                    <strong>{c.moveSan}</strong>
                                  </button>
                                </td>
                                <td className="catalog-number">{c.games} ({c.sharePct}%)</td>
                                <td>
                                  <div className="opening-score-cell" title={c.smallSampleWarning ?? `IC 95%: ${c.scoreCi.ci95Low}–${c.scoreCi.ci95High}%`}>
                                    <strong>{c.scorePct}%</strong>
                                    <span className="muted"> ({c.wins}V/{c.draws}E/{c.losses}D)</span>
                                  </div>
                                </td>
                                <td className="catalog-number">
                                  {c.avgOpeningAccuracy != null ? `${c.avgOpeningAccuracy}%` : '—'}
                                  {c.avgWinLoss != null ? ` · Δ${c.avgWinLoss}%` : ''}
                                </td>
                                <td className="catalog-number" title={c.opponentRatingNote ?? undefined}>
                                  {c.avgOpponentRating ?? (c.opponentRatingNote ? 'Misto' : '—')}
                                </td>
                                <td>
                                  <div className="row wrap" style={{ gap: 4 }}>
                                    {c.isRepertoirePreferred && <span className="cat-pill tone-best">★ Preferido</span>}
                                    {c.isInRepertoire && !c.isRepertoirePreferred && <span className="cat-pill tone-good">Repertório</span>}
                                    {c.isDeviation && <span className="cat-pill tone-mistake">Desvio</span>}
                                    {c.recurrentErrors > 0 && <span className="cat-pill tone-blunder">{c.recurrentErrors} erro(s)</span>}
                                  </div>
                                </td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    )}
                  </div>
                </section>

                {/* Desempenho separado por Clássicas, Rápidas e Blitz */}
                {explorer && explorer.modalityBreakdown.length > 0 && (
                  <section className="panel">
                    <header className="panel-heading">
                      <div>
                        <h3>Desempenho separado por ritmo nesta posição</h3>
                        <p>Clássicas, Rápidas e Blitz avaliadas independentemente</p>
                      </div>
                    </header>
                    <div className="panel-body">
                      <div className="intel-windows-grid">
                        {explorer.modalityBreakdown.map((m) => (
                          <div key={m.modality} className="intel-window-card">
                            <div className="row between">
                              <strong>{formatModality(m.modality)}</strong>
                              <span className="muted">{m.games} {m.games === 1 ? 'jogo' : 'jogos'}</span>
                            </div>
                            <span>Pontuação: <strong>{m.scorePct}%</strong> ({m.wins}V/{m.draws}E/{m.losses}D)</span>
                            {m.avgOpeningAccuracy != null && <span className="muted">Precisão: {m.avgOpeningAccuracy}%</span>}
                          </div>
                        ))}
                      </div>
                    </div>
                  </section>
                )}

                {/* Alertas de posições onde o usuário precisa estudar alternativas */}
                {explorer && explorer.studyAlerts.length > 0 && (
                  <section className="panel">
                    <header className="panel-heading">
                      <div>
                        <h3>Posições prioritárias para estudar alternativas</h3>
                        <p>Baseadas em erros reais de abertura nas suas partidas analisadas</p>
                      </div>
                    </header>
                    <div className="panel-body intel-evidence-list">
                      {explorer.studyAlerts.slice(0, 5).map((alert) => (
                        <div key={alert.posKey} className="intel-evidence-row">
                          <div>
                            <strong>{alert.eco} {alert.openingName || 'Abertura'}</strong>
                            <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>{alert.reason}</p>
                          </div>
                          <div className="row">
                            <button type="button" className="control subtle compact" onClick={() => setHistoryFens([alert.fen])}>
                              Explorar
                            </button>
                            <button type="button" className="control compact" onClick={() => onOpenGameReview(alert.sampleGameId, alert.samplePly)}>
                              Revisar <ArrowRight size={13} />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </section>
                )}

                {/* Partidas correspondentes e de referência */}
                {explorer && explorer.matchingGames.length > 0 && (
                  <section className="panel">
                    <header className="panel-heading">
                      <div>
                        <h3>Partidas correspondentes ({explorer.matchingGames.length})</h3>
                        <p>Consulte e abra qualquer partida que atingiu esta posição (inclusive por transposição)</p>
                      </div>
                    </header>
                    <div className="panel-body intel-evidence-list">
                      {explorer.matchingGames.slice(0, 8).map((g) => (
                        <div key={g.gameId} className="intel-evidence-row">
                          <div>
                            <strong>{g.white || 'Brancas'} × {g.black || 'Pretas'} ({g.result})</strong>
                            <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
                              {g.movePlayedSan} · {formatModality(g.modality)} · {g.playedOn || `#${g.gameId}`}
                              {g.ownership === 'reference' ? ' · Referência' : ''}
                            </p>
                          </div>
                          <div className="row">
                            <button type="button" className="control subtle compact" onClick={() => onOpenGameBoard(g.gameId)}>Mesa</button>
                            {g.analysisStatus === 'analyzed' && (
                              <button type="button" className="control compact" onClick={() => onOpenGameReview(g.gameId, g.plyReached)}>
                                Revisar
                              </button>
                            )}
                          </div>
                        </div>
                      ))}
                    </div>
                  </section>
                )}
              </>
            ) : (
              /* ABA 2: REPERTÓRIO PERSISTENTE E EDITÁVEL */
              <>
                <section className="panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Repertórios persistentes</h2>
                      <p>Mova peças no tabuleiro ao lado para adicionar lances/variantes (transposições unificadas automaticamente)</p>
                    </div>
                  </header>
                  <div className="panel-body repertoire-controls">
                    <div className="row wrap" style={{ gap: 8 }}>
                      <input
                        type="text"
                        placeholder="Nome do novo repertório (ex.: Siciliana Najdorf)"
                        value={newRepName}
                        onChange={(e) => setNewRepName(e.target.value)}
                      />
                      <select aria-label="Cor do repertório" value={newRepColor} onChange={(e) => setNewRepColor(e.target.value as 'white' | 'black')}>
                        <option value="white">Brancas</option>
                        <option value="black">Pretas</option>
                      </select>
                      <button type="button" className="control accent compact" onClick={handleCreateRepertoire}>
                        <Plus size={14} /> Criar repertório
                      </button>
                    </div>

                    {repertoires.length > 0 && (
                      <div className="row wrap between" style={{ gap: 8 }}>
                        <div className="row wrap" style={{ gap: 8 }}>
                          <select
                            aria-label="Repertório ativo"
                            value={selectedRepId ?? ''}
                            onChange={(e) => {
                              const id = Number(e.target.value)
                              setSelectedRepId(id)
                              const found = repertoires.find((r) => r.id === id)
                              if (found) {
                                setFlipped(found.color === 'black')
                                setHistoryFens([found.rootFen])
                              }
                            }}
                          >
                            {repertoires.map((r) => (
                              <option key={r.id} value={r.id}>
                                {r.name} ({r.color === 'white' ? 'Brancas' : 'Pretas'} · {r.edgeCount} lances)
                              </option>
                            ))}
                          </select>
                          <button type="button" className="control subtle compact" onClick={() => setShowImportPgn(!showImportPgn)}>
                            <Upload size={14} /> Importar PGN
                          </button>
                          <button type="button" className="control subtle compact" onClick={handleExportPgn}>
                            <Download size={14} /> Exportar PGN
                          </button>
                        </div>
                        {selectedRepId != null && (
                          <button
                            type="button"
                            className="control subtle compact"
                            onClick={async () => {
                              await desktop.deleteRepertoire(selectedRepId)
                              await loadRepertoiresList()
                              setFeedback({ text: 'Repertório removido.' })
                            }}
                          >
                            <Trash2 size={14} /> Excluir
                          </button>
                        )}
                      </div>
                    )}

                    {showImportPgn && selectedRepId != null && (
                      <div className="repertoire-import-box">
                        <textarea
                          rows={4}
                          placeholder="Cole o PGN com variantes (...) e comentários {...}"
                          value={importPgnText}
                          onChange={(e) => setImportPgnText(e.target.value)}
                        />
                        <div className="row">
                          <button type="button" className="control accent compact" onClick={handleImportPgn}>Importar para a árvore</button>
                          <button type="button" className="control subtle compact" onClick={() => setShowImportPgn(false)}>Cancelar</button>
                        </div>
                      </div>
                    )}
                  </div>
                </section>

                {/* Variantes na posição atual */}
                {tree && (
                  <section className="panel">
                    <header className="panel-heading">
                      <div>
                        <h3>Continuações na posição atual ({currentRepEdges.length})</h3>
                        <p>Promova variantes à linha principal, marque lances preferidos ou remova linhas</p>
                      </div>
                    </header>
                    <div className="panel-body intel-evidence-list">
                      {currentRepEdges.length === 0 ? (
                        <p className="muted">Nenhum lance salvo nesta posição. Jogue no tabuleiro para adicionar.</p>
                      ) : currentRepEdges.map((edge) => (
                        <div key={edge.id} className="intel-evidence-row">
                          <div className="row wrap" style={{ gap: 8 }}>
                            <button type="button" className="control compact" onClick={() => stepMoveUci(edge.moveUci)}>
                              <strong>{edge.moveSan}</strong>
                            </button>
                            {edge.isMainline && <span className="cat-pill tone-good">Linha principal</span>}
                            {edge.isPreferred && <span className="cat-pill tone-best">★ Preferido</span>}
                            {edge.comment && <span className="muted" style={{ fontSize: 12 }}>{edge.comment}</span>}
                          </div>
                          <div className="row wrap">
                            {!edge.isMainline && (
                              <button
                                type="button"
                                className="control subtle compact"
                                title="Promover à linha principal"
                                onClick={async () => {
                                  await desktop.promoteRepertoireEdge(tree.repertoire.id, edge.id)
                                  await loadTree(tree.repertoire.id)
                                }}
                              >
                                <ArrowUp size={13} /> Promover
                              </button>
                            )}
                            <button
                              type="button"
                              className="control subtle compact"
                              title="Marcar ou desmarcar como lance preferido no treino"
                              onClick={async () => {
                                await desktop.updateRepertoireEdge(tree.repertoire.id, edge.id, edge.comment, edge.nag, !edge.isPreferred)
                                await loadTree(tree.repertoire.id)
                              }}
                            >
                              <Star size={13} /> {edge.isPreferred ? 'Desmarcar' : 'Preferido'}
                            </button>
                            <button
                              type="button"
                              className="icon-button compact-icon"
                              aria-label={`Remover variante ${edge.moveSan}`}
                              onClick={async () => {
                                await desktop.removeRepertoireEdge(tree.repertoire.id, edge.id)
                                await loadTree(tree.repertoire.id)
                              }}
                            >
                              <Trash2 size={14} />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>

                    {/* Comentário da posição atual + Partidas de referência */}
                    {currentRepNode && (
                      <div className="panel-body repertoire-notes-section">
                        <label htmlFor="rep-node-comment">Comentário da posição</label>
                        <textarea
                          id="rep-node-comment"
                          rows={2}
                          placeholder="Anote planos típicos, ideias táticas ou alertas nesta posição…"
                          value={nodeComment}
                          onChange={(e) => setNodeComment(e.target.value)}
                        />
                        <div className="row between wrap">
                          <button type="button" className="control compact" onClick={handleSaveNodeComment}>
                            <Save size={14} /> Salvar comentário
                          </button>
                          <div className="row wrap" style={{ gap: 6 }}>
                            <input
                              type="number"
                              placeholder="ID partida ref."
                              style={{ width: 120 }}
                              value={refGameIdInput}
                              onChange={(e) => setRefGameIdInput(e.target.value)}
                            />
                            <input
                              type="text"
                              placeholder="Nota opcional"
                              value={refNoteInput}
                              onChange={(e) => setRefNoteInput(e.target.value)}
                            />
                            <button type="button" className="control subtle compact" onClick={handleLinkRefGame}>
                              <Link2 size={14} /> Vincular referência
                            </button>
                          </div>
                        </div>

                        {currentNodeRefs.length > 0 && (
                          <div className="intel-evidence-list" style={{ marginTop: 8 }}>
                            {currentNodeRefs.map((rg) => (
                              <div key={rg.gameId} className="intel-evidence-row">
                                <span>
                                  <strong>{rg.white} × {rg.black}</strong> ({rg.result}) {rg.note ? `· ${rg.note}` : ''}
                                </span>
                                <div className="row">
                                  <button type="button" className="control subtle compact" onClick={() => onOpenGameBoard(rg.gameId)}>Abrir</button>
                                  <button
                                    type="button"
                                    className="control subtle compact"
                                    onClick={async () => {
                                      await desktop.unlinkRepertoireReferenceGame(tree.repertoire.id, currentRepNode.posKey, rg.gameId)
                                      await loadTree(tree.repertoire.id)
                                    }}
                                  >
                                    Desvincular
                                  </button>
                                </div>
                              </div>
                            ))}
                          </div>
                        )}
                      </div>
                    )}
                  </section>
                )}
              </>
            )}
          </div>
        </div>
      )}

      {/* ABA 3: TREINO ATIVO DE REPERTÓRIO + ERROS REAIS DE ABERTURA COM FSRS-5 */}
      {tab === 'training' && (
        <div className="openings-training-layout">
          <section className="panel">
            <header className="panel-heading">
              <div>
                <h2>Revisão ativa de repertório (FSRS-5)</h2>
                <p>
                  {deck
                    ? `${deck.dueNow} pendentes agora · ${deck.totalCards} cartões (${deck.openingErrorCards} de erros reais de abertura) · ${deck.reviewedToday} revisados hoje · ${deck.algoVersion}`
                    : 'Sincronize seu repertório e erros reais de abertura para treinar com repetição espaçada'}
                </p>
              </div>
              <div className="row wrap">
                <select
                  aria-label="Filtrar repertório do treino"
                  value={selectedRepId ?? ''}
                  onChange={(e) => setSelectedRepId(e.target.value ? Number(e.target.value) : null)}
                >
                  <option value="">Todos os cartões</option>
                  {repertoires.map((r) => (
                    <option key={r.id} value={r.id}>{r.name}</option>
                  ))}
                </select>
                <label className="auto-analyze-toggle compact-toggle">
                  <input type="checkbox" checked={includeUpcoming} onChange={(e) => setIncludeUpcoming(e.target.checked)} />
                  Incluir futuros
                </label>
                <button type="button" className="control accent compact" onClick={handleSyncSrs}>
                  <RefreshCw size={14} /> Sincronizar cartões
                </button>
              </div>
            </header>
          </section>

          {!activeCard ? (
            <section className="panel">
              <div className="panel-body row between wrap">
                <div>
                  <h3>Nenhum cartão pendente no momento</h3>
                  <p className="muted">Clique em "Sincronizar cartões" para importar linhas do repertório e erros reais de abertura, ou marque "Incluir futuros" para praticar adiantado.</p>
                </div>
                <button type="button" className="control accent" onClick={handleSyncSrs}>Sincronizar agora</button>
              </div>
            </section>
          ) : (
            <div className="studio-grid">
              <section className="panel board-panel">
                <header className="panel-heading">
                  <div>
                    <h2>{activeCard.eco ? `${activeCard.eco} · ` : ''}{activeCard.openingName || 'Treino de abertura'}</h2>
                    <p>
                      {activeCard.sourceKind === 'opening_error'
                        ? 'Origem: Erro recorrente nas suas partidas reais'
                        : 'Origem: Repertório pessoal'} · Jogue com as {activeCard.color === 'white' ? 'Brancas' : 'Pretas'}
                    </p>
                  </div>
                  <span className="coverage-pill">
                    Estabilidade {activeCard.stability.toFixed(1)}d · Dificuldade {activeCard.difficulty.toFixed(1)}
                  </span>
                </header>
                <div className="board-content">
                  <div className="board-stage">
                    <div className="board-row">
                      <Board
                        position={trainingBoard}
                        flipped={activeCard.color === 'black'}
                        editable={!playedAttempt}
                        engineArrow={expectedArrow}
                        onMove={handleTrainingMove}
                      />
                    </div>
                  </div>
                </div>
              </section>

              <div className="inspector">
                <section className="panel">
                  <header className="panel-heading">
                    <div>
                      <h2>Cartão {activeCardIndex + 1} de {deck?.cards.length ?? 0}</h2>
                      <p>Estado: {activeCard.state} · Repetições: {activeCard.reps} · Lapsos: {activeCard.lapses}</p>
                    </div>
                  </header>
                  <div className="panel-body srs-card-body">
                    {!playedAttempt ? (
                      <p className="muted">Execute o lance correto diretamente no tabuleiro. Alternativas equivalentes previstas também são aceitas.</p>
                    ) : (
                      <>
                        <div className={`feedback ${playedAttempt.correct ? '' : 'error'}`} role="status">
                          {playedAttempt.correct
                            ? <><Check size={15} /> Correto! Você jogou <strong>{playedAttempt.san}</strong>.</>
                            : <>Você jogou <strong>{playedAttempt.san}</strong>. Esperado: <strong>{activeCard.expectedMoves.map((m) => m.moveSan).join(' ou ')}</strong>.</>}
                        </div>
                        <p className="review-reason">{activeCard.explanation}</p>

                        {!reviewOutcome ? (
                          <div className="srs-rating-block">
                            <p className="muted" style={{ margin: '0 0 6px' }}>Avalie a dificuldade para reagendar no FSRS-5:</p>
                            <div className="row wrap" style={{ gap: 8 }}>
                              <button type="button" className="control compact" onClick={() => handleRateSrs(1)}>
                                Novamente ({formatIntervalPt(activeCard.intervalPreview.againDays)})
                              </button>
                              <button type="button" className="control compact" disabled={!playedAttempt.correct} onClick={() => handleRateSrs(2)}>
                                Difícil ({formatIntervalPt(activeCard.intervalPreview.hardDays)})
                              </button>
                              <button type="button" className="control accent compact" disabled={!playedAttempt.correct} onClick={() => handleRateSrs(3)}>
                                Bom ({formatIntervalPt(activeCard.intervalPreview.goodDays)})
                              </button>
                              <button type="button" className="control compact" disabled={!playedAttempt.correct} onClick={() => handleRateSrs(4)}>
                                Fácil ({formatIntervalPt(activeCard.intervalPreview.easyDays)})
                              </button>
                            </div>
                          </div>
                        ) : (
                          <div className="srs-scheduled-box">
                            <p className="muted">
                              Reagendado para <strong>{formatIntervalPt(reviewOutcome.schedule.scheduledDays)}</strong> (S={reviewOutcome.schedule.stability.toFixed(2)}d, D={reviewOutcome.schedule.difficulty.toFixed(2)}, {reviewOutcome.algoVersion}).
                            </p>
                            <button type="button" className="control accent" onClick={advanceNextCard}>
                              Próximo cartão <ArrowRight size={15} />
                            </button>
                          </div>
                        )}
                      </>
                    )}
                  </div>
                </section>
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  )
}
