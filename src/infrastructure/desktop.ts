import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import {
  detectPlatformCapabilities,
  exportTextDocument,
  fetchNativePlatformInfo,
  initialPlatformCapabilities,
  type PlatformCapabilities,
  type PlatformInfo,
  type PlatformOs,
} from './platform'

export {
  detectPlatformCapabilities,
  exportTextDocument,
  fetchNativePlatformInfo,
  initialPlatformCapabilities,
  type PlatformCapabilities,
  type PlatformInfo,
  type PlatformOs,
}
import type {
  AccountInput,
  DeletedTombstone,
  GameInput,
  GameOwnership,
  GamePage,
  GameQuery,
  ImportCounts,
  PlayerAccount,
  PlayerColor,
  PlayerProfile,
  ProfileInput,
  StudioOverview,
} from '../domain/catalog'
import type { RejectedSyncGame, SyncRunRecord } from './sync'

export type Settings = {
  enginePath: string | null
  theme: 'dark' | 'light'
  syncOnStartup?: boolean
  analysisThreads?: number
  analysisHashMb?: number
  backgroundAnalysisThreads?: number
  showAdvancedTechnical?: boolean
  enableGamification?: boolean
  reduceAnimations?: boolean
  soundEffects?: boolean
  informalBlunderLabel?: boolean
  activeProfileId?: number | null
}
export type Workspace = { pgn: string; cursor: number; flipped: boolean }
type LocalData = { settings: Settings; workspace: Workspace | null }

export type PositionHistory = { rootFen: string; moves: string[] }

export type EngineOptions = {
  depth: number
  timeMs: number
  nodes?: number | null
  multiPv: number
  threads: number
  hashMb: number
}

export type EngineScore = { kind: 'cp' | 'mate'; value: number }

export type EngineLine = {
  rank: number
  depth: number
  seldepth?: number | null
  score: EngineScore
  bound: 'upper' | 'lower' | null
  pv: string[]
  nodes: number | null
  nps: number | null
  timeMs?: number | null
  wdl: [number, number, number] | null
}

export type Analysis = {
  requestId?: number
  engine: string
  nnueNetwork?: string | null
  bestMove: string | null
  depth?: number
  seldepth?: number | null
  nodes?: number | null
  nps?: number | null
  elapsedMs?: number
  lines: EngineLine[]
}

export type AnalysisStreamEvent =
  | { event: 'started'; requestId: number; engine: string; nnueNetwork: string | null }
  | {
      event: 'progress'
      requestId: number
      engine: string
      nnueNetwork: string | null
      depth: number
      seldepth: number | null
      nodes: number | null
      nps: number | null
      elapsedMs: number
      bestMove: string | null
      lines: EngineLine[]
    }
  | { event: 'completed'; requestId: number; analysis: Analysis }
  | { event: 'cancelled'; requestId: number }
  | { event: 'error'; requestId: number; message: string }

export type EngineStatusSnapshot = {
  backend: string
  sessionAlive: boolean
  engineName: string | null
  nnueNetwork: string | null
  executable: string | null
  pid: number | null
  activeRequestId: number | null
  activePriority: string | null
  searchesCompleted: number
  restarts: number
}

export type MoveClassification = 'best' | 'good' | 'inaccuracy' | 'mistake' | 'blunder' | 'incomplete'

export type CategoryCounts = {
  best: number
  good: number
  inaccuracy: number
  mistake: number
  blunder: number
  incomplete: number
}

export type EvalSnapshot = {
  whiteScore: EngineScore
  bound: 'upper' | 'lower' | null
  depth: number
  nodes: number | null
  wdlWhite: [number, number, number] | null
}

export type MoveAlternative = {
  rank: number
  moveUci: string
  moveSan: string
  pvUci: string[]
  pvSan: string
  whiteScore: EngineScore
  depth: number
  bound: 'upper' | 'lower' | null
  wdlWhite: [number, number, number] | null
}

export type PlyEvaluation = {
  ply: number
  side: 'white' | 'black'
  moveUci: string
  moveSan: string
  fenBefore: string
  fenAfter: string
  evalBefore: EvalSnapshot | null
  evalAfter: EvalSnapshot | null
  depthBefore: number | null
  depthAfter: number | null
  winPctBefore: number | null
  winPctAfter: number | null
  winPctLoss: number | null
  wdlExpectedBefore: number | null
  wdlExpectedAfter: number | null
  cpl: number | null
  accuracy: number | null
  classification: MoveClassification
  bestMoveUci: string | null
  alternatives: MoveAlternative[]
  reason: string
  isCritical: boolean
  lowConfidence: boolean
  budgetComparable: boolean
  clockSec: number | null
  timeSpentSec: number | null
}

export type GameMetricsSummary = {
  totalPlies: number
  evaluatedPlies: number
  coveragePct: number
  lowConfidencePlies: number
  whiteAccuracy: number | null
  blackAccuracy: number | null
  whiteAcpl: number | null
  blackAcpl: number | null
  whiteAcplSamples: number
  blackAcplSamples: number
  whiteCounts: CategoryCounts
  blackCounts: CategoryCounts
  criticalPlies: number[]
}

export type AnalysisBudget = {
  profileName: string
  depth: number
  timeMs: number
  nodes?: number | null
  multiPv: number
}

export type GameAnalysisDetail = {
  id: number
  gameId: number
  white: string
  black: string
  whiteElo: number | null
  blackElo: number | null
  result: string
  playedOn: string
  openingName: string
  eco: string
  timeControlRaw: string
  pgn: string
  engineName: string
  nnueNetwork: string | null
  algoVersion: string
  profileName: string
  budget: AnalysisBudget
  status: string
  summary: GameMetricsSummary
  elapsedMs: number
  totalNodes: number
  cacheHits: number
  errorMessage: string
  createdAtMs: number
  updatedAtMs: number
  moves: PlyEvaluation[]
}

export type AnalysisQueueJob = {
  id: number
  gameId: number
  white: string
  black: string
  playedOn: string
  profileName: string
  options: EngineOptions
  priorityScore: number
  status: 'queued' | 'running' | 'paused' | 'completed' | 'cancelled' | 'failed'
  currentPly: number
  totalPlies: number
  forceReprocess: boolean
  errorMessage: string
  createdAtMs: number
  updatedAtMs: number
}

export type CacheStats = {
  entries: number
  totalHits: number
  analyzedGames: number
}

export type QueueSnapshot = {
  paused: boolean
  interactivePreempted: boolean
  activeJobId: number | null
  activeGameId: number | null
  activePly: number
  activeTotalPlies: number
  jobs: AnalysisQueueJob[]
  cacheStats: CacheStats
  algoVersion: string
}

export type EnqueueAnalysisRequest = {
  gameIds: number[]
  profileName: string
  options: EngineOptions
  forceReprocess?: boolean
  prioritize?: boolean
}

export type IntelligenceQuery = {
  profileId?: number | null
  ownership?: 'personal' | 'all'
  modality?: string | null
  platform?: string | null
  playerColor?: 'white' | 'black' | null
  minRating?: number | null
  maxRating?: number | null
  opponent?: string | null
  opening?: string | null
  dateFrom?: string | null
  dateTo?: string | null
  phase?: 'opening' | 'middlegame' | 'endgame' | null
  clockAvailability?: 'all' | 'with_clocks' | 'without_clocks'
  recentGamesLimit?: number | null
}

export type DataQualitySummary = {
  totalMatchingGames: number
  analyzedGames: number
  compatibleGames: number
  partialAnalyses: number
  outdatedAnalyses: number
  analysisCoveragePct: number
  gamesWithClocks: number
  clockCoveragePct: number
  totalPlayerPlies: number
  evaluatedComparablePlies: number
  excludedLowConfidencePlies: number
  uncertaintyLevel: 'low' | 'medium' | 'high'
  uncertaintyNote: string
  crossPlatformRatingWarning: string | null
  algoVersion: string
  evalVersion: string
}

export type EvidenceItem = {
  gameId: number
  ply: number
  side: 'white' | 'black'
  phase: 'opening' | 'middlegame' | 'endgame'
  moveSan: string
  white: string
  black: string
  playedOn: string
  modality: string
  platform: string
  winPctLoss: number
  cpl: number | null
  confidence: number
  evidence: string
  fenBefore: string
  underTimePressure: boolean
}

export type PatternStats = {
  pattern: string
  label: string
  actionHint: string
  occurrences: number
  relevantOpportunities: number
  errorsPer100Moves: number
  errorsPerOpportunity: number | null
  shareOfErrorsPct: number
  avgWinLoss: number
  avgCpl: number | null
  totalWinLoss: number
  blunderCount: number
  avgConfidence: number
  recentOccurrences: number
  previousOccurrences: number
  evidences: EvidenceItem[]
}

export type PhasePerformance = {
  phase: 'opening' | 'middlegame' | 'endgame'
  label: string
  plies: number
  errors: number
  blunders: number
  errorsPer100Moves: number
  avgAccuracy: number | null
  avgWinLoss: number
  avgCpl: number | null
}

export type RateWithCi = {
  successes: number
  opportunities: number
  ratePct: number | null
  ci95Low: number | null
  ci95High: number | null
}

export type LongitudinalWindow = {
  label: string
  dateRange: string
  games: number
  plies: number
  avgAccuracy: number | null
  errorsPer100Moves: number
  avgCpl: number | null
  avgWinLoss: number
  conversionRatePct: number | null
  recoveryRatePct: number | null
}

export type SelfComparison = {
  available: boolean
  recentGames: number
  previousGames: number
  accuracyDelta: number | null
  errorsPer100Delta: number | null
  acplDelta: number | null
  conversionDelta: number | null
  recoveryDelta: number | null
  summary: string
}

export type ModalityBreakdown = {
  modality: string
  games: number
  plies: number
  avgAccuracy: number | null
  errorsPer100Moves: number
  avgWinLoss: number
}

export type PlatformBreakdown = {
  platform: string
  games: number
  plies: number
  avgAccuracy: number | null
  errorsPer100Moves: number
  avgPlayerRating: number | null
}

export type AggregatedIntelligence = {
  quality: DataQualitySummary
  totalErrors: number
  totalBlunders: number
  errorsPer100Moves: number
  avgAccuracy: number | null
  avgWinLossAllMoves: number
  avgCplAllMoves: number | null
  advantageConversion: RateWithCi
  recoveryRate: RateWithCi
  phasePerformance: PhasePerformance[]
  patterns: PatternStats[]
  longitudinalWindows: LongitudinalWindow[]
  selfComparison: SelfComparison
  modalityBreakdown: ModalityBreakdown[]
  platformBreakdown: PlatformBreakdown[]
}

export type PriorityBreakdown = {
  recurrence: number
  severity: number
  recency: number
  confidence: number
  improvementOpportunity: number
  sampleShrinkage: number
}

export type PriorityDiagnostic = {
  pattern: string
  label: string
  priorityScore: number
  reliabilityLabel: string
  occurrences: number
  relevantOpportunities: number
  errorsPer100Moves: number
  errorsPerOpportunity: number | null
  avgWinLoss: number
  avgCpl: number | null
  avgConfidence: number
  breakdown: PriorityBreakdown
  narrative: string
  actionHint: string
  evidences: EvidenceItem[]
}

export type StrengthItem = {
  area: string
  metricSummary: string
  sampleSize: number
  detail: string
}

export type PlayerIntelligenceReport = {
  aggregated: AggregatedIntelligence
  priorities: PriorityDiagnostic[]
  strengths: StrengthItem[]
}

export type OpeningEntry = {
  eco: string
  fullName: string
  openingName: string
  variation: string
  subvariation: string
  posKey: string
  pgn: string
  uciMoves: string[]
}

export type OpeningDatasetMetadata = {
  source: string
  commit: string
  license: string
  version: string
  entryCount: number
  uniquePositions: number
}

export type OpeningExplorerQuery = {
  fen: string
  repertoireId?: number | null
  profileId?: number | null
  ownership?: 'personal' | 'reference' | 'all'
  modality?: string | null
  platform?: string | null
  playerColor?: 'white' | 'black' | null
  dateFrom?: string | null
  dateTo?: string | null
}

export type OpeningContinuationStats = {
  moveUci: string
  moveSan: string
  nextPosKey: string
  games: number
  sharePct: number
  wins: number
  draws: number
  losses: number
  scorePct: number
  scoreCi: RateWithCi
  smallSampleWarning: string | null
  avgOpeningAccuracy: number | null
  avgWinLoss: number | null
  avgCpl: number | null
  avgOpponentRating: number | null
  opponentRatingNote: string | null
  isInRepertoire: boolean
  isRepertoirePreferred: boolean
  isDeviation: boolean
  recurrentErrors: number
}

export type ExplorerGameMatch = {
  gameId: number
  white: string
  black: string
  whiteElo: number | null
  blackElo: number | null
  result: string
  playedOn: string
  modality: string
  platform: string
  ownership: string
  playerColor: string | null
  eco: string
  openingName: string
  movePlayedSan: string
  plyReached: number
  analysisStatus: string
}

export type OpeningModalitySummary = {
  modality: string
  games: number
  wins: number
  draws: number
  losses: number
  scorePct: number
  avgOpeningAccuracy: number | null
}

export type StudyAlternativeAlert = {
  posKey: string
  fen: string
  eco: string
  openingName: string
  games: number
  errorCount: number
  avgWinLoss: number
  reason: string
  sampleGameId: number
  samplePly: number
}

export type OpeningExplorerResult = {
  posKey: string
  fen: string
  opening: OpeningEntry | null
  totalGames: number
  analyzedGames: number
  smallSampleWarning: string | null
  crossPlatformWarning: string | null
  continuations: OpeningContinuationStats[]
  modalityBreakdown: OpeningModalitySummary[]
  matchingGames: ExplorerGameMatch[]
  referenceGames: ExplorerGameMatch[]
  studyAlerts: StudyAlternativeAlert[]
  repertoirePreferredMoves: string[]
}

export type BoardMarking = {
  kind: 'square' | 'arrow'
  from: string
  to: string | null
  color: string
}

export type RepertoireSummary = {
  id: number
  profileId: number | null
  name: string
  color: 'white' | 'black'
  modalityScope?: 'all' | 'blitz' | 'rapid' | 'classical'
  description: string
  rootFen: string
  nodeCount: number
  edgeCount: number
  referenceCount: number
  createdAtMs: number
  updatedAtMs: number
}

export type RepertoireInput = {
  id?: number | null
  profileId?: number | null
  name: string
  color: 'white' | 'black'
  modalityScope?: 'all' | 'blitz' | 'rapid' | 'classical'
  description?: string
  rootFen?: string | null
}

export type RepertoireNode = {
  posKey: string
  fen: string
  comment: string
  markings: BoardMarking[]
  eco: string
  openingName: string
  inDegree: number
  isTransposition: boolean
}

export type RepertoireEdge = {
  id: number
  parentPosKey: string
  moveUci: string
  moveSan: string
  childPosKey: string
  isMainline: boolean
  isPreferred: boolean
  priorityOrder: number
  comment: string
  nag: string
}

export type RepertoireReferenceGame = {
  posKey: string
  gameId: number
  white: string
  black: string
  result: string
  playedOn: string
  eco: string
  note: string
}

export type RepertoireTree = {
  repertoire: RepertoireSummary
  rootPosKey: string
  nodes: RepertoireNode[]
  edges: RepertoireEdge[]
  referenceGames: RepertoireReferenceGame[]
}

export type RepertoireImportReport = {
  movesAdded: number
  transpositionsMerged: number
  commentsImported: number
}

export type ExpectedMoveOption = {
  moveUci: string
  moveSan: string
  note: string
}

export type FsrsIntervalPreview = {
  againDays: number
  hardDays: number
  goodDays: number
  easyDays: number
}

