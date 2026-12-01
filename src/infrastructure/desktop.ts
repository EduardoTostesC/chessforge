import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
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

export const defaultSettings: Settings = {
  enginePath: null,
  theme: 'dark',
  syncOnStartup: false,
  analysisThreads: 2,
  analysisHashMb: 64,
  backgroundAnalysisThreads: 1,
}
export const desktopAvailable = isTauri()

export const desktop = {
  load: () => invoke<LocalData>('load_local'),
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
  chooseStockfish: () => open({ title: 'Selecionar Stockfish', filters: [{ name: 'Executável Windows', extensions: ['exe'] }] }),
}

export function describeError(error: unknown) {
  return error instanceof Error ? error.message : String(error)
}
