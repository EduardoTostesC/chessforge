import { invoke, isTauri } from '@tauri-apps/api/core'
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
}
export type Workspace = { pgn: string; cursor: number; flipped: boolean }
type LocalData = { settings: Settings; workspace: Workspace | null }

export type PositionHistory = { rootFen: string; moves: string[] }

export type EngineOptions = {
  depth: number
  timeMs: number
  multiPv: number
  threads: number
  hashMb: number
}

export type EngineLine = {
  rank: number
  depth: number
  score: { kind: 'cp' | 'mate'; value: number }
  bound: 'upper' | 'lower' | null
  pv: string[]
  nodes: number | null
  nps: number | null
  wdl: [number, number, number] | null
}

export type Analysis = { engine: string; bestMove: string | null; lines: EngineLine[] }

export const defaultSettings: Settings = { enginePath: null, theme: 'dark', syncOnStartup: false }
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
  analyze: (fen: string, options: EngineOptions, history?: PositionHistory) =>
    invoke<Analysis>('analyze_position', history?.moves.length ? { fen, options, history } : { fen, options }),
  cancel: () => invoke<void>('cancel_analysis'),
  chooseStockfish: () => open({ title: 'Selecionar Stockfish', filters: [{ name: 'Executável Windows', extensions: ['exe'] }] }),
}

export function describeError(error: unknown) {
  return error instanceof Error ? error.message : String(error)
}