export type SrsCard = {
  id: number
  repertoireId: number | null
  posKey: string
  fen: string
  color: 'white' | 'black'
  expectedMoves: ExpectedMoveOption[]
  explanation: string
  sourceKind: 'repertoire' | 'opening_error'
  sourceGameId: number | null
  sourcePly: number | null
  eco: string
  openingName: string
  algoVersion: string
  state: 'new' | 'learning' | 'review' | 'relearning'
  stability: number
  difficulty: number
  elapsedDays: number
  scheduledDays: number
  reps: number
  lapses: number
  lastReviewMs: number | null
  dueMs: number
  isDue: boolean
  intervalPreview: FsrsIntervalPreview
}

export type SrsDeckSummary = {
  totalCards: number
  dueNow: number
  newCards: number
  learningCards: number
  reviewCards: number
  openingErrorCards: number
  reviewedToday: number
  retentionRatePct: number | null
  algoVersion: string
  cards: SrsCard[]
}

export type SubmitSrsReviewResult = {
  cardId: number
  correct: boolean
  matchedMoveSan: string | null
  expectedMoves: ExpectedMoveOption[]
  explanation: string
  schedule: {
    state: string
    stability: number
    difficulty: number
    retrievability: number
    scheduledDays: number
    reps: number
    lapses: number
  }
  nextDueMs: number
  algoVersion: string
}

export type SrsSyncCounts = {
  repertoireCardsSynced: number
  openingErrorCardsSynced: number
}

export const defaultSettings: Settings = {
  enginePath: null,
  theme: 'dark',
  syncOnStartup: false,
  analysisThreads: 2,
  analysisHashMb: 64,
  backgroundAnalysisThreads: 1,
}
export const desktopAvailable = isTauri()

export type TechnicalDiagnosticsView = {
  appVersion: string
  os: string
  arch: string
  sqliteSchemaVersion: number
  databaseBytes: number
  totalGames: number
  personalProfiles: number
  linkedAccounts: number
  analyzedGames: number
  booksInstalled: number
  tournamentsCount: number
  dueReviewsCount: number
  embeddedEngineAvailable: boolean
  engineConfigured: boolean
  engineBackend: string
  engineName: string | null
  privacyNotice: string
}

export type DashboardRatingRow = {
  platform: string
  modality: string
  latestRating: number
  gamesCount: number
}

export type DashboardOpeningRow = {
  eco: string
  name: string
  gamesCount: number
}

export type DashboardSnapshotView = {
  activeProfileName: string | null
  linkedAccountsCount: number
  personalGamesCount: number
  wins: number
  draws: number
  losses: number
  avgAccuracyPct: number | null
  analyzedGamesCount: number
  ratings: DashboardRatingRow[]
  topOpenings: DashboardOpeningRow[]
  dueReviewsTotal: number
  booksInstalled: number
  booksReadUnits: number
  eduCompletedLessons: number
  tournamentsCount: number
  nextTournamentName: string | null
  recommendedAction: string
}

