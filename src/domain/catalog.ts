import { importStudy } from './chess'

export const GAME_RESULTS = ['1-0', '0-1', '1/2-1/2', '*'] as const
export type GameResult = typeof GAME_RESULTS[number]
export type SourceFilter = 'pgn' | 'chesscom' | 'lichess'

export type GameInput = {
  pgn: string
  initialFen: string
  moves: string[]
  white: string
  black: string
  event: string
  site: string
  playedOn: string
  round: string
  result: GameResult
  eco?: string
  whiteElo?: number | null
  blackElo?: number | null
  timeControl?: string
}

export type GameSummary = Pick<GameInput, 'white' | 'black' | 'event' | 'playedOn' | 'result'> & {
  id: number
  plyCount: number
  sources: ('chesscom' | 'lichess')[]
  eco?: string
  whiteRating?: number | null
  blackRating?: number | null
  modality?: string | null
  timeControl?: string
}

export type GameQuery = {
  beforeId: number | null
  search: string
  result: GameResult | null
  source?: SourceFilter | null
}
export type GamePage = { games: GameSummary[]; nextCursor: number | null; totalCount: number }
export type ImportCounts = { inserted: number; duplicates: number }
export type StudioOverview = {
  totalGames: number
  localPgnGames: number
  chesscomGames: number
  lichessGames: number
  recentGames: GameSummary[]
}

const MODALITY_LABELS: Record<string, string> = {
  ultraBullet: 'UltraBullet',
  bullet: 'Bullet',
  blitz: 'Blitz',
  rapid: 'Rápidas',
  classical: 'Clássicas',
  correspondence: 'Correspondência',
  daily: 'Diária',
}

export function formatResultBadge(result: GameResult): string {
  if (result === '1/2-1/2') return '½-½'
  if (result === '*') return '—'
  return result
}

export function formatModality(modality?: string | null): string {
  if (!modality) return ''
  return MODALITY_LABELS[modality] ?? modality
}

export function formatTimeControl(raw?: string | null): string {
  if (!raw) return ''
  const value = raw.trim()
  if (!value || value === '-' || value === '?') return ''
  const standard = /^(\d+)(?:\+(\d+))?$/.exec(value)
  if (standard) {
    const seconds = Number(standard[1])
    const inc = standard[2] ? Number(standard[2]) : 0
    if (seconds >= 60 && seconds % 60 === 0) {
      return `${seconds / 60}+${inc}`
    }
    return `${seconds}s${inc ? `+${inc}` : ''}`
  }
  const daily = /^1\/(\d+)$/.exec(value)
  if (daily) {
    const days = Math.round(Number(daily[1]) / 86400)
    if (days >= 1) return `${days} ${days === 1 ? 'dia' : 'dias'}/lance`
  }
  return value
}

function parseElo(raw: string): number | null {
  if (!/^\d{2,4}$/.test(raw)) return null
  const num = Number(raw)
  return num <= 4000 ? num : null
}

function parseEco(raw: string): string {
  return /^[A-E]\d{2}$/.test(raw) ? raw : ''
}

export function catalogGame(pgn: string): GameInput {
  const study = importStudy(pgn, 'pgn')
  if (study.moves.length === 0) throw new Error('A partida precisa ter pelo menos um lance.')
  if (study.moves.length > 2048) throw new Error('A partida excede 2.048 meios-lances.')

  const headers = study.headers
  if (headers.FEN && headers.SetUp !== '1') {
    throw new Error('Um PGN com FEN exige o cabeçalho SetUp "1".')
  }
  const tag = (key: string) => {
    const value = headers[key]?.trim() ?? ''
    if (new TextEncoder().encode(value).length > 2048 || /\p{Cc}/u.test(value)) {
      throw new Error('Um cabeçalho PGN é inválido ou longo demais.')
    }
    return /^\?$|^\?{4}\.\?{2}\.\?{2}$/.test(value) ? '' : value
  }
  const result = tag('Result') || '*'
  if (!GAME_RESULTS.includes(result as GameResult)) throw new Error('Resultado PGN inválido.')
  const tc = tag('TimeControl')

  return {
    pgn: study.pgn,
    initialFen: study.root,
    moves: study.moves.map((move) => move.lan),
    white: tag('White'),
    black: tag('Black'),
    event: tag('Event'),
    site: tag('Site'),
    playedOn: tag('Date') || tag('UTCDate'),
    round: tag('Round'),
    result: result as GameResult,
    eco: parseEco(tag('ECO')),
    whiteElo: parseElo(tag('WhiteElo')),
    blackElo: parseElo(tag('BlackElo')),
    timeControl: new TextEncoder().encode(tc).length <= 48 ? tc : '',
  }
}
