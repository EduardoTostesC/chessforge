import { invoke, isTauri } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import type { GameInput, GamePage, GameQuery, ImportCounts, StudioOverview } from '../domain/catalog'

export type Settings = { enginePath: string | null; theme: 'dark' | 'light' }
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

export const defaultSettings: Settings = { enginePath: null, theme: 'dark' }
export const desktopAvailable = isTauri()

export const desktop = {
  load: () => invoke<LocalData>('load_local'),
  saveWorkspace: (workspace: Workspace) => invoke<void>('save_workspace', { workspace }),
  importCatalogGames: (games: GameInput[]) => invoke<ImportCounts>('import_catalog_games', { games }),
  listCatalogGames: (query: GameQuery) => invoke<GamePage>('list_catalog_games', { query }),
  loadCatalogGame: (id: number) => invoke<string>('load_catalog_game', { id }),
  deleteCatalogGame: (id: number) => invoke<void>('delete_catalog_game', { id }),
  loadStudioOverview: () => invoke<StudioOverview>('load_studio_overview'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  analyze: (fen: string, options: EngineOptions, history?: PositionHistory) =>
    invoke<Analysis>('analyze_position', history?.moves.length ? { fen, options, history } : { fen, options }),
  cancel: () => invoke<void>('cancel_analysis'),
  chooseStockfish: () => open({ title: 'Selecionar Stockfish', filters: [{ name: 'Executável Windows', extensions: ['exe'] }] }),
}

export function describeError(error: unknown) {
  return error instanceof Error ? error.message : String(error)
}