export const desktop = {
  load: () => invoke<LocalData>('load_local'),
  getTechnicalDiagnostics: () => invoke<TechnicalDiagnosticsView>('get_technical_diagnostics'),
  loadDashboardSnapshot: () => invoke<DashboardSnapshotView>('load_dashboard_snapshot'),
  saveWorkspace: (workspace: Workspace) => invoke<void>('save_workspace', { workspace }),
  importCatalogGames: (games: GameInput[]) => invoke<ImportCounts>('import_catalog_games', { games }),
  listCatalogGames: (query: GameQuery) => invoke<GamePage>('list_catalog_games', { query }),
  loadCatalogGame: (id: number) => invoke<string>('load_catalog_game', { id }),
  deleteCatalogGame: (id: number) => invoke<void>('delete_catalog_game', { id }),
  loadStudioOverview: () => invoke<StudioOverview>('load_studio_overview'),
  listPlayerProfiles: () => invoke<PlayerProfile[]>('list_player_profiles'),
  savePlayerProfile: (profile: ProfileInput) => invoke<PlayerProfile>('save_player_profile', { profile }),
  deletePlayerProfile: (id: number) => invoke<void>('delete_player_profile', { id }),
  upsertPlayerAccount: (account: AccountInput) => invoke<PlayerAccount>('upsert_player_account', { account }),
  deletePlayerAccount: (id: number) => invoke<void>('delete_player_account', { id }),
  setGameOwnership: (gameId: number, ownership: GameOwnership, profileId?: number | null, playerColor?: PlayerColor | null) =>
    invoke<void>('set_game_ownership', { gameId, ownership, profileId: profileId ?? null, playerColor: playerColor ?? null }),
  listSyncRuns: (limit = 20) => invoke<SyncRunRecord[]>('list_sync_runs', { limit }),
  listRejectedSyncGames: (limit = 50) => invoke<RejectedSyncGame[]>('list_rejected_sync_games', { limit }),
  retryRejectedSyncGame: (id: number, game: GameInput | null) => invoke<boolean>('retry_rejected_sync_game', { id, game }),
  dismissRejectedSyncGame: (id: number) => invoke<void>('dismiss_rejected_sync_game', { id }),
  listDeletedTombstones: (limit = 50) => invoke<DeletedTombstone[]>('list_deleted_tombstones', { limit }),
  restoreDeletedTombstone: (platform: 'chesscom' | 'lichess', externalId: string, game: GameInput | null) =>
    invoke<boolean>('restore_deleted_tombstone', { platform, externalId, game }),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  analyze: (
    fen: string,
    options: EngineOptions,
    history?: PositionHistory,
    extras?: {
      requestId?: number
      newGame?: boolean
      onEvent?: (event: AnalysisStreamEvent) => void
    },
  ) => {
    const channel = new Channel<AnalysisStreamEvent>()
    if (extras?.onEvent) {
      channel.onmessage = extras.onEvent
    }
    const payload: Record<string, unknown> = {
      fen,
      options,
      updates: channel,
    }
    if (history?.moves.length) payload.history = history
    if (extras?.requestId != null) payload.requestId = extras.requestId
    if (extras?.newGame) payload.newGame = true
    return invoke<Analysis>('analyze_position', payload)
  },
  cancel: (requestId?: number) =>
    invoke<void>('cancel_analysis', requestId != null ? { requestId } : {}),
  engineStatus: () => invoke<EngineStatusSnapshot>('engine_status'),
  loadGameAnalysis: (gameId: number) => invoke<GameAnalysisDetail | null>('load_game_analysis', { gameId }),
  exportAnnotatedPgn: (gameId: number) => invoke<string>('export_annotated_pgn', { gameId }),
  enqueueAnalysisGames: (request: EnqueueAnalysisRequest) =>
    invoke<number>('enqueue_analysis_games', { request }),
  enqueueUnanalyzedGames: (profileName: string, options: EngineOptions, limit = 100) =>
    invoke<number>('enqueue_unanalyzed_games', { profileName, options, limit }),
  getAnalysisQueue: () => invoke<QueueSnapshot>('get_analysis_queue'),
  pauseAnalysisQueue: () => invoke<void>('pause_analysis_queue'),
  resumeAnalysisQueue: () => invoke<void>('resume_analysis_queue'),
  cancelAnalysisJob: (jobId: number) => invoke<void>('cancel_analysis_job', { jobId }),
  cancelAllAnalysisJobs: () => invoke<number>('cancel_all_analysis_jobs'),
  clearFinishedAnalysisJobs: () => invoke<number>('clear_finished_analysis_jobs'),
  clearPositionEvalCache: () => invoke<number>('clear_position_eval_cache'),
  loadPlayerIntelligence: (query: IntelligenceQuery) =>
    invoke<PlayerIntelligenceReport>('load_player_intelligence', { query }),
  reindexPlayerIntelligence: () => invoke<number>('reindex_player_intelligence'),
  getOpeningDatasetMetadata: () => invoke<OpeningDatasetMetadata>('get_opening_dataset_metadata'),
  exploreOpening: (query: OpeningExplorerQuery) =>
    invoke<OpeningExplorerResult>('explore_opening', { query }),
  listRepertoires: () => invoke<RepertoireSummary[]>('list_repertoires'),
  saveRepertoire: (input: RepertoireInput) => invoke<RepertoireSummary>('save_repertoire', { input }),
  deleteRepertoire: (id: number) => invoke<void>('delete_repertoire', { id }),
  loadRepertoireTree: (repertoireId: number) =>
    invoke<RepertoireTree>('load_repertoire_tree', { repertoireId }),
  addRepertoireMove: (request: {
    repertoireId: number
    parentFen: string
    moveUci: string
    comment?: string
    nag?: string
    isPreferred?: boolean
  }) => invoke<RepertoireEdge>('add_repertoire_move', { request }),
  removeRepertoireEdge: (repertoireId: number, edgeId: number) =>
    invoke<void>('remove_repertoire_edge', { repertoireId, edgeId }),
  promoteRepertoireEdge: (repertoireId: number, edgeId: number) =>
    invoke<void>('promote_repertoire_edge', { repertoireId, edgeId }),
  updateRepertoireEdge: (
    repertoireId: number,
    edgeId: number,
    comment: string,
    nag: string,
    isPreferred: boolean,
  ) => invoke<void>('update_repertoire_edge', { repertoireId, edgeId, comment, nag, isPreferred }),
  updateRepertoireNode: (
    repertoireId: number,
    posKey: string,
    comment: string,
    markings: BoardMarking[],
  ) => invoke<void>('update_repertoire_node', { repertoireId, posKey, comment, markings }),
  linkRepertoireReferenceGame: (repertoireId: number, posKey: string, gameId: number, note: string) =>
    invoke<void>('link_repertoire_reference_game', { repertoireId, posKey, gameId, note }),
  unlinkRepertoireReferenceGame: (repertoireId: number, posKey: string, gameId: number) =>
    invoke<void>('unlink_repertoire_reference_game', { repertoireId, posKey, gameId }),
  importRepertoirePgn: (repertoireId: number, pgn: string) =>
    invoke<RepertoireImportReport>('import_repertoire_pgn', { repertoireId, pgn }),
  exportRepertoirePgn: (repertoireId: number) =>
    invoke<string>('export_repertoire_pgn', { repertoireId }),
  syncSrsTrainingCards: (repertoireId?: number | null, profileId?: number | null) =>
    invoke<SrsSyncCounts>('sync_srs_training_cards', {
      repertoireId: repertoireId ?? null,
      profileId: profileId ?? null,
    }),
  listSrsDeck: (repertoireId?: number | null, sourceKind?: string | null, includeUpcoming = false) =>
    invoke<SrsDeckSummary>('list_srs_deck', {
      repertoireId: repertoireId ?? null,
      sourceKind: sourceKind ?? null,
      includeUpcoming,
    }),
  submitSrsReview: (request: {
    cardId: number
    playedMoveUci: string
    rating: number
    responseTimeMs: number
  }) => invoke<SubmitSrsReviewResult>('submit_srs_review', { request }),
  getAcademyOverview: () => invoke<AcademyOverview>('get_academy_overview'),
  listAcademyExercises: (query?: AcademyQuery) =>
    invoke<AcademyExercise[]>('list_academy_exercises', { query: query ?? {} }),
  importLichessPuzzlesFile: (filePath: string, filter?: LichessImportFilter) =>
    invoke<LichessImportReport>('import_lichess_puzzles_file', {
      filePath,
      filter: filter ?? {},
    }),
  importLichessPuzzlesText: (
    csvText: string,
    sourceName: string,
    filter?: LichessImportFilter,
  ) =>
    invoke<LichessImportReport>('import_lichess_puzzles_text', {
      csvText,
      sourceName,
      filter: filter ?? {},
    }),
  importLichessPuzzlesSubset: (filter?: LichessImportFilter) =>
    invoke<LichessImportReport>('import_lichess_puzzles_subset', {
      filter: filter ?? {},
    }),
  generateOwnGameExercises: (maxExercises = 100) =>
    invoke<ExerciseGenerationAudit>('generate_own_game_exercises', { maxExercises }),
  evaluateAcademyAttempt: (request: EvaluateAttemptRequest) =>
    invoke<EvaluateAttemptResult>('evaluate_academy_attempt', { request }),
  playEnginePracticeMove: (request: EnginePracticeMoveRequest) =>
    invoke<EnginePracticeMoveResponse>('play_engine_practice_move', { request }),
  choosePuzzleFile: () =>
    open({
      title: 'Selecionar base Lichess Puzzles (.csv ou .csv.zst)',
      filters: [{ name: 'Puzzles Lichess CC0', extensions: ['csv', 'zst'] }],
    }),
  getCoachProfile: () => invoke<CoachProfile>('get_coach_profile'),
  saveCoachProfile: (profile: CoachProfile) =>
    invoke<AdaptiveCoachPlan>('save_coach_profile', { profile }),
  generateAdaptiveCoachPlan: (triggerReason?: string) =>
    invoke<AdaptiveCoachPlan>('generate_adaptive_coach_plan', {
      triggerReason: triggerReason ?? 'manual_recalculate',
    }),
  getCoachReport: () => invoke<CoachEvolutionReport>('get_coach_report'),
  logCoachSession: (request: LogCoachSessionRequest) =>
    invoke<CoachSessionLogRow>('log_coach_session', { request }),
  exportPortableBackupJson: (passphrase?: string | null) =>
    invoke<BackupJsonExport>('export_portable_backup_json', {
      passphrase: passphrase?.trim() ? passphrase : null,
    }),
  exportPortableBackupToFile: (outputPath: string, passphrase?: string | null) =>
    invoke<BackupExportReport>('export_portable_backup_to_file', {
      outputPath,
      passphrase: passphrase?.trim() ? passphrase : null,
    }),
  inspectPortableBackupJson: (rawJson: string, passphrase?: string | null) =>
    invoke<BackupPreviewReport>('inspect_portable_backup_json', {
      rawJson,
      passphrase: passphrase?.trim() ? passphrase : null,
    }),
  inspectPortableBackupFile: (filePath: string, passphrase?: string | null) =>
    invoke<BackupPreviewReport>('inspect_portable_backup_file', {
      filePath,
      passphrase: passphrase?.trim() ? passphrase : null,
    }),
  applyPortableBackupJson: (rawJson: string, options: ApplyBackupOptions) =>
    invoke<BackupApplyReport>('apply_portable_backup_json', { rawJson, options }),
  applyPortableBackupFile: (filePath: string, options: ApplyBackupOptions) =>
    invoke<BackupApplyReport>('apply_portable_backup_file', { filePath, options }),
  chooseBackupSavePath: (defaultName?: string) =>
    save({
      title: 'Exportar backup portátil do ChessForge (.cfbackup)',
      defaultPath: defaultName,
      filters: [{ name: 'Backup Portátil ChessForge', extensions: ['cfbackup', 'json'] }],
    }),
  chooseBackupOpenPath: () =>
    open({
      title: 'Selecionar backup portátil do ChessForge (.cfbackup)',
      filters: [{ name: 'Backup Portátil ChessForge', extensions: ['cfbackup', 'json'] }],
    }),
  chooseSyzygyDirectory: () =>
    open({
      title: 'Selecionar pasta local de tablebases Syzygy (.rtbw / .rtbz)',
      directory: true,
    }),
  chooseReportSavePath: (defaultName: string, ext: string) =>
    save({
      title: 'Exportar relatório competitivo do ChessForge',
      defaultPath: defaultName,
      filters: [{ name: `Relatório (.${ext})`, extensions: [ext] }],
    }),
  getProIndexStatus: () => invoke<ProIndexStatus>('get_pro_index_status'),
  indexProDatabase: (batchLimit = 500) =>
    invoke<ProIndexReport>('index_pro_database', { batchLimit }),
  searchProDatabase: (query: ProSearchQuery) =>
    invoke<ProSearchResult>('search_pro_database', { query }),
  listTournaments: () => invoke<TournamentSummary[]>('list_tournaments'),
  saveTournament: (input: TournamentInput) =>
    invoke<TournamentDetail>('save_tournament', { input }),
  getTournamentDetail: (tournamentId: number) =>
    invoke<TournamentDetail>('get_tournament_detail', { tournamentId }),
  regenerateTournamentPrepPlan: (tournamentId: number) =>
    invoke<TournamentDetail>('regenerate_tournament_prep_plan', { tournamentId }),
  updateTournamentPrepItem: (request: {
    id: number
    completed: boolean
    completedMinutes?: number | null
  }) => invoke<TournamentDetail>('update_tournament_prep_item', { request }),
  saveTournamentRound: (input: TournamentRoundInput) =>
    invoke<TournamentDetail>('save_tournament_round', { input }),
  deleteTournament: (id: number) => invoke<void>('delete_tournament', { id }),
  listOpponents: () => invoke<OpponentProfile[]>('list_opponents'),
  saveOpponent: (input: OpponentInput) =>
    invoke<OpponentProfile>('save_opponent', { input }),
  deleteOpponent: (id: number) => invoke<void>('delete_opponent', { id }),
  importOpponentGames: (opponentId: number, games: GameInput[]) =>
    invoke<OpponentImportReport>('import_opponent_games', { opponentId, games }),
  generateOpponentPrepReport: (opponentId: number, modality?: string | null) =>
    invoke<OpponentPrepReport>('generate_opponent_prep_report', {
      opponentId,
      modality: modality ?? null,
    }),
  listConfiguredEngines: () => invoke<ConfiguredEngine[]>('list_configured_engines'),
  saveConfiguredEngine: (input: ConfiguredEngineInput) =>
    invoke<ConfiguredEngine>('save_configured_engine', { input }),
  deleteConfiguredEngine: (id: number) =>
    invoke<void>('delete_configured_engine', { id }),
  compareEnginesOnPosition: (request: CompareEnginesRequest) =>
    invoke<EngineComparisonReport>('compare_engines_on_position', { request }),
  playSparringMove: (request: SparringMoveRequest) =>
    invoke<SparringMoveResponse>('play_sparring_move', { request }),
  inspectSyzygyInventory: () => invoke<SyzygyInventory>('inspect_syzygy_inventory'),
  saveSyzygySettings: (settings: SyzygySettings) =>
    invoke<SyzygyInventory>('save_syzygy_settings', { settings }),
  probeSyzygyPosition: (fen: string, fiftyMoveRule?: boolean | null) =>
    invoke<SyzygyProbeResult>('probe_syzygy_position', {
      fen,
      fiftyMoveRule: fiftyMoveRule ?? null,
    }),
  generateCompetitiveReport: (request: ExportReportRequest) =>
    invoke<GeneratedReport>('generate_competitive_report', { request }),
  saveCompetitiveReportToFile: (request: ExportReportRequest, outputPath: string) =>
    invoke<GeneratedReport>('save_competitive_report_to_file', { request, outputPath }),
  listEduPackages: () => invoke<EduPackageSummary[]>('list_edu_packages'),
  validateEduPackageJson: (rawJson: string) =>
    invoke<EduValidationReport>('validate_edu_package_json', { rawJson }),
  importEduPackageJson: (rawJson: string) =>
    invoke<EduValidationReport>('import_edu_package_json', { rawJson }),
  installBuiltinOptionalEduPackage: (packageId: string) =>
    invoke<EduValidationReport>('install_builtin_optional_edu_package', { packageId }),
  uninstallEduPackage: (packageId: string) =>
    invoke<void>('uninstall_edu_package', { packageId }),
  exportEduPackageTemplateJson: (packageId: string) =>
    invoke<string>('export_edu_package_template_json', { packageId }),
  listEduCourses: (domain?: EduDomain | 'all' | null, level?: EduLevel | 'all' | null) =>
    invoke<EduCourseOverview[]>('list_edu_courses', {
      domain: domain ?? null,
      level: level ?? null,
    }),
  getEduLessonDetail: (lessonId: string) =>
    invoke<EduLessonDetail>('get_edu_lesson_detail', { lessonId }),
  markEduLessonRead: (lessonId: string) =>
    invoke<EduMasteryBreakdown>('mark_edu_lesson_read', { lessonId }),
  saveEduLessonNotes: (lessonId: string, notes: string) =>
    invoke<EduMasteryBreakdown>('save_edu_lesson_notes', { lessonId, notes }),
  submitEduActivityAttempt: (request: SubmitActivityAttemptRequest) =>
    invoke<SubmitActivityAttemptResult>('submit_edu_activity_attempt', { request }),
  listDueEduReviews: () => invoke<EduLessonOverview[]>('list_due_edu_reviews'),
  getDiagnosticQuestions: () => invoke<EduDiagnosticQuestion[]>('get_diagnostic_questions'),
  submitDiagnosticAssessment: (answers: EduDiagnosticAnswer[]) =>
    invoke<EduDiagnosticResult>('submit_diagnostic_assessment', { answers }),
  getLatestDiagnosticAssessment: () =>
    invoke<EduDiagnosticResult | null>('get_latest_diagnostic_assessment'),
  getTacticalAcademyOverview: (modality?: string | null) =>
    invoke<TacticalAcademyOverview>('get_tactical_academy_overview', {
      modality: modality ?? null,
    }),
  installOfflineTacticalPack: (packId: string) =>
    invoke<number>('install_offline_tactical_pack', { packId }),
  uninstallOfflineTacticalPack: (packId: string) =>
    invoke<number>('uninstall_offline_tactical_pack', { packId }),
  importTacticalLichessFileCancelable: (filePath: string, filter: LichessImportFilter) =>
    invoke<LichessImportReport>('import_tactical_lichess_file_cancelable', {
      filePath,
      filter,
    }),
  importTacticalLichessSubsetCancelable: (filter: LichessImportFilter) =>
    invoke<LichessImportReport>('import_tactical_lichess_subset_cancelable', { filter }),
  cancelTacticalImport: () => invoke<void>('cancel_tactical_import'),
  startTacticalSession: (request: StartTacticalSessionRequest) =>
    invoke<TacticalSessionDetail>('start_tactical_session', { request }),
  getTacticalSession: (sessionId: number) =>
    invoke<TacticalSessionDetail>('get_tactical_session', { sessionId }),
  submitTacticalSessionMove: (request: SubmitTacticalSessionMoveRequest) =>
    invoke<TacticalValidationOutcome>('submit_tactical_session_move', { request }),
  updateTacticalSessionStatus: (sessionId: number, status: 'active' | 'paused' | 'cancelled') =>
    invoke<TacticalSessionDetail>('update_tactical_session_status', { sessionId, status }),
  verifyTacticalAlternativeWithEngine: (exerciseId: number, candidateMoveUci: string) =>
    invoke<VerifyAlternativeWithEngineResult>('verify_tactical_alternative_with_engine', {
      exerciseId,
      candidateMoveUci,
    }),
  createRepetitionSet: (request: CreateRepetitionSetRequest) =>
    invoke<RepetitionSetSummary>('create_repetition_set', { request }),
  listRepetitionSets: () => invoke<RepetitionSetSummary[]>('list_repetition_sets'),
  startNextRepetitionCycle: (setId: number) =>
    invoke<RepetitionCycleDetail>('start_next_repetition_cycle', { setId }),
  getRepetitionCycleDetail: (cycleId: number) =>
    invoke<RepetitionCycleDetail>('get_repetition_cycle_detail', { cycleId }),
  submitRepetitionCycleAttempt: (request: SubmitRepetitionCycleAttemptRequest) =>
    invoke<SubmitRepetitionCycleAttemptResult>('submit_repetition_cycle_attempt', { request }),
  deleteRepetitionSet: (setId: number) => invoke<void>('delete_repetition_set', { setId }),
  computeTacticalPriorities: (modality?: string | null) =>
    invoke<TacticalPriorityTheme[]>('compute_tactical_priorities', {
      modality: modality ?? null,
    }),
  getOpeningAcademyOverview: () =>
    invoke<OpeningAcademyOverview>('get_opening_academy_overview'),
  getOpeningCourseDetail: (slug: string) =>
    invoke<OpeningCourseDetail>('get_opening_course_detail', { slug }),
  markOpeningLevelStudied: (slug: string, level: string) =>
    invoke<OpeningCourseProgressView>('mark_opening_level_studied', { slug, level }),
  saveOpeningCourseNotes: (slug: string, notes: string) =>
    invoke<OpeningCourseProgressView>('save_opening_course_notes', { slug, notes }),
  analyzeRepertoireVsRealGames: (repertoireId: number, generateSrsCards: boolean) =>
    invoke<RepertoireComparisonReport>('analyze_repertoire_vs_real_games', {
      repertoireId,
      generateSrsCards,
    }),
  nextOpeningPracticePrompt: (request: OpeningPracticeRequest) =>
    invoke<OpeningPracticePrompt>('next_opening_practice_prompt', { request }),
  submitOpeningPracticeMove: (request: SubmitOpeningPracticeMoveRequest) =>
    invoke<SubmitOpeningPracticeMoveResult>('submit_opening_practice_move', { request }),
  listOpeningEditorialItems: (openingSlug?: string | null) =>
    invoke<OpeningEditorialItem[]>('list_opening_editorial_items', {
      openingSlug: openingSlug ?? null,
    }),
  createOpeningEditorialItem: (request: CreateEditorialItemRequest) =>
    invoke<OpeningEditorialItem>('create_opening_editorial_item', { request }),
  autoValidateOpeningEditorialItem: (itemId: number) =>
    invoke<OpeningEditorialItem>('auto_validate_opening_editorial_item', { itemId }),
  checkOpeningEditorialItemWithStockfish: (itemId: number) =>
    invoke<OpeningEditorialItem>('check_opening_editorial_item_with_stockfish', { itemId }),
  transitionOpeningEditorialStatus: (
    itemId: number,
    nextStatus: string,
    reviewerNote: string,
  ) =>
    invoke<OpeningEditorialItem>('transition_opening_editorial_status', {
      itemId,
      nextStatus,
      reviewerNote,
    }),
  getEndgameAcademyOverview: () =>
    invoke<EndgameAcademyOverview>('get_endgame_academy_overview'),
  getEndgameModuleDetail: (slug: string) =>
    invoke<EndgameModuleDetail>('get_endgame_module_detail', { slug }),
  completeEndgameStudyStep: (slug: string, stepKind: 'demo' | 'interactive' | 'vs_engine') =>
    invoke<EndgameModuleProgressView>('complete_endgame_study_step', { slug, stepKind }),
  saveEndgameNotes: (slug: string, notes: string) =>
    invoke<EndgameModuleProgressView>('save_endgame_notes', { slug, notes }),
  startEndgameSession: (request: StartEndgameSessionRequest) =>
    invoke<EndgameSessionDetail>('start_endgame_session', { request }),
  getEndgameSession: (sessionId: number) =>
    invoke<EndgameSessionDetail>('get_endgame_session', { sessionId }),
  submitEndgameMove: (request: SubmitEndgameMoveRequest) =>
    invoke<EndgameMoveEvaluation>('submit_endgame_move', { request }),
  playEndgameVsEngineMove: (request: PlayEndgameVsEngineRequest) =>
    invoke<PlayEndgameVsEngineResponse>('play_endgame_vs_engine_move', { request }),
  analyzePlayerEndgames: (autoGenerateExercises: boolean) =>
    invoke<PlayerEndgameDiagnosticReport>('analyze_player_endgames', { autoGenerateExercises }),
  getStrategyAcademyOverview: () =>
    invoke<StrategyAcademyOverview>('get_strategy_academy_overview'),
  getStrategyConceptDetail: (slug: string) =>
    invoke<StrategyConceptDetail>('get_strategy_concept_detail', { slug }),
  completeStrategyStep: (slug: string, stepKind: 'lesson' | 'model_game') =>
    invoke<StrategyConceptProgressView>('complete_strategy_step', { slug, stepKind }),
  saveStrategyNotes: (slug: string, notes: string) =>
    invoke<StrategyConceptProgressView>('save_strategy_notes', { slug, notes }),
  listCalculationExercises: (category?: string | null) =>
    invoke<CalculationExerciseItem[]>('list_calculation_exercises', {
      category: category ?? null,
    }),
  submitCalculationProposal: (request: SubmitCalculationProposalRequest) =>
    invoke<CalculationProposalResult>('submit_calculation_proposal', { request }),
  submitGuessMove: (request: SubmitGuessMoveRequest) =>
    invoke<GuessMoveResult>('submit_guess_move', { request }),
  analyzePlayerStrategyIntegration: () =>
    invoke<StrategyPlayerIntegrationReport>('analyze_player_strategy_integration'),
  searchLibraryOverview: (request: LibrarySearchRequest) =>
    invoke<LibraryOverview>('search_library_overview', { request }),
  getLibraryGameDetail: (gameId: string) =>
    invoke<LibraryGameDetail>('get_library_game_detail', { gameId }),
  toggleLibraryFavorite: (itemKind: string, itemId: string) =>
    invoke<boolean>('toggle_library_favorite', { itemKind, itemId }),
  updateLibraryProgress: (request: UpdateLibraryProgressRequest) =>
    invoke<LibraryStudyProgressView>('update_library_progress', { request }),
  addLibraryComment: (request: AddLibraryCommentRequest) =>
    invoke<LibraryCommentView>('add_library_comment', { request }),
  submitLibraryGuessMove: (request: LibraryGuessMoveRequest) =>
    invoke<LibraryGuessMoveResult>('submit_library_guess_move', { request }),
  exportLibraryGamePgn: (gameId: string) =>
    invoke<string>('export_library_game_pgn', { gameId }),
  importPrivatePdf: (request: ImportPrivatePdfRequest) =>
    invoke<PrivatePdfView>('import_private_pdf', { request }),
  listPrivatePdfs: () => invoke<PrivatePdfView[]>('list_private_pdfs'),
  readPrivatePdfBase64: (pdfId: string) =>
    invoke<string>('read_private_pdf_base64', { pdfId }),
  updatePrivatePdfState: (request: UpdatePrivatePdfStateRequest) =>
    invoke<PrivatePdfView>('update_private_pdf_state', { request }),
  addPrivatePdfLink: (request: AddPrivatePdfLinkRequest) =>
    invoke<PrivatePdfView>('add_private_pdf_link', { request }),
  deletePrivatePdf: (pdfId: string) => invoke<void>('delete_private_pdf', { pdfId }),
  convertChessNotation: (request: ConvertChessNotationRequest) =>
    invoke<NotationConversionView>('convert_chess_notation', { request }),
  approveNotationConversion: (
    conversionId: number,
    editedPgn: string,
    reviewerNotes: string,
  ) =>
    invoke<NotationConversionView>('approve_notation_conversion', {
      conversionId,
      editedPgn,
      reviewerNotes,
    }),
  importEditorialPgnBatch: (input: EditorialManifestInput) =>
    invoke<EditorialBatchImportReport>('import_editorial_pgn_batch', { input }),
  listEditorialPackages: () => invoke<EditorialPackageView[]>('list_editorial_packages'),
  publishEditorialPackage: (packageId: string) =>
    invoke<EditorialPackageView>('publish_editorial_package', { packageId }),
  listBooksShelfOverview: (filter: BooksShelfFilter = {}) =>
    invoke<BooksShelfOverview>('list_books_shelf_overview', { filter }),
  getBookDetail: (bookId: string) => invoke<BookDetailView>('get_book_detail', { bookId }),
  toggleBookFavorite: (bookId: string) =>
    invoke<boolean>('toggle_book_favorite', { bookId }),
  setBookInstalled: (bookId: string, installed: boolean) =>
    invoke<BookSummaryView>('set_book_installed', { bookId, installed }),
  exportDemoBookPackJson: (bookId?: string | null) =>
    invoke<string>('export_demo_book_pack_json', { bookId: bookId ?? null }),
  importBookPackJson: (rawJson: string) =>
    invoke<BookImportJobView>('import_book_pack_json', { rawJson }),
  saveBookCheckpoint: (req: SaveBookCheckpointRequest) =>
    invoke<BookProgressView>('save_book_checkpoint', { req }),
  addBookAnnotation: (req: AddBookAnnotationRequest) =>
    invoke<BookAnnotationView>('add_book_annotation', { req }),
  linkBookPdfAndPage: (req: LinkBookPdfAndPageRequest) =>
    invoke<BookPageReferenceView>('link_book_pdf_and_page', { req }),
  submitBookAttempt: (req: SubmitBookAttemptRequest) =>
    invoke<SubmitBookAttemptResult>('submit_book_attempt', { req }),
  listBookReviewQueue: (bookId?: string | null) =>
    invoke<BookReviewItemView[]>('list_book_review_queue', { bookId: bookId ?? null }),
  getOnboardingState: (profileKey?: number | null) =>
    invoke<OnboardingStateView>('get_onboarding_state', { profileKey: profileKey ?? null }),
  saveOnboardingDraft: (req: SaveOnboardingDraftRequest) =>
    invoke<OnboardingStateView>('save_onboarding_draft', { req }),
  completeOnboarding: (req: CompleteOnboardingRequest) =>
    invoke<OnboardingStateView>('complete_onboarding', { req }),
  skipOnboarding: (profileKey?: number | null) =>
    invoke<OnboardingStateView>('skip_onboarding', { profileKey: profileKey ?? null }),
  addRatingEntry: (input: RatingEntryInput) =>
    invoke<PlayerRatingEntry>('add_rating_entry', { input }),
  listRatingHistory: (profileKey?: number | null) =>
    invoke<PlayerRatingEntry[]>('list_rating_history', { profileKey: profileKey ?? null }),
  saveTrainingGoal: (input: TrainingGoalInput) =>
    invoke<TrainingGoalEntry>('save_training_goal', { input }),
  deleteTrainingGoal: (goalId: number) =>
    invoke<void>('delete_training_goal', { goalId }),
  saveTrainingAvailability: (days: DayAvailabilityEntry[], profileKey?: number | null) =>
    invoke<DayAvailabilityEntry[]>('save_training_availability', {
      profileKey: profileKey ?? null,
      days,
    }),
  getTodayWorkout: (profileKey?: number | null, dateYmd?: string | null) =>
    invoke<TodayWorkoutView>('get_today_workout', {
      profileKey: profileKey ?? null,
      dateYmd: dateYmd ?? null,
    }),
  updateDailyTask: (req: UpdateDailyTaskRequest) =>
    invoke<TodayWorkoutView>('update_daily_task', { req }),
  getEvolutionOverview: (profileKey?: number | null) =>
    invoke<EvolutionOverviewView>('get_evolution_overview', { profileKey: profileKey ?? null }),
  chooseStockfish: () => open({ title: 'Selecionar Stockfish', filters: [{ name: 'Executável Windows', extensions: ['exe'] }] }),
}

// ============================================================================
// ChessForge Academy & Adaptive Coach Types
// ============================================================================

export type AcademyEquivalentMove = {
  moveUci: string
  moveSan: string
  winPctDiff: number
  note: string
}

export type AcademyExercise = {
  id: number
  externalKey: string
  sourceKind: 'lichess_cc0' | 'own_game' | 'original_curriculum' | string
  sourceAttribution: string
  sourceLicense: string
  sourceUrl: string
  sourceGameId: number | null
  sourcePly: number | null
  title: string
  promptFen: string
  setupFen: string
  setupMoveUci: string
  setupMoveSan: string
  posKey: string
  playerColor: 'white' | 'black' | string
  solutionUci: string[]
  solutionSan: string[]
  equivalentFirstMoves: AcademyEquivalentMove[]
  category:
    | 'tactics'
    | 'calculation'
    | 'endgame'
    | 'defense'
    | 'advantage_conversion'
    | 'opening'
    | 'own_game_review'
    | string
  phase: 'Opening' | 'Middlegame' | 'Endgame' | string
  themes: string[]
  errorPattern: string
  endgameType: string
  openingEco: string
  openingTags: string
  difficultyRating: number
  popularity: number
  pedagogicalScore: number
  priorityScore: number
  objective: string
  explanation: string
  hintText: string
  srsState: string
  srsStability: number
  srsDifficulty: number
  srsReps: number
  srsLapses: number
  srsDueAtMs: number
  srsScheduledDays: number
  isDue: boolean
  srsAlgoVersion: string
}

export type DidacticGuide = {
  slug: string
  pillar: string
  title: string
  summary: string
  checklist: string[]
  attribution: string
  license: string
}

export type AcademyOverview = {
  dataset: {
    sourceUrl: string
    downloadUrl: string
    license: string
    format: string
    notes: string
    localLichessCount: number
    localOwnGameCount: number
    localCurriculumCount: number
    dueReviewsCount: number
  }
  categories: {
    category: string
    total: number
    due: number
    solvedRatePct: number | null
    avgRetentionPct: number | null
  }[]
  totalExercises: number
  totalAttempts: number
  solvedAttempts: number
  solveRatePct: number | null
  avgElapsedSec: number | null
  avgRetentionPct: number | null
  guides: DidacticGuide[]
  recentImports: {
    id: number
    sourceMode: string
    sourceRef: string
    datasetVersion: string
    scannedRows: number
    importedRows: number
    skippedRows: number
    invalidRows: number
    status: string
    finishedAtMs: number
  }[]
}

export type AcademyQuery = {
  category?: string | null
  theme?: string | null
  minRating?: number | null
  maxRating?: number | null
  phase?: string | null
  errorPattern?: string | null
  openingQuery?: string | null
  endgameType?: string | null
  sourceKind?: string | null
  onlyDue?: boolean | null
  minPriority?: number | null
  sortBy?: string | null
  limit?: number | null
}

export type LichessImportFilter = {
  minRating?: number | null
  maxRating?: number | null
  themes?: string[]
  minPopularity?: number | null
  phase?: string | null
  openingFilter?: string | null
  maxPuzzles?: number
  maxScanRows?: number
}

export type LichessImportReport = {
  runId: number
  sourceMode: string
  sourceRef: string
  datasetVersion: string
  scannedRows: number
  importedRows: number
  skippedRows: number
  invalidRows: number
  status: string
  license: string
  attribution: string
}

export type ExerciseGenerationAudit = {
  candidatesScanned: number
  generatedOrUpdated: number
  rejectedIllegalOrTerminal: number
  rejectedLowStockfishQuality: number
  rejectedNoRelevantSolution: number
  rejectedAmbiguousObjective: number
  rejectedLowPedagogicalValue: number
}

export type EvaluateAttemptRequest = {
  exerciseId: number
  mode: string
  playedMovesUci: string[]
  hintsUsed?: number
  attemptsCount?: number
  elapsedMs?: number
  explicitRating?: number | null
}

export type EvaluateAttemptResult = {
  exerciseId: number
  solved: boolean
  usedEquivalentAlt: boolean
  matchedMoveSan: string
  feedback: string
  expectedLineSan: string[]
  equivalentAlternatives: AcademyEquivalentMove[]
  fsrsRating: number
  nextState: string
  nextStability: number
  nextDifficulty: number
  retrievabilityBefore: number
  scheduledDays: number
  nextDueAtMs: number
  preview: FsrsIntervalPreview
  algoVersion: string
}

export type EnginePracticeMoveRequest = {
  startFen: string
  historyUci: string[]
  userMoveUci?: string | null
  level?: number
}

export type EnginePracticeMoveResponse = {
  fenAfterUser: string
  userMoveSan: string | null
  engineMoveUci: string | null
  engineMoveSan: string | null
  fenAfterEngine: string
  historyUci: string[]
  gameStatus: 'ongoing' | 'checkmate_user_won' | 'checkmate_engine_won' | 'draw' | string
  evalCp: number | null
  evalMate: number | null
  engineName: string
  feedback: string
}

export type StudyPreferences = {
  tactics: number
  calculation: number
  opening: number
  middlegame: number
  endgame: number
  review: number
}

export type CoachProfile = {
  dailyMinutes: number
  trainingDays: string[]
  primaryModality: 'Classical' | 'Rapid' | 'Blitz' | string
  chessGoal: string
  nextTournamentName: string
  nextTournamentDate: string
  studyPreferences: StudyPreferences
  weeklyExerciseGoal: number
  weeklyReviewGamesGoal: number
  weeklySrsGoal: number
  updatedAtMs: number
}

export type PillarAllocation = {
  pillar: string
  label: string
  sharePct: number
  dailyMinutes: number
  weeklyMinutes: number
  diagnosticSignal: number
  backlogSignal: number
  tournamentAdjustment: number
  preferenceWeight: number
  reason: string
}

export type DailyRoutineBlock = {
  order: number
  pillar: string
  title: string
  minutes: number
  actionDescription: string
  targetView: string
  targetCategory: string | null
}

export type WeeklyDayPlan = {
  dayCode: string
  dayLabel: string
  totalMinutes: number
  focus: string
  blocks: DailyRoutineBlock[]
}

export type MonthlyMilestone = {
  weekNumber: number
  focusTitle: string
  objective: string
  measurableTarget: string
}

export type AdaptiveCoachPlan = {
  id: number
  planVersion: string
  generatedAtMs: number
  triggerReason: string
  dailyMinutes: number
  trainingDaysCount: number
  primaryModality: string
  daysToTournament: number | null
  disclaimer: string
  allocations: PillarAllocation[]
  dailyRoutine: DailyRoutineBlock[]
  weeklyRoutine: WeeklyDayPlan[]
  monthlyMilestones: MonthlyMilestone[]
  rationale: string[]
  signals: {
    analyzedGames: number
    unanalyzedPersonalGames: number
    dueOpeningSrs: number
    dueAcademyReviews: number
    recentAttempts7d: number
    recentSolveRate7d: number | null
    topWeaknesses: string[]
    daysToTournament: number | null
  }
}

export type LogCoachSessionRequest = {
  planId?: number | null
  dateYmd?: string | null
  blockPillar: string
  title: string
  plannedMinutes: number
  completedMinutes: number
  completed?: boolean
  notes?: string
}

export type CoachSessionLogRow = {
  id: number
  planId: number | null
  dateYmd: string
  blockPillar: string
  title: string
  plannedMinutes: number
  completedMinutes: number
  completed: boolean
  notes: string
  loggedAtMs: number
}

export type CoachEvolutionReport = {
  profile: CoachProfile
  activePlan: AdaptiveCoachPlan
  planHistoryCount: number
  adherence7dPct: number | null
  plannedMinutes7d: number
  completedMinutes7d: number
  exercisesSolved7d: number
  srsReviews7d: number
  gamesAnalyzed7d: number
  weeklyExerciseProgressPct: number
  weeklySrsProgressPct: number
  weeklyGamesProgressPct: number
  recentSessions: CoachSessionLogRow[]
  adaptationNotices: string[]
}

export type BackupMode = 'import' | 'merge' | 'restore'

export type BackupRecordCounts = {
  profiles: number
  accounts: number
  games: number
  gameSources: number
  tombstones: number
  analyses: number
  moveAnalyses: number
  intelligenceTags: number
  repertoires: number
  repertoireNodes: number
  repertoireEdges: number
  srsCards: number
  srsReviewLogs: number
  academyExercises: number
  academyAttempts: number
  coachPlans: number
  coachSessions: number
  bookProgressItems?: number
  bookAnnotations?: number
  bookAttempts?: number
  bookReviews?: number
}

export type BackupManifest = {
  formatVersion: string
  appVersion: string
  schemaVersion: number
  minCompatibleSchema: number
  sourcePlatform: string
  createdAtMs: number
  encrypted: boolean
  kdf: string | null
  cipher: string | null
  saltB64: string | null
  nonceB64: string | null
  payloadSha256: string
  payloadBytes: number
  recordCounts: BackupRecordCounts
  excludedFields: string[]
}

export type BackupExportReport = {
  formatVersion: string
  schemaVersion: number
  encrypted: boolean
  payloadSha256: string
  fileBytes: number
  outputPath: string | null
  recordCounts: BackupRecordCounts
  excludedFields: string[]
}

export type BackupJsonExport = {
  json: string
  report: BackupExportReport
}

export type BackupPreviewReport = {
  manifest: BackupManifest
  checksumVerified: boolean
  schemaCompatible: boolean
  requiresPassphrase: boolean
  requiresConfirmation: boolean
  newGames: number
  duplicateGames: number
  newRepertoires: number
  overlappingRepertoires: number
  newExercises: number
  overlappingExercises: number
  existingLocalGames: number
  warnings: string[]
}

export type ApplyBackupOptions = {
  mode: BackupMode
  passphrase?: string | null
  applyPreferences?: boolean
  confirmed: boolean
}

export type BackupApplyReport = {
  mode: BackupMode
  profilesAdded: number
  accountsAdded: number
  gamesAdded: number
  gamesSkippedDuplicate: number
  gamesMerged: number
  analysesApplied: number
  repertoiresApplied: number
  srsCardsApplied: number
  srsLogsAdded: number
  exercisesApplied: number
  attemptsAdded: number
  coachItemsApplied: number
  conflictsResolved: number
  preferencesApplied: boolean
  enginePathPreserved: boolean
  safetySnapshotCreated: boolean
}

// ============================================================================
// Preparação Competitiva Pro (Banco FTS5/Posicional, Torneios, Adversários,
// Multi-Engine UCI, Tablebases Syzygy e Relatórios Exportáveis)
// ============================================================================

export type ProIndexStatus = {
  totalGames: number
  indexedGames: number
  pendingGames: number
  totalPositionsIndexed: number
  fts5Enabled: boolean
  fts5Rows: number
  indexVersion: number
}

export type ProIndexReport = {
  newlyIndexedGames: number
  newlyIndexedPositions: number
  skippedInvalidGames: number
  remainingGames: number
  elapsedMs: number
  fts5Enabled: boolean
}

export type ProSearchQuery = {
  exactFen?: string | null
  pawnStructureFen?: string | null
  moveSequence?: string | null
  moveSequenceMode?: 'prefix' | 'subsequence'
  openingQuery?: string | null
  textQuery?: string | null
  player?: string | null
  playerColor?: 'any' | 'white' | 'black'
  modality?: string | null
  dateFrom?: string | null
  dateTo?: string | null
  minRating?: number | null
  maxRating?: number | null
  ownership?: 'all' | 'personal' | 'opponent' | 'reference'
  limit?: number
  cursorGameId?: number | null
}

export type ProSearchHit = {
  gameId: number
  white: string
  black: string
  whiteElo: number | null
  blackElo: number | null
  result: string
  playedOn: string
  event: string
  modality: string
  timeControl: string
  eco: string
  openingName: string
  ownership: string
  plyCount: number
  matchedPly: number | null
}

export type ProSearchResult = {
  items: ProSearchHit[]
  totalMatches: number
  hasMore: boolean
  nextCursor: number | null
  elapsedMs: number
  usedFts5: boolean
  usedPositionHash: boolean
  usedPawnHash: boolean
  usedMoveSequence: boolean
  collisionVerified: boolean
}

export type TournamentInput = {
  id?: number | null
  name: string
  startDate: string
  endDate?: string
  modality?: string
  objectives?: string
  roundsCount?: number
  dailyTrainingMinutes?: number
  status?: 'upcoming' | 'active' | 'completed'
  notes?: string
}

export type TournamentSummary = {
  id: number
  name: string
  startDate: string
  endDate: string
  modality: string
  objectives: string
  roundsCount: number
  dailyTrainingMinutes: number
  status: string
  notes: string
  prepTotalItems: number
  prepCompletedItems: number
  prepCompletionPct: number
  reviewedRounds: number
  updatedAtMs: number
}

export type TournamentPrepItem = {
  id: number
  tournamentId: number
  category: string
  title: string
  description: string
  targetMinutes: number
  completedMinutes: number
  completed: boolean
  priority: number
  evidenceNote: string
  updatedAtMs: number
}

export type TournamentRound = {
  id: number
  tournamentId: number
  roundNumber: number
  opponentName: string
  opponentRating: number | null
  playerColor: string
  result: string
  gameId: number | null
  timeManagementNote: string
  postRoundReview: string
  keyTakeaways: string
  reviewed: boolean
  updatedAtMs: number
}

export type TournamentRoundInput = {
  tournamentId: number
  roundNumber: number
  opponentName?: string
  opponentRating?: number | null
  playerColor?: 'white' | 'black'
  result?: string
  gameId?: number | null
  timeManagementNote?: string
  postRoundReview?: string
  keyTakeaways?: string
  reviewed?: boolean
}

export type TournamentDetail = {
  tournament: TournamentSummary
  prepItems: TournamentPrepItem[]
  rounds: TournamentRound[]
  targetMinutesTotal: number
  completedMinutesTotal: number
  studyOnlyDisclaimer: string
}

export type OpponentInput = {
  id?: number | null
  displayName: string
  platform?: 'manual' | 'chesscom' | 'lichess'
  username?: string
  notes?: string
}

export type OpponentProfile = {
  id: number
  displayName: string
  platform: string
  username: string
  notes: string
  linkedGamesCount: number
  updatedAtMs: number
}

export type OpponentImportReport = {
  opponentId: number
  gamesImportedAsOpponent: number
  gamesLinked: number
  duplicatesLinked: number
  isolatedFromPersonalStats: boolean
}

export type OpponentOpeningStat = {
  eco: string
  openingName: string
  variation: string
  games: number
  sharePct: number
  wins: number
  draws: number
  losses: number
  scorePct: number
  scoreCiLow: number
  scoreCiHigh: number
  smallSampleWarning: string | null
  evidenceGameIds: number[]
}

export type OpponentDeviationObservation = {
  color: string
  eco: string
  openingName: string
  earlySequenceSan: string
  frequency: number
  sharePct: number
  note: string
  evidenceGameIds: number[]
}

export type OpponentPatternObservation = {
  label: string
  category: string
  sampleSize: number
  ratePct: number | null
  summary: string
  evidenceGameIds: number[]
}

export type OpponentModalityBreakdown = {
  modality: string
  games: number
  whiteGames: number
  blackGames: number
  scorePct: number
  avgPlyCount: number
}

export type OpponentPrepReport = {
  opponent: OpponentProfile
  modalityFilter: string
  totalGames: number
  analyzedGames: number
  whiteGames: number
  blackGames: number
  whiteScorePct: number
  blackScorePct: number
  avgPlyCount: number
  endgameReachPct: number
  modalities: OpponentModalityBreakdown[]
  whiteRepertoire: OpponentOpeningStat[]
  blackRepertoire: OpponentOpeningStat[]
  recurrentDeviations: OpponentDeviationObservation[]
  observablePatterns: OpponentPatternObservation[]
  sampleWarning: string | null
  uncertaintyDisclaimer: string
  isolatedFromPersonalStats: boolean
}

export type ConfiguredEngineInput = {
  id?: number | null
  name: string
  executablePath: string
  resourceProfile?: 'leve' | 'equilibrado' | 'profundo'
  threads?: number
  hashMb?: number
  limitStrength?: boolean
  uciElo?: number | null
  skillLevel?: number | null
  isPrimary?: boolean
  notes?: string
}

export type ConfiguredEngine = {
  id: number
  name: string
  executablePath: string
  resourceProfile: string
  threads: number
  hashMb: number
  limitStrength: boolean
  uciElo: number | null
  skillLevel: number | null
  isPrimary: boolean
  notes: string
  executableExists: boolean
  updatedAtMs: number
}

export type CompareEnginesRequest = {
  fen: string
  history?: PositionHistory | null
  engineIds: number[]
  depth?: number
  timeMs?: number
  multiPv?: number
}

export type EngineComparisonEntry = {
  engineId: number
  engineLabel: string
  engineUciName: string
  resourceProfile: string
  bestMove: string | null
  depth: number
  nodes: number | null
  nps: number | null
  tbHits: number | null
  elapsedMs: number
  score: EngineScore | null
  wdl: [number, number, number] | null
  lines: EngineLine[]
  error: string | null
}

export type EngineComparisonReport = {
  fen: string
  entries: EngineComparisonEntry[]
  consensusBestMove: string | null
  maxCpSpread: number | null
  summary: string
  studyOnlyNotice: string
}

export type SparringMoveRequest = {
  engineId?: number | null
  fen: string
  history?: PositionHistory | null
  limitStrength?: boolean
  uciElo?: number | null
  skillLevel?: number | null
  timeMs?: number
}

export type SparringMoveResponse = {
  engineName: string
  moveUci: string
  nextFen: string
  appliedElo: number | null
  appliedSkillLevel: number | null
  elapsedMs: number
  evalScore: EngineScore | null
  studyOnlyNotice: string
}

export type SyzygySettings = {
  paths: string[]
  probeLimit: number
  fiftyMoveRule: boolean
}

export type SyzygyPackPreset = {
  id: string
  label: string
  maxPieces: number
  approxSize: string
  recommendedFor: string
}

export type SyzygyInventory = {
  settings: SyzygySettings
  validWdlFiles: number
  validDtzFiles: number
  invalidFiles: number
  missingDtzCompanions: number
  maxPiecesInstalled: number
  piecesBreakdown: Record<string, number>
  totalBytes: number
  installedSignatures: string[]
  recommendedPacks: SyzygyPackPreset[]
  licensingNote: string
}

export type SyzygyWdl = 'win' | 'cursed_win' | 'draw' | 'blessed_loss' | 'loss' | 'unknown'

export type SyzygyMoveCandidate = {
  moveUci: string
  wdlAfter: SyzygyWdl
  zeroesFiftyMoveClock: boolean
  isCheckmate: boolean
  note: string
}

export type SyzygyProbeResult = {
  fen: string
  materialSignature: string
  pieceCount: number
  castlingRightsPresent: boolean
  halfmoveClock: number
  fiftyMoveRuleEnabled: boolean
  fiftyMoveRuleApplies: boolean
  wdl: SyzygyWdl
  dtz: number | null
  mateInMoves: number | null
  localTableAvailable: boolean
  probeSource: string
  tbHits: number | null
  bestMoves: SyzygyMoveCandidate[]
  explanation: string
}

export type ExportReportRequest = {
  reportKind:
    | 'competitive_performance'
    | 'openings'
    | 'evolution'
    | 'weaknesses'
    | 'study_plan'
    | 'tournament_prep'
    | 'opponent_prep'
  format?: 'markdown' | 'html' | 'json'
  modality?: string | null
  dateFrom?: string | null
  dateTo?: string | null
  profileId?: number | null
  tournamentId?: number | null
  opponentId?: number | null
}

export type ReportMetadata = {
  reportKind: string
  title: string
  generatedAtIso: string
  filtersSummary: string
  totalGamesInScope: number
  analyzedGamesInScope: number
  analysisCoveragePct: number
  methodology: string
  dataSource: string
  fairPlayNotice: string
}

export type GeneratedReport = {
  metadata: ReportMetadata
  format: string
  suggestedFilename: string
  mimeType: string
  content: string
}

// ============================================================================
// Plataforma Educacional Profissional & Pacotes Curriculares (cf-edu-pack-v1)
// ============================================================================

export type EduLevel = 'basic' | 'intermediate' | 'advanced' | 'competitive' | 'specialist'

export type EduDomain = 'tactics' | 'openings' | 'middlegame' | 'endgames' | 'tournaments'

export type EduActivityKind =
  | 'theory_lesson'
  | 'interactive_demo'
  | 'move_choice'
  | 'threat_identification'
  | 'variant_calculation'
  | 'position_evaluation'
  | 'strategic_plan'
  | 'repertoire_drill'
  | 'annotated_game'
  | 'engine_practice'
  | 'mastery_exam'
  | 'error_review'

export type EduReference = {
  title: string
  author: string
  year: string
  note: string
}

export type EduDiagram = {
  title: string
  fen: string
  caption: string
  arrows: string[]
  highlights: string[]
}

export type EduExampleGame = {
  title: string
  pgn: string
  commentary: string
  sourceNote: string
}

export type EduVariantNode = {
  label: string
  fen: string
  moveUci: string
  moveSan: string
  note: string
}

export type EduChoiceOption = {
  id: string
  label: string
  rationale: string
}

export type EduActivity = {
  activityId: string
  kind: EduActivityKind
  title: string
  prompt: string
  fen: string | null
  expectedMovesUci: string[]
  equivalentFirstMovesUci: string[]
  options: EduChoiceOption[]
  correctOptionId: string | null
  isUnseen: boolean
  allowHint: boolean
  hint: string
  explanation: string
  engineEloTarget: number | null
}

export type EduLesson = {
  lessonId: string
  title: string
  objectives: string[]
  prerequisites: string[]
  explanationMd: string
  diagrams: EduDiagram[]
  examples: EduExampleGame[]
  variantTree: EduVariantNode[]
  activities: EduActivity[]
  references: EduReference[]
  estimatedMinutes: number
  reviewStatus: string
}

export type EduValidationReport = {
  valid: boolean
  packageId: string
  version: string
  coursesCount: number
  lessonsCount: number
  activitiesCount: number
  verifiedPositions: number
  contentSha256: string
  errors: string[]
  warnings: string[]
}

export type EduPackageSummary = {
  packageId: string
  schemaVersion: string
  version: string
  title: string
  description: string
  domain: EduDomain | string
  author: string
  license: string
  origin: string
  language: string
  level: string
  objectives: string[]
  dependencies: string[]
  reviewStatus: string
  contentSha256: string
  sizeBytes: number
  isOptional: boolean
  isInstalled: boolean
  coursesCount: number
  lessonsCount: number
  masteredLessonsCount: number
}

export type EduMasteryBreakdown = {
  lessonId: string
  readCompleted: boolean
  exercisesAttempted: number
  exercisesPassed: number
  exercisesNoHintPassed: number
  unseenAttempted: number
  unseenPassed: number
  exerciseAccuracyPct: number
  hintIndependencePct: number
  unseenAccuracyPct: number
  retentionScorePct: number
  masteryScore: number
  masteryStatus: 'not_started' | 'reading' | 'practicing' | 'needs_retention' | 'mastered' | string
  srsState: string
  srsStability: number
  srsReps: number
  srsDueAtMs: number
  srsScheduledDays: number
  isDueForReview: boolean
  blockingCriteria: string[]
  userNotes: string
}

export type EduLessonOverview = {
  lessonId: string
  chapterId: string
  chapterTitle: string
  moduleId: string
  moduleTitle: string
  courseId: string
  domain: EduDomain | string
  level: EduLevel | string
  title: string
  estimatedMinutes: number
  activitiesCount: number
  unseenActivitiesCount: number
  masteryScore: number
  masteryStatus: string
  isDueForReview: boolean
}

export type EduCourseOverview = {
  courseId: string
  packageId: string
  domain: EduDomain | string
  level: EduLevel | string
  levelLabel: string
  title: string
  summary: string
  objectives: string[]
  prerequisites: string[]
  prerequisitesMet: boolean
  references: EduReference[]
  lessons: EduLessonOverview[]
  totalLessons: number
  masteredLessons: number
  avgMasteryScore: number
}

export type EduAttemptRecord = {
  id: number
  lessonId: string
  activityId: string
  activityKind: string
  isUnseen: boolean
  passed: boolean
  usedHint: boolean
  submittedAnswer: string
  elapsedMs: number
  scorePct: number
  attemptedAtMs: number
}

export type EduLessonDetail = {
  lesson: EduLesson
  courseId: string
  domain: string
  level: string
  progress: EduMasteryBreakdown
  recentAttempts: EduAttemptRecord[]
  prerequisiteNotes: string[]
}

export type SubmitActivityAttemptRequest = {
  lessonId: string
  activityId: string
  playedMovesUci?: string[]
  selectedOptionId?: string | null
  usedHint?: boolean
  elapsedMs?: number
  isSpacedReview?: boolean
}

export type SubmitActivityAttemptResult = {
  passed: boolean
  scorePct: number
  feedback: string
  explanation: string
  progress: EduMasteryBreakdown
}

export type EduDiagnosticQuestion = {
  questionId: string
  domain: string
  targetLevel: string
  title: string
  prompt: string
  fen: string
  options: EduChoiceOption[]
}

export type EduDiagnosticAnswer = {
  questionId: string
  selectedOptionId: string
}

export type EduDiagnosticDomainScore = {
  domain: string
  correct: number
  total: number
  recommendedLevel: string
}

export type EduDiagnosticResult = {
  id: number
  overallRecommendedLevel: string
  overallRecommendedLabel: string
  totalScorePct: number
  domainScores: EduDiagnosticDomainScore[]
  summary: string
  voluntaryAccessNote: string
  takenAtMs: number
}

// ============================================================================
// ChessForge Tactical Academy (31 Trilhas, 12 Modos, Ciclos, Lichess Cancelável)
// ============================================================================

export type TacticalTrainingMode =
  | 'by_theme'
  | 'adaptive_random'
  | 'timed_session'
  | 'speed_challenge'
  | 'blind_calculation'
  | 'no_hints_streak'
  | 'missed_review'
  | 'own_games'
  | 'defense_training'
  | 'retention_eval'
  | 'mastery_exam'
  | 'repetition_cycles'

export type TacticalThemeTrack = {
  slug: string
  name: string
  group: string
  difficultyTier: string
  lichessTags: string[]
  introSummary: string
  introLessonMd: string
  checklist: string[]
  demoFen: string
  demoMoveUci: string
  demoMoveSan: string
  demoCaption: string
  totalExercises: number
  basicCount: number
  intermediateCount: number
  advancedCount: number
  competitiveCount: number
  dueReviews: number
  solvedRatePct: number | null
  unseenCount: number
}

export type TacticalOfflinePackSummary = {
  packId: string
  version: string
  title: string
  description: string
  license: string
  origin: string
  targetLevel: string
  themes: string[]
  exerciseCount: number
  approxBytes: number
  isInstalled: boolean
  installedAtMs: number
}

export type TacticalProfileMetrics = {
  tacticalRating: number
  ratingRd: number
  currentNoHintStreak: number
  bestNoHintStreak: number
  bestSpeedScore: number
  knownAttempts: number
  knownSolved: number
  knownAccuracyPct: number | null
  knownAvgSec: number | null
  novelAttempts: number
  novelSolved: number
  novelAccuracyPct: number | null
  novelAvgSec: number | null
  separationNote: string
}

export type TacticalPriorityTheme = {
  themeSlug: string
  themeName: string
  modality: string
  errorCount: number
  avgWinPctLoss: number
  avgCpl: number
  localSolveRatePct: number | null
  availableExercises: number
  priorityScore: number
  sampleWarning: string | null
  rationale: string
  sampleGameIds: number[]
}

export type TacticalSessionSummary = {
  id: number
  mode: TacticalTrainingMode | string
  modeLabel: string
  title: string
  themeSlug: string
  targetCount: number
  timeLimitSec: number
  allowHints: boolean
  onlyUnseen: boolean
  livesLimit: number
  livesRemaining: number
  currentIndex: number
  completedCount: number
  solvedCount: number
  wrongCount: number
  hintsUsed: number
  elapsedMs: number
  accuracyPct: number
  status: 'active' | 'paused' | 'completed' | 'cancelled' | string
  startedAtMs: number
  finishedAtMs: number | null
}

export type TacticalSessionDetail = {
  session: TacticalSessionSummary
  currentExercise: AcademyExercise | null
  remainingCount: number
  passedMasteryExam: boolean | null
}

export type StartTacticalSessionRequest = {
  mode: TacticalTrainingMode
  themeSlug?: string | null
  minRating?: number | null
  maxRating?: number | null
  targetCount?: number | null
  timeLimitSec?: number | null
  livesLimit?: number | null
}

export type SubmitTacticalSessionMoveRequest = {
  sessionId: number
  exerciseId: number
  playedMovesUci: string[]
  hintsUsed?: number
  elapsedMs?: number
  verifyWithSyzygy?: boolean
}

export type TacticalValidationOutcome = {
  solved: boolean
  usedEquivalentAlt: boolean
  validationSource: string
  matchedMoveSan: string
  feedback: string
  expectedLineSan: string[]
  equivalentAlternatives: AcademyEquivalentMove[]
  wasKnownPosition: boolean
  newTacticalRating: number
  ratingDelta: number
  fsrsScheduledDays: number
  sessionDetail: TacticalSessionDetail
}

export type CreateRepetitionSetRequest = {
  name: string
  description?: string
  sourceKinds?: string[]
  themes?: string[]
  minRating?: number | null
  maxRating?: number | null
  requestedSize: number
  dailyBudgetExercises?: number | null
}

export type RepetitionCycleSummary = {
  id: number
  setId: number
  cycleNumber: number
  targetDays: number
  targetDurationSec: number
  status: 'active' | 'paused' | 'completed' | 'abandoned' | string
  currentIndex: number
  totalExercises: number
  solvedCount: number
  wrongCount: number
  attemptsTotal: number
  hintsUsed: number
  totalElapsedMs: number
  accuracyPct: number
  avgSecPerPuzzle: number
  retentionDeltaPct: number | null
  adaptationNote: string
  startedAtMs: number
  finishedAtMs: number | null
}

export type RepetitionSetSummary = {
  id: number
  name: string
  description: string
  sourceKinds: string[]
  themes: string[]
  minRating: number
  maxRating: number
  requestedSize: number
  actualSize: number
  dailyBudgetExercises: number
  availabilityNote: string
  cycles: RepetitionCycleSummary[]
  createdAtMs: number
}

export type RepetitionCycleDetail = {
  set: RepetitionSetSummary
  cycle: RepetitionCycleSummary
  currentExercise: AcademyExercise | null
  isKnownPosition: boolean
}

export type SubmitRepetitionCycleAttemptRequest = {
  cycleId: number
  exerciseId: number
  playedMovesUci: string[]
  hintsUsed?: number
  elapsedMs?: number
}

export type SubmitRepetitionCycleAttemptResult = {
  solved: boolean
  usedEquivalentAlt: boolean
  validationSource: string
  feedback: string
  expectedLineSan: string[]
  isKnownPosition: boolean
  detail: RepetitionCycleDetail
}

export type VerifyAlternativeWithEngineResult = {
  exerciseId: number
  candidateMoveUci: string
  candidateMoveSan: string
  isEquivalent: boolean
  verificationSource: string
  winPctGap: number | null
  explanation: string
}

export type TacticalAcademyOverview = {
  profile: TacticalProfileMetrics
  totalExercises: number
  lichessExercises: number
  ownGameExercises: number
  originalExercises: number
  indexedThemeLinks: number
  dueReviewsCount: number
  missedExercisesCount: number
  unseenExercisesCount: number
  tracks: TacticalThemeTrack[]
  offlinePacks: TacticalOfflinePackSummary[]
  priorityThemes: TacticalPriorityTheme[]
  activeSessions: TacticalSessionSummary[]
  repetitionSets: RepetitionSetSummary[]
  storageNote: string
}

// ============================================================================
// ChessForge Opening Academy Types
// ============================================================================

export type OpeningSubvariant = {
  slug: string
  name: string
  eco: string
  pgn: string
  fen: string
  isMainline: boolean
  level: 'basic' | 'intermediate' | 'advanced' | 'competitive' | string
  summary: string
  evaluationNote: string
}

export type OpeningTranspositionNote = {
  fromOpening: string
  pgnOrderA: string
  pgnOrderB: string
  sharedPosKey: string
  note: string
}

export type OpeningTrapRefutation = {
  title: string
  trapPgn: string
  refutationUci: string
  refutationSan: string
  explanation: string
}

export type OpeningModelGame = {
  title: string
  players: string
  year: string
  eco: string
  pgn: string
  commentary: string
  provenance: string
}

export type OpeningInteractiveExercise = {
  exerciseId: string
  title: string
  level: string
  prompt: string
  fen: string
  expectedMoveUci: string
  expectedMoveSan: string
  equivalentMovesUci: string[]
  isMasteryExam: boolean
  hint: string
  explanation: string
}

export type OpeningLevelGuide = {
  level: string
  label: string
  focus: string
  keyGoals: string[]
}

export type OpeningReferenceNote = {
  title: string
  author: string
  note: string
}

export type OpeningCourseProgressView = {
  openingSlug: string
  studiedLevels: string[]
  completedLessons: number
  exercisesAttempted: number
  exercisesPassed: number
  exercisesNoHintPassed: number
  masteryExamPassed: boolean
  masteryScore: number
  masteryStatus: string
  srsState: string
  srsStability: number
  srsReps: number
  srsScheduledDays: number
  isDueForReview: boolean
  userNotes: string
}

export type OpeningEditorialGoalStatus = {
  openingSlug: string
  targetLessons: number
  currentLessons: number
  targetModelGames: number
  currentModelGames: number
  targetExercises: number
  currentExercises: number
  publishedEditorialItems: number
  draftEditorialItems: number
  qualityNotice: string
}

export type OpeningCourseSummary = {
  slug: string
  name: string
  group: 'open' | 'semi_open' | 'closed' | 'indian' | 'flank' | string
  groupLabel: string
  ecoRange: string
  initialPgn: string
  resultingFen: string
  summary: string
  subvariantsCount: number
  subvariantNames: string[]
  exercisesCount: number
  theoryReviewedOn: string
  masteryStatus: string
  masteryScore: number
  userRealGamesCount: number
  lichessBookEntriesCount: number
}

export type OpeningCourseDetail = {
  slug: string
  name: string
  group: string
  groupLabel: string
  ecoRange: string
  initialPgn: string
  resultingFen: string
  introAndPurpose: string
  strategicObjectives: string[]
  centerControl: string
  development: string
  kingSafety: string
  pawnStructures: string[]
  piecePlacement: string
  whitePlans: string[]
  blackPlans: string[]
  mainVariants: OpeningSubvariant[]
  secondaryVariants: OpeningSubvariant[]
  transpositions: OpeningTranspositionNote[]
  tacticalMotifs: string[]
  trapsAndRefutations: OpeningTrapRefutation[]
  commonMistakes: string[]
  modelGames: OpeningModelGame[]
  typicalEndgames: string[]
  exercises: OpeningInteractiveExercise[]
  levelGuides: OpeningLevelGuide[]
  theoryReviewedOn: string
  theoryMethodology: string
  evaluationUncertaintyNote: string
  references: OpeningReferenceNote[]
  progress: OpeningCourseProgressView
  editorialGoals: OpeningEditorialGoalStatus
  lichessBookEntriesCount: number
}

export type RepertoireGapItem = {
  posKey: string
  fen: string
  openingName: string
  eco: string
  opponentMoveUci: string
  opponentMoveSan: string
  timesFaced: number
  userRealReplies: string[]
  gapKind: 'unstudied_opponent_move' | 'deviation_from_repertoire' | 'recurrent_opening_error' | string
  plannedMoveSan: string | null
  severityNote: string
  sampleGameIds: number[]
}

export type RealPlayedOpeningSummary = {
  eco: string
  openingName: string
  color: string
  modality: string
  games: number
  scorePct: number
  coveredByRepertoire: boolean
  academySlug: string | null
}

export type RepertoireComparisonReport = {
  repertoireId: number
  repertoireName: string
  repertoireColor: string
  modalityScope: string
  totalRealGamesInScope: number
  coveredPositionsCount: number
  gapsCount: number
  deviationsCount: number
  recurrentErrorsCount: number
  realOpeningsPlayed: RealPlayedOpeningSummary[]
  gapsAndAlerts: RepertoireGapItem[]
  generatedSrsCards: number
}

export type OpeningPracticeRequest = {
  openingSlug?: string | null
  repertoireId?: number | null
  policy: 'observed_frequency' | 'repertoire_coverage' | 'pedagogical_objective'
  playerColor?: 'white' | 'black' | null
}

export type OpeningPracticePrompt = {
  openingSlug: string
  openingName: string
  policy: string
  policyReason: string
  posKey: string
  fen: string
  playerColor: 'white' | 'black' | string
  opponentLastMoveSan: string | null
  expectedMoveUci: string
  expectedMoveSan: string
  equivalentMovesUci: string[]
  lineLabel: string
  hint: string
  explanation: string
  srsState: string
  srsReps: number
  srsStability: number
}

export type SubmitOpeningPracticeMoveRequest = {
  openingSlug: string
  repertoireId?: number | null
  posKey: string
  fen: string
  expectedMoveUci: string
  expectedMoveSan: string
  equivalentMovesUci?: string[]
  playedMoveUci: string
  lineLabel: string
  policy: string
  usedHint?: boolean
  isMasteryExam?: boolean
}

export type SubmitOpeningPracticeMoveResult = {
  passed: boolean
  usedEquivalentAlt: boolean
  playedMoveSan: string
  feedback: string
  srsState: string
  srsStability: number
  srsScheduledDays: number
  progress: OpeningCourseProgressView
}

export type CreateEditorialItemRequest = {
  openingSlug: string
  itemKind: 'lesson' | 'model_game' | 'exercise' | 'variant_note'
  title: string
  level: 'basic' | 'intermediate' | 'advanced' | 'competitive'
  pgn?: string
  fen?: string
  contentMd: string
}

export type OpeningEditorialItem = {
  id: number
  openingSlug: string
  itemKind: string
  title: string
  level: string
  pgn: string
  fen: string
  contentMd: string
  status: 'draft' | 'auto_validated' | 'under_review' | 'published' | 'rejected' | string
  validationNotes: string
  stockfishChecked: boolean
  stockfishEvalNote: string
  reviewerNote: string
  theoryReviewedOn: string
  createdAtMs: number
  updatedAtMs: number
}

export type OpeningAcademyOverview = {
  totalFamilies: number
  totalSubvariants: number
  lichessBookEntries: number
  lichessBookLicense: string
  lichessBookCommit: string
  courses: OpeningCourseSummary[]
  dueLineReviewsCount: number
  editorialPublishedCount: number
  editorialDraftCount: number
  curriculumExpansionNote: string
}

// ============================================================================
// ChessForge Endgame Academy Types
// ============================================================================

export type EndgameDemoStep = {
  ply: number
  moveUci: string
  moveSan: string
  fenAfter: string
  comment: string
}

export type EndgameInteractiveCheckpoint = {
  id: string
  title: string
  fen: string
  question: string
  options: string[]
  correctIndex: number
  explanation: string
}

export type EndgameExerciseItem = {
  exerciseKey: string
  moduleSlug: string
  title: string
  fen: string
  sideToMove: 'white' | 'black' | string
  goal: 'win' | 'draw' | 'mate' | 'find_best' | string
  goalLabel: string
  primaryMoveUci: string
  primaryMoveSan: string
  equivalentMovesUci: string[]
  materialSignature: string
  pieceCount: number
  hint: string
  explanation: string
  sourceKind: string
  sourceGameId: number | null
  sourcePly: number | null
}

export type EndgameReferenceNote = {
  title: string
  author: string
  note: string
}

export type EndgameModuleProgressView = {
  moduleSlug: string
  demoCompleted: boolean
  interactiveCompleted: boolean
  exercisesAttempted: number
  exercisesPassed: number
  noHintPassed: number
  defensePassed: number
  conversionPassed: number
  vsEngineCompleted: number
  masteryScore: number
  masteryStatus: string
  srsState: string
  srsStability: number
  srsReps: number
  srsScheduledDays: number
  isDueForReview: boolean
  userNotes: string
}

export type EndgameModuleSummary = {
  slug: string
  title: string
  level: 'basic' | 'intermediate' | 'advanced' | 'specialist' | string
  levelLabel: string
  category: string
  goal: string
  startFen: string
  materialSignature: string
  pieceCount: number
  summary: string
  demoStepsCount: number
  exercisesCount: number
  syzygyEligible: boolean
  masteryStatus: string
  masteryScore: number
  isDueForReview: boolean
}

export type EndgameModuleDetail = {
  slug: string
  title: string
  level: string
  levelLabel: string
  category: string
  goal: string
  goalLabel: string
  startFen: string
  materialSignature: string
  pieceCount: number
  syzygyEligible: boolean
  theoryExplanation: string
  keyPrinciples: string[]
  techniqueChecklist: string[]
  commonMistakes: string[]
  demoSteps: EndgameDemoStep[]
  interactiveCheckpoints: EndgameInteractiveCheckpoint[]
  exercises: EndgameExerciseItem[]
  references: EndgameReferenceNote[]
  syzygyProbe: SyzygyProbeResult
  progress: EndgameModuleProgressView
}

export type EndgameStudyModeDescriptor = {
  id: string
  label: string
  description: string
}

export type StartEndgameSessionRequest = {
  mode: string
  moduleSlug?: string | null
  timedLimitSec?: number
}

export type EndgameSessionDetail = {
  sessionId: number
  mode: string
  modeLabel: string
  moduleSlug: string | null
  timedLimitSec: number
  noHints: boolean
  status: string
  currentIndex: number
  totalItems: number
  solvedCount: number
  wrongCount: number
  elapsedMs: number
  currentExercise: EndgameExerciseItem | null
  currentSyzygyProbe: SyzygyProbeResult | null
}

export type SubmitEndgameMoveRequest = {
  sessionId?: number | null
  moduleSlug: string
  exerciseKey: string
  fen: string
  goal: string
  primaryMoveUci: string
  equivalentMovesUci?: string[]
  playedMoveUci: string
  mode?: string
  usedHint?: boolean
  elapsedMs?: number
}

export type EndgameMoveEvaluation = {
  passed: boolean
  acceptedAsAlternative: boolean
  playedMoveSan: string
  playedMoveUci: string
  fenAfter: string
  wdlBefore: SyzygyWdl
  wdlAfter: SyzygyWdl
  dtzAfter: number | null
  mateInMovesAfter: number | null
  fiftyMoveRuleTriggered: boolean
  validationSource: string
  confidenceNote: string
  feedback: string
  srsState: string
  srsStability: number
  srsScheduledDays: number
  progress: EndgameModuleProgressView
  session: EndgameSessionDetail | null
}

export type PlayEndgameVsEngineRequest = {
  moduleSlug: string
  fen: string
  playerMoveUci: string
  goal: string
  fiftyMoveClock?: number
}

export type PlayEndgameVsEngineResponse = {
  playerMoveSan: string
  fenAfterPlayer: string
  engineReplyUci: string | null
  engineReplySan: string | null
  fenAfterEngine: string
  gameOver: boolean
  outcome: 'ongoing' | 'player_won' | 'draw' | 'player_lost' | string
  goalAchieved: boolean
  engineSource: string
  confidenceNote: string
  syzygyWdl: SyzygyWdl
  syzygyDtz: number | null
  feedback: string
}

export type PlayerEndgameClassStat = {
  endgameClass: string
  label: string
  gamesCount: number
  avgWinPctLoss: number
  wastedWins: number
  unpreservedDraws: number
  recommendedModules: string[]
}

export type PersonalEndgameExerciseView = {
  id: number
  gameId: number
  ply: number
  fen: string
  side: string
  endgameClass: string
  recommendedModuleSlug: string
  recommendedModuleTitle: string
  goal: string
  bestMoveUci: string
  bestMoveSan: string
  playedMoveSan: string
  lossKind: string
  winPctBefore: number
  winPctAfter: number
  evidenceNote: string
  attempts: number
  solved: number
}

export type EndgameModuleRecommendation = {
  moduleSlug: string
  moduleTitle: string
  levelLabel: string
  reason: string
  evidenceCount: number
  sampleGameIds: number[]
}

export type PlayerEndgameDiagnosticReport = {
  totalAnalyzedPersonalGames: number
  gamesReachingEndgame: number
  wastedTheoreticalWins: number
  unpreservedDraws: number
  recurringEndgameErrors: number
  classStats: PlayerEndgameClassStat[]
  recommendations: EndgameModuleRecommendation[]
  personalExercises: PersonalEndgameExerciseView[]
  generatedNewExercises: number
  methodologyNote: string
}

export type EndgameAcademyOverview = {
  totalModules: number
  basicCount: number
  intermediateCount: number
  advancedCount: number
  specialistCount: number
  dueReviewsCount: number
  personalExercisesCount: number
  studyModes: EndgameStudyModeDescriptor[]
  modules: EndgameModuleSummary[]
  syzygyInventory: SyzygyInventory
  references: EndgameReferenceNote[]
  evaluationMethodologySummary: string
}

// ============================================================================
// ChessForge Strategy Academy (28 conceitos, Lab. de Cálculo, Adivinhe o Lance)
// ============================================================================

export type StrategyLinkedOpening = {
  openingSlug: string
  openingName: string
  userGamesCount: number
}

export type StrategyLinkedEndgame = {
  endgameSlug: string
  endgameTitle: string
}

export type StrategyComprehensionQuestion = {
  question: string
  options: string[]
  correctIndex: number
  explanation: string
}

export type StrategyModelGameMoment = {
  momentId: string
  title: string
  fen: string
  sideToMove: 'white' | 'black' | string
  contextExplanation: string
  masterMoveUci: string
  masterMoveSan: string
  masterMoveNote: string
  enginePreferredUci: string
  enginePreferredSan: string
  enginePreferredNote: string
  equivalentMovesUci: string[]
  practicalAcceptableUci: string[]
  objectiveErrorUci: string[]
  illustrativeVariation: string
  engineLimitationNote: string
}

export type StrategyModelGame = {
  title: string
  white: string
  black: string
  event: string
  year: string
  eco: string
  result: string
  provenance: string
  criticalMoment: StrategyModelGameMoment
  comprehension: StrategyComprehensionQuestion
}

export type StrategyConceptProgressView = {
  conceptSlug: string
  lessonCompleted: boolean
  modelGameCompleted: boolean
  guessAttempts: number
  guessGoodDecisions: number
  calcAttempts: number
  calcDefensible: number
  masteryScore: number
  masteryStatus: string
  srsState: string
  srsStability: number
  srsReps: number
  srsScheduledDays: number
  isDueForReview: boolean
  userNotes: string
}

export type StrategyConceptSummary = {
  slug: string
  title: string
  group: 'evaluation_structures' | 'pieces_dynamics' | 'operations_transitions' | string
  groupLabel: string
  diagramFen: string
  summary: string
  modelGameLabel: string
  relatedOpeningSlugs: string[]
  relatedEndgameSlugs: string[]
  userMatchingOpeningGames: number
  editorialStatus: string
  masteryStatus: string
  masteryScore: number
}

export type StrategyConceptDetail = {
  slug: string
  title: string
  group: string
  groupLabel: string
  diagramFen: string
  deepExplanation: string
  evaluationCriteria: string[]
  whitePlans: string[]
  blackPlans: string[]
  commonMistakes: string[]
  relatedOpenings: StrategyLinkedOpening[]
  relatedEndgames: StrategyLinkedEndgame[]
  modelGame: StrategyModelGame
  editorialStatus: string
  editorialVerifiedOn: string
  engineLimitationsPolicy: string
  progress: StrategyConceptProgressView
}

export type CalculationExerciseItem = {
  exerciseId: string
  conceptSlug: string
  category: string
  categoryLabel: string
  title: string
  fen: string
  sideToMove: 'white' | 'black' | string
  isBlindMode: boolean
  prompt: string
  candidateMovesHint: string[]
  primaryLineUci: string[]
  primaryLineSan: string[]
  defensibleFirstMovesUci: string[]
  practicalFirstMovesUci: string[]
  expectedEval: string
  strategicExplanation: string
  engineLimitationNote: string
}

export type SubmitCalculationProposalRequest = {
  exerciseId: string
  proposedLine: string
  userEval: string
  userReasoning?: string
}

export type CalculationProposalResult = {
  legal: boolean
  acceptedDefensible: boolean
  verdict: 'primary_plan' | 'defensible_alternative' | 'practical_acceptable' | 'objective_error' | string
  verdictLabel: string
  proposedLineSan: string[]
  proposedLineUci: string[]
  resultingFen: string
  userEvalMatchesDirection: boolean
  expectedEvalLabel: string
  validationSource: string
  engineNote: string
  engineLimitationNote: string
  feedback: string
  progress: StrategyConceptProgressView
}

export type SubmitGuessMoveRequest = {
  conceptSlug: string
  playedMoveUci: string
}

export type GuessDecisionCategory =
  | 'master_played'
  | 'engine_preferred'
  | 'equivalent_alternative'
  | 'practical_acceptable'
  | 'objective_error'

export type GuessMoveResult = {
  playedMoveUci: string
  playedMoveSan: string
  decisionCategory: GuessDecisionCategory | string
  decisionLabel: string
  isAcceptableDecision: boolean
  masterMoveSan: string
  masterMoveNote: string
  enginePreferredSan: string
  enginePreferredNote: string
  illustrativeVariation: string
  validationSource: string
  engineLimitationNote: string
  feedback: string
  progress: StrategyConceptProgressView
}

export type CalculationCategorySummary = {
  id: string
  label: string
  description: string
  exercisesCount: number
}

export type StrategyPlayerRecommendation = {
  conceptSlug: string
  conceptTitle: string
  groupLabel: string
  reason: string
  recurringPattern: string
  evidenceCount: number
  sampleGameIds: number[]
  relatedOpenings: string[]
  relatedEndgames: string[]
}

export type StrategyPlayerIntegrationReport = {
  totalPersonalGamesAnalyzed: number
  middlegameErrorsDetected: number
  topUserOpeningsLinked: StrategyLinkedOpening[]
  recommendations: StrategyPlayerRecommendation[]
  recentCalculationLogsCount: number
  methodologyNote: string
}

export type StrategyAcademyOverview = {
  totalConcepts: number
  evaluationStructuresCount: number
  piecesDynamicsCount: number
  operationsTransitionsCount: number
  totalModelGames: number
  totalCalculationExercises: number
  dueReviewsCount: number
  calculationCategories: CalculationCategorySummary[]
  concepts: StrategyConceptSummary[]
  editorialPolicyNote: string
  engineLimitationsPolicy: string
}

// ============================================================================
// ChessForge Library (Acervo Histórico, Livros de Referência, Biblioteca Privada PDFs,
// Conversor de Notação com Revisão Humana e Pipeline Editorial)
// ============================================================================

export type LibraryProvenance = {
  origin: string
  author: string
  edition: string
  license: string
  importedAtMs: number
  distributionPermission: string
  jurisdictionNote: string
}

export type LibraryCollectionView = {
  id: string
  slug: string
  title: string
  kind: string
  description: string
  targetGamesGoal: number
  actualGamesCount: number
  playerSlug: string | null
  themes: string[]
  provenance: LibraryProvenance
  isFavorite: boolean
}

export type LibraryAuthorView = {
  slug: string
  name: string
  role: string
  bio: string
  provenance: LibraryProvenance
}

export type LibraryPlayerView = {
  slug: string
  fullName: string
  era: string
  nationality: string
  peakTitle: string
  worldChampionYears: string
  styleSummary: string
  targetGamesGoal: number
  availableGamesCount: number
  priorityRank: number
  provenance: LibraryProvenance
  isFavorite: boolean
}

export type LibraryTournamentView = {
  slug: string
  name: string
  location: string
  year: string
  format: string
  historicalContext: string
  gamesCount: number
  provenance: LibraryProvenance
}

export type LibraryReferenceBookView = {
  slug: string
  title: string
  authorName: string
  translatorOrEditor: string
  firstPublishedYear: string
  edition: string
  isbnOrRef: string
  openSourceUrl: string
  copyrightStatus: string
  themes: string[]
  pedagogicalSummary: string
  crossAcademyDomains: string[]
  provenance: LibraryProvenance
  isFavorite: boolean
  progressStatus: string
  personalNotes: string
}

export type LibraryGameCriticalMoment = {
  ply: number
  moveSan: string
  moveUci: string
  fenBefore: string
  title: string
  explanationOriginal: string
  acceptableMovesUci: string[]
}

export type LibraryGameVariation = {
  atPly: number
  label: string
  movesSan: string
  noteOriginal: string
}

export type LibraryCommentView = {
  id: number
  itemKind: string
  itemId: string
  ply: number
  authorLabel: string
  isUserComment: boolean
  body: string
  variationSan: string
  createdAtMs: number
}

export type LibraryCrossRefView = {
  fromKind: string
  fromId: string
  toKind: string
  toId: string
  relationLabel: string
}

export type LibraryStudyProgressView = {
  itemKind: string
  itemId: string
  status: string
  progressPct: number
  lastPly: number
  lastPage: number
  guessAttempts: number
  guessHits: number
  personalNotes: string
  updatedAtMs: number
}

export type LibraryGameSummary = {
  id: string
  collectionId: string
  title: string
  white: string
  black: string
  whiteSlug: string | null
  blackSlug: string | null
  tournamentSlug: string | null
  event: string
  site: string
  dateStr: string
  round: string
  result: string
  eco: string
  openingName: string
  plyCount: number
  commentaryAuthor: string
  themes: string[]
  provenance: LibraryProvenance
  editorialStatus: string
  isFavorite: boolean
  progressPct: number
  progressStatus: string
  canExportPgn: boolean
}

export type LibraryExerciseView = {
  id: string
  sourceKind: string
  sourceId: string
  title: string
  fen: string
  sideToMove: string
  prompt: string
  bestMoveUci: string
  bestMoveSan: string
  acceptableMovesUci: string[]
  explanationOriginal: string
  themes: string[]
  provenance: LibraryProvenance
  isFavorite: boolean
}

export type LibraryDiagramView = {
  id: string
  sourceKind: string
  sourceId: string
  title: string
  fen: string
  caption: string
  themes: string[]
  provenance: LibraryProvenance
  isFavorite: boolean
}

export type LibraryStudyView = {
  id: string
  collectionId: string
  title: string
  composer: string
  year: string
  publication: string
  fen: string
  goal: string
  solutionUci: string[]
  solutionSan: string[]
  commentaryOriginal: string
  themes: string[]
  provenance: LibraryProvenance
  isFavorite: boolean
  progressStatus: string
}

export type LibraryGameDetail = {
  summary: LibraryGameSummary
  pgn: string
  initialFen: string
  movesUci: string[]
  movesSan: string[]
  fensByPly: string[]
  historicalContext: string
  plans: string[]
  criticalMoments: LibraryGameCriticalMoment[]
  variations: LibraryGameVariation[]
  comments: LibraryCommentView[]
  derivedExercises: LibraryExerciseView[]
  crossRefs: LibraryCrossRefView[]
  progress: LibraryStudyProgressView
}

export type LibrarySearchRequest = {
  query?: string
  kindFilter?: string
  playerSlug?: string
  theme?: string
  onlyFavorites?: boolean
}

export type LibraryOverview = {
  editorialGoalGames: number
  publishedHistoricalGames: number
  collectionsCount: number
  playersCount: number
  authorsCount: number
  tournamentsCount: number
  referenceBooksCount: number
  studiesCount: number
  exercisesCount: number
  diagramsCount: number
  privatePdfsCount: number
  favoritesCount: number
  collections: LibraryCollectionView[]
  players: LibraryPlayerView[]
  authors: LibraryAuthorView[]
  tournaments: LibraryTournamentView[]
  referenceBooks: LibraryReferenceBookView[]
  games: LibraryGameSummary[]
  studies: LibraryStudyView[]
  exercises: LibraryExerciseView[]
  diagrams: LibraryDiagramView[]
  openSourcesPolicyNote: string
}

export type LibraryGuessMoveRequest = {
  gameId: string
  criticalPly: number
  playedMove: string
}

export type LibraryGuessMoveResult = {
  playedMoveUci: string
  playedMoveSan: string
  verdict: string
  verdictLabel: string
  matchedMaster: boolean
  masterMoveSan: string
  explanationOriginal: string
  progress: LibraryStudyProgressView
}

export type AddLibraryCommentRequest = {
  itemKind: string
  itemId: string
  ply: number
  body: string
  variationSan?: string
}

export type UpdateLibraryProgressRequest = {
  itemKind: string
  itemId: string
  status: string
  progressPct: number
  lastPly?: number
  lastPage?: number
  personalNotes?: string
}

export type PrivatePdfBookmark = {
  page: number
  label: string
}

export type PrivatePdfLinkView = {
  id: number
  pdfId: string
  pageNumber: number
  linkKind: string
  title: string
  content: string
  validated: boolean
  createdAtMs: number
}

export type PrivatePdfView = {
  id: string
  title: string
  authorLabel: string
  edition: string
  fileName: string
  localStoragePath: string
  sha256: string
  sizeBytes: number
  pageCount: number | null
  isPrivate: boolean
  distributionPermission: string
  currentPage: number
  bookmarks: PrivatePdfBookmark[]
  personalNotes: string
  links: PrivatePdfLinkView[]
  importedAtMs: number
}

export type ImportPrivatePdfRequest = {
  title: string
  authorLabel?: string
  edition?: string
  fileName: string
  sourcePath?: string | null
  contentBase64?: string | null
}

export type AddPrivatePdfLinkRequest = {
  pdfId: string
  pageNumber: number
  linkKind: 'pgn' | 'fen' | 'exercise' | 'note'
  title: string
  content: string
}

export type UpdatePrivatePdfStateRequest = {
  pdfId: string
  currentPage: number
  bookmarks: PrivatePdfBookmark[]
  personalNotes: string
}

export type ConvertChessNotationRequest = {
  rawInput: string
  sourceNotationKind:
    | 'algebraic_pgn'
    | 'descriptive_english'
    | 'descriptive_portuguese'
    | 'mixed_text_extract'
  startFen?: string | null
  pdfId?: string | null
  pageNumber?: number | null
  persist?: boolean
}

export type NotationConversionView = {
  id: number | null
  pdfId: string | null
  pageNumber: number | null
  sourceNotationKind: string
  rawInput: string
  convertedPgn: string
  movesSan: string[]
  movesUci: string[]
  resultingFen: string
  extractedFens: string[]
  warnings: string[]
  requiresHumanReview: boolean
  humanReviewed: boolean
  reviewerNotes: string
  pgnPreferenceNotice: string
}

export type EditorialManifestInput = {
  packageId: string
  title: string
  version: string
  origin: string
  author: string
  edition?: string
  license: string
  jurisdictionNote?: string
  distributionPermission: string
  targetCollectionId: string
  commentaryAuthor?: string
  pgnBatch?: string
  containsPrivatePdf?: boolean
  containsProtectedBookText?: boolean
}

export type EditorialPackageView = {
  packageId: string
  title: string
  version: string
  origin: string
  author: string
  edition: string
  license: string
  jurisdictionNote: string
  distributionPermission: string
  contentSha256: string
  itemsCount: number
  status: string
  blockerReason: string
  manifestJson: string
  createdAtMs: number
}

export type EditorialBatchImportReport = {
  package: EditorialPackageView
  gamesParsed: number
  gamesValidated: number
  gamesImported: number
  gamesRejected: number
  validationMessages: string[]
}

// ============================================================================
// ChessForge Interactive Books (cf-book-pack-v1, SQLite v18)
// ============================================================================

export type BookStudyMode = 'companion_reading' | 'interactive_course' | 'training' | 'review'

export type BooksShelfFilter = {
  query?: string
  category?: string
  level?: string
  language?: string
  onlyInstalled?: boolean
  onlyFavorites?: boolean
  sortBy?: string
}

export type BookArrowSpec = {
  from: string
  to: string
  label?: string
}

export type BookPieceCallout = {
  square: string
  pieceLabel: string
  roleNote: string
}

export type BookMoveComment = {
  ply: number
  authorAuthorized: string
  pageReference: string
  chessforgeOriginal?: string
  chessforgeEditorial: string
  engineAnalysis: string
}

export type BookVariationLine = {
  id: string
  label: string
  anchorPly: number
  movesUci: string[]
  movesSan: string[]
  explanationOriginal: string
}

export type BookCrossLink = {
  targetModule: string
  targetSlug: string
  relationLabel: string
}

export type ContentPermissionView = {
  scopeKind: string
  scopeId: string
  permissionLevel: string
  licenseLabel: string
  allowPublicExport: boolean
  allowAuthorQuote: boolean
  copyrightHolder: string
  verificationNote: string
}

export type ContentValidationView = {
  targetKind: string
  targetId: string
  validatorLayer: string
  validationStatus: string
  confidenceLevel: string
  missingFenFields: string[]
  checksumSha256: string
  validationNotes: string
  validatedAtMs: number
}

export type BookProgressView = {
  bookId: string
  readUnits: string[]
  completedUnitIds: string[]
  readPct: number
  activitiesCompletedPct: number
  demonstratedMasteryPct: number
  retentionPct: number
  accuracyPct: number
  avgSolveMs: number
  totalStudyTimeSec: number
  exercisesCompleted: number
  exercisesTotal: number
  dueReviewsCount: number
  attemptsCount: number
  hintsUsedCount: number
  masteredConcepts: string[]
  deficientConcepts: string[]
  masteryStatus: string
  blockingMasteryReasons: string[]
  lastMode: BookStudyMode | string
  lastUnitId: string
  lastPositionId: string
  lastPly: number
  lastPhysicalPdfPage: number
  lastPrintedPage: string
  lastActivityAtMs: number
}

export type BookSummaryView = {
  id: string
  slug: string
  title: string
  subtitle: string
  authorName: string
  editionLabel: string
  language: string
  description: string
  category: string
  recommendedLevel: string
  bibliographicId: string
  originLabel: string
  permission: ContentPermissionView
  validation: ContentValidationView
  packageId: string
  packageVersion: string
  isBuiltin: boolean
  isInstalled: boolean
  isFavorite: boolean
  linkedPrivatePdfId: string | null
  sectionsCount: number
  unitsCount: number
  positionsCount: number
  progress: BookProgressView
}

export type BookEditionView = {
  id: string
  bookId: string
  editionLabel: string
  publicationYear: string
  publisherOrRepo: string
  translatorOrEditor: string
  notationSystem: string
  totalPrintedPages: number
  isPrimaryEdition: boolean
  editionNotes: string
}

export type BookSourceView = {
  id: string
  bookId: string
  sourceKind: string
  originLabel: string
  sourceUrlOrRef: string
  privatePdfId: string | null
  importedAtMs: number
  jurisdictionNote: string
}

export type BookSectionView = {
  id: string
  bookId: string
  parentSectionId: string | null
  sectionNumber: string
  title: string
  summary: string
  printedPageStart: string
  printedPageEnd: string
  sortOrder: number
}

export type BookPositionView = {
  id: string
  bookId: string
  unitId: string
  positionCode: string
  title: string
  originalFen: string
  fenHasExplicitCastling: boolean
  fenHasExplicitEp: boolean
  fenHasExplicitClocks: boolean
  knownMoveHistoryUci: string
  missingFenFields: string[]
  sideToMove: 'w' | 'b' | string
  boardOrientation: 'white' | 'black' | string
  mainlineUci: string[]
  mainlineSan: string[]
  variations: BookVariationLine[]
  arrows: BookArrowSpec[]
  highlights: string[]
  pieceCallouts: BookPieceCallout[]
  moveComments: BookMoveComment[]
  originLabel: string
  physicalPdfPage: number | null
  printedPage: string
  diagramIdentifier: string
  solutionUci: string[]
  alternativesUci: string[]
  confidenceLevel: string
  validationStatus: string
  permissionLevel: string
  reuseLibraryGameId: string | null
  reuseCatalogGameId: number | null
}

export type BookPageReferenceView = {
  id: string
  bookId: string
  editionId: string | null
  privatePdfId: string | null
  physicalPdfPage: number | null
  printedPageLabel: string
  sectionId: string | null
  diagramIdentifier: string
  excerptReferenceNote: string
  linkedPositionId: string | null
  createdAtMs: number
}

export type BookGameReferenceView = {
  id: string
  bookId: string
  unitId: string
  libraryGameId: string | null
  catalogGameId: number | null
  referenceRole: string
  criticalPly: number
  noteOriginal: string
  resolvedTitle: string
}

export type BookAnnotationView = {
  id: string
  bookId: string
  unitId: string
  positionId: string
  ply: number
  annotationLayer: string
  authorLabel: string
  body: string
  personalVariationUci: string
  personalVariationSan: string
  physicalPdfPage: number | null
  printedPage: string
  createdAtMs: number
  updatedAtMs: number
}

export type ExerciseEvaluationCriteria = {
  mode: string
  targetSquare: string
  expectedChoice: string
  expectedVerdict: string
  minLinePlies: number
  disallowHints: boolean
  hideEvalDuringAttempt: boolean
}

export type BookExerciseView = {
  id: string
  bookId: string
  unitId: string
  positionId: string
  exerciseCode: string
  activityType: string
  promptText: string
  evaluationCriteria: ExerciseEvaluationCriteria
  options: string[]
  expectedMovesUci: string[]
  acceptedAlternativesUci: string[]
  refutationLineSan: string
  progressiveHints: string[]
  solutionExplanationOriginal: string
  isUnseenTransfer: boolean
  difficulty: number
  sortOrder: number
}

export type BookStudyUnitView = {
  id: string
  bookId: string
  sectionId: string
  unitCode: string
  title: string
  unitType: string
  conceptualExplanationOriginal: string
  authorCommentaryAuthorized: string
  authorQuoteSourcePage: string
  engineAnalysisSummary: string
  concepts: string[]
  crossLinks: BookCrossLink[]
  sortOrder: number
  estimatedMinutes: number
  isRead: boolean
  isCompleted: boolean
  positions: BookPositionView[]
  exercises: BookExerciseView[]
  gameReferences: BookGameReferenceView[]
}

export type BookTrainingMethodView = {
  id: string
  slug: string
  name: string
  descriptionPt: string
  recommendedModes: string[]
}

export type BookReviewItemView = {
  scheduleId: string
  bookId: string
  bookTitle: string
  unitId: string
  unitTitle: string
  exercise: BookExerciseView
  position: BookPositionView
  conceptTag: string
  sourceReason: string
  srsState: string
  srsStability: number
  srsDifficulty: number
  srsReps: number
  srsLapses: number
  srsDueAtMs: number
  isDueNow: boolean
}

export type BookImportJobView = {
  id: string
  jobCode: string
  sourceKind: string
  sourceLabel: string
  targetBookId: string
  status: string
  itemsProcessed: number
  itemsValidated: number
  itemsRejected: number
  warnings: string[]
  blockerReason: string
  manifestSha256: string
  createdAtMs: number
  finishedAtMs: number
}

export type PlayerBookRecommendationView = {
  bookId: string
  bookTitle: string
  category: string
  unitId: string
  unitTitle: string
  triggerSource: string
  diagnosticSummary: string
  targetAcademy: string
  priorityScore: number
}

export type BooksShelfOverview = {
  categories: string[]
  books: BookSummaryView[]
  trainingMethods: BookTrainingMethodView[]
  playerRecommendations: PlayerBookRecommendationView[]
  dueReviewsTotal: number
  importJobs: BookImportJobView[]
}

export type BookDetailView = {
  summary: BookSummaryView
  editions: BookEditionView[]
  sources: BookSourceView[]
  sections: BookSectionView[]
  units: BookStudyUnitView[]
  pageReferences: BookPageReferenceView[]
  annotations: BookAnnotationView[]
  reviewQueue: BookReviewItemView[]
}

export type SaveBookCheckpointRequest = {
  bookId: string
  studyMode: string
  unitId: string
  positionId: string
  ply: number
  physicalPdfPage: number
  printedPage: string
  markUnitRead?: boolean
  addedStudySeconds?: number
}

export type AddBookAnnotationRequest = {
  bookId: string
  unitId?: string
  positionId?: string
  ply?: number
  annotationLayer: 'personal_note' | 'personal_variation' | 'page_reference'
  body: string
  baseFen?: string
  personalVariationInput?: string
  physicalPdfPage?: number | null
  printedPage?: string
}

export type LinkBookPdfAndPageRequest = {
  bookId: string
  privatePdfId?: string | null
  physicalPdfPage?: number | null
  printedPageLabel?: string
  sectionId?: string | null
  diagramIdentifier?: string
  excerptReferenceNote?: string
  diagramFen?: string
  diagramUnitId?: string
  diagramTitle?: string
  knownMoveHistoryUci?: string
  castlingExplicitInSource?: boolean
  enPassantExplicitInSource?: boolean
  moveCountersExplicitInSource?: boolean
}

export type SubmitBookAttemptRequest = {
  bookId: string
  unitId: string
  exerciseId: string
  studyMode: string
  submittedMove?: string
  submittedLine?: string
  submittedChoice?: string
  submittedVerdict?: string
  submittedTargetSquare?: string
  submittedReasoning?: string
  hintsUsed?: number
  elapsedMs?: number
}

export type SubmitBookAttemptResult = {
  passed: boolean
  scorePct: number
  verdictCode: string
  verdictLabel: string
  explanationOriginal: string
  refutationOrMainlineSan: string
  srsState: string
  srsStability: number
  srsScheduledDays: number
  updatedProgress: BookProgressView
}

// ============================================================================
// Onboarding Personalizado, Metas, "Treino de hoje" e "Minha evolução" (v19)
// ============================================================================

export type PlayerRatingEntry = {
  id: number
  profileKey: number
  platform: string
  modality: string
  ratingValue: number
  source: string
  isProvisional: boolean
  referenceDate: string
  notes: string
  recordedAtMs: number
}

export type RatingEntryInput = {
  profileKey?: number | null
  platform: string
  modality: string
  ratingValue: number
  source?: string
  isProvisional?: boolean
  referenceDate?: string
  notes?: string
}

export type TrainingGoalEntry = {
  id: number
  profileKey: number
  goalKind: string
  horizon: string
  horizonMonths: number
  title: string
  platform: string
  modality: string
  baselineRating: number | null
  targetRating: number | null
  targetNumericValue: number | null
  currentNumericValue: number
  targetDate: string
  priority: number
  status: string
  realismNote: string
  createdAtMs: number
  updatedAtMs: number
}

export type TrainingGoalInput = {
  id?: number | null
  profileKey?: number | null
  goalKind: string
  horizon?: string
  horizonMonths?: number
  title: string
  platform?: string
  modality?: string
  baselineRating?: number | null
  targetRating?: number | null
  targetNumericValue?: number | null
  currentNumericValue?: number
  targetDate?: string
  priority?: number
  status?: string
}

export type DayAvailabilityEntry = {
  dayOfWeek: number
  dayCode: string
  dayLabel: string
  minutes: number
  isRestDay: boolean
  preferredSlot: string
}

export type OnboardingStateView = {
  profileKey: number
  status: 'not_started' | 'in_progress' | 'skipped' | 'completed'
  currentStep: number
  primaryGoal: string
  secondaryGoals: string[]
  customGoalText: string
  experienceLevel: string
  priorityModalities: string[]
  studyPreferences: string[]
  preferredTimeOfDay: string
  maxSessionMinutes: number
  preferShortSessions: boolean
  variableAvailability: boolean
  draftJson: string
  diagnosticAssessmentId: number | null
  startedAtMs: number | null
  completedAtMs: number | null
  updatedAtMs: number
  hasExistingActivity: boolean
  weeklyTotalMinutes: number
  ratings: PlayerRatingEntry[]
  goals: TrainingGoalEntry[]
  availability: DayAvailabilityEntry[]
}

export type SaveOnboardingDraftRequest = {
  profileKey?: number | null
  currentStep: number
  primaryGoal?: string
  secondaryGoals?: string[]
  customGoalText?: string
  experienceLevel?: string
  priorityModalities?: string[]
  studyPreferences?: string[]
  preferredTimeOfDay?: string
  maxSessionMinutes?: number
  preferShortSessions?: boolean
  variableAvailability?: boolean
  draftJson?: string
  diagnosticAssessmentId?: number | null
}

export type OnboardingTournamentInput = {
  name: string
  startDate: string
  modality: string
  timeControl?: string
  roundsCount?: number
  objectives?: string
}

export type CompleteOnboardingRequest = {
  profileKey?: number | null
  primaryGoal: string
  secondaryGoals: string[]
  customGoalText: string
  experienceLevel: string
  priorityModalities: string[]
  studyPreferences: string[]
  preferredTimeOfDay: string
  maxSessionMinutes: number
  preferShortSessions: boolean
  variableAvailability: boolean
  diagnosticAssessmentId?: number | null
  ratings: RatingEntryInput[]
  goals: TrainingGoalInput[]
  availability: DayAvailabilityEntry[]
  upcomingTournament?: OnboardingTournamentInput | null
}

export type DailyTrainingTaskView = {
  id: number
  profileKey: number
  dateYmd: string
  sortOrder: number
  pillar: string
  title: string
  subtitle: string
  reason: string
  plannedMinutes: number
  actualMinutes: number
  status: 'pending' | 'in_progress' | 'paused' | 'partial' | 'completed' | 'skipped'
  targetView: string
  targetPayloadJson: string
  startedAtMs: number | null
  completedAtMs: number | null
  updatedAtMs: number
}

export type TodayWorkoutView = {
  profileKey: number
  dateYmd: string
  dayLabel: string
  isRestDay: boolean
  plannedTotalMinutes: number
  completedMinutes: number
  completedTasks: number
  totalTasks: number
  progressPct: number
  missedYesterdayNotice: string | null
  adaptationSummary: string | null
  tasks: DailyTrainingTaskView[]
}

export type UpdateDailyTaskRequest = {
  taskId: number
  action: 'start' | 'pause' | 'resume' | 'complete' | 'partial' | 'skip' | 'swap' | 'duration' | 'reorder'
  actualMinutes?: number | null
  plannedMinutes?: number | null
  newPillar?: string | null
  direction?: number | null
}

export type RatingSeriesPoint = {
  date: string
  value: number
  source: string
  isProvisional: boolean
}

export type RatingSeriesView = {
  platform: string
  modality: string
  latestValue: number
  deltaFromFirst: number
  isProvisional: boolean
  points: RatingSeriesPoint[]
}

export type WeeklyDayOverview = {
  dayOfWeek: number
  dayCode: string
  dayLabel: string
  dateYmd: string
  isToday: boolean
  isRestDay: boolean
  plannedMinutes: number
  completedMinutes: number
  focusAreas: string[]
}

export type PedagogicalAchievementView = {
  achievementKey: string
  title: string
  description: string
  category: string
  unlockedAtMs: number
}

export type WeeklyReviewSummary = {
  completedSummary: string
  improvedSummary: string
  attentionSummary: string
  nextAdjustmentSummary: string
}

export type EvolutionOverviewView = {
  profileKey: number
  streakDays: number
  streakNote: string
  studyMinutes7d: number
  studyMinutes30d: number
  weeklyBudgetMinutes: number
  weeklyCompletionPct: number
  tasksCompleted7d: number
  exercisesSolved7d: number
  avgAccuracyPct: number | null
  recentBlundersPerGame: number | null
  masteredLessonsCount: number
  ratingSeries: RatingSeriesView[]
  goals: TrainingGoalEntry[]
  weeklyDays: WeeklyDayOverview[]
  weeklyReview: WeeklyReviewSummary
  recentAdjustments: string[]
  achievements: PedagogicalAchievementView[]
}

export function describeError(error: unknown) {
  return error instanceof Error ? error.message : String(error)
}
