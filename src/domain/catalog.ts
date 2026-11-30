import { importStudy } from './chess'

export const GAME_RESULTS = ['1-0', '0-1', '1/2-1/2', '*'] as const
export type GameResult = typeof GAME_RESULTS[number]
export type SourceFilter = 'pgn' | 'chesscom' | 'lichess'
export type GameOwnership = 'personal' | 'reference' | 'opponent'
export type PlayerColor = 'white' | 'black'
export type PlayerOutcomeFilter = 'win' | 'draw' | 'loss'
export type AnalysisStatusFilter = 'pending' | 'analyzed'
export type CatalogSort = 'imported_desc' | 'played_desc' | 'played_asc' | 'rating_desc'

export const NORMALIZED_MODALITIES = [
  'Classical',
  'Rapid',
  'Blitz',
  'Bullet',
  'UltraBullet',
  'Correspondence',
  'Unknown',
] as const
export type NormalizedModality = typeof NORMALIZED_MODALITIES[number]

export type PageCursor = {
  sortValue: number
  id: number
}

export type PlayerAccount = {
  id: number
  profileId: number
  platform: 'chesscom' | 'lichess'
  username: string
  displayUsername: string
  autoSync: boolean
  lastSyncedAtMs: number | null
  lastReconciledAtMs: number | null
  gameCount: number
}

export type PlayerProfile = {
  id: number
  displayName: string
  isPrimary: boolean
  accounts: PlayerAccount[]
  personalGameCount: number
}

export type ProfileInput = {
  id?: number | null
  displayName: string
  isPrimary?: boolean
}

export type AccountInput = {
  id?: number | null
  profileId: number
  platform: 'chesscom' | 'lichess'
  username: string
  autoSync?: boolean
}

export type DeletedTombstone = {
  platform: 'chesscom' | 'lichess'
  externalId: string
  deletedAt: string
  white: string
  black: string
  playedOn: string
  sourceUrl: string
  hasPgnSnapshot: boolean
  pgn: string
}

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
  openingName?: string
  termination?: string
  sourceUrl?: string
  ownership?: GameOwnership | null | null
  profileId?: number | null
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
  ownership?: GameOwnership | null
  profileId?: number | null
  playerColor?: PlayerColor | null
  playedAtMs?: number | null
  endedAtMs?: number | null
  rawModality?: string
  normalizedModality?: NormalizedModality
  modalityMethod?: string
  timeControlRaw?: string
  timeControlNormalized?: string
  initialTimeSec?: number | null
  incrementSec?: number | null
  timeControlOrigin?: string
  termination?: string
  openingName?: string
  rated?: boolean | null
  sourceUrl?: string
  hasClocks?: boolean
  analysisStatus?: AnalysisStatusFilter
}

export type GameQuery = {
  beforeId?: number | null
  cursor?: PageCursor | null
  sortBy?: CatalogSort
  search: string
  result: GameResult | null
  source?: SourceFilter | null
  profileId?: number | null
  accountId?: number | null
  ownership?: GameOwnership | null | null
  modality?: NormalizedModality | null
  dateFrom?: string | null
  dateTo?: string | null
  playerOutcome?: PlayerOutcomeFilter | null
  playerColor?: PlayerColor | null
  minRating?: number | null
  maxRating?: number | null
  opening?: string | null
  opponent?: string | null
  analysisStatus?: AnalysisStatusFilter | null
}

export type GamePage = {
  games: GameSummary[]
  nextCursor: number | null
  nextPageCursor?: PageCursor | null
  totalCount: number
}

export type ImportCounts = { inserted: number; duplicates: number }
export type StudioOverview = {
  totalGames: number
  localPgnGames: number
  chesscomGames: number
  lichessGames: number
  recentGames: GameSummary[]
}

const MODALITY_LABELS: Record<string, string> = {
  Classical: 'Clássica',
  Rapid: 'Rápida',
  Blitz: 'Blitz',
  Bullet: 'Bullet',
  UltraBullet: 'UltraBullet',
  Correspondence: 'Correspondência',
  Unknown: 'Desconhecida',
  ultraBullet: 'UltraBullet',
  bullet: 'Bullet',
  blitz: 'Blitz',
  rapid: 'Rápidas',
  classical: 'Clássicas',
  correspondence: 'Correspondência',
  daily: 'Diária',
}

const OWNERSHIP_LABELS: Record<GameOwnership, string> = {
  personal: 'Pessoal',
  reference: 'Referência',
  opponent: 'Adversário',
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

export function formatOwnership(ownership?: GameOwnership | null, color?: PlayerColor | null): string {
  if (ownership === 'personal') {
    if (color === 'white') return 'Você · Brancas'
    if (color === 'black') return 'Você · Pretas'
    return 'Pessoal'
  }
  return ownership ? OWNERSHIP_LABELS[ownership] : 'Referência'
}

export function formatModalityTooltip(game: Pick<GameSummary, 'normalizedModality' | 'rawModality' | 'modalityMethod'>): string {
  const parts: string[] = []
  if (game.normalizedModality) parts.push(`Normalizada: ${formatModality(game.normalizedModality)}`)
  if (game.rawModality) parts.push(`Plataforma: ${game.rawModality}`)
  if (game.modalityMethod) parts.push(`Critério: ${game.modalityMethod}`)
  return parts.join(' · ')
}

export function formatTimeControl(raw?: string | null): string {
  if (!raw) return ''
  const value = raw.trim()
  if (!value || value === '-' || value === '?') return ''
  if (value.includes(':')) {
    // Controle composto presencial (ex.: 40/5400+30:1800+30 → 40/90m+30:30m+30).
    return value
      .split(':')
      .map((part) => {
        const match = /^(?:(\d+)\/)?(\d+)(?:\+(\d+))?$/.exec(part.trim())
        if (!match) return part.trim()
        const moves = match[1] ? `${match[1]}/` : ''
        const seconds = Number(match[2])
        const inc = match[3] ? Number(match[3]) : 0
        const base = seconds >= 60 && seconds % 60 === 0 ? `${seconds / 60}m` : `${seconds}s`
        return `${moves}${base}${inc ? `+${inc}` : ''}`
      })
      .join(' : ')
  }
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

function parseOpeningName(headers: Record<string, string>): string {
  const opening = headers.Opening?.trim()
  if (opening && opening !== '?' && opening !== '-') return opening.slice(0, 256)
  const ecoUrl = headers.ECOUrl?.trim()
  if (ecoUrl) {
    const slug = ecoUrl.replace(/\/+$/, '').split('/').at(-1)
    if (slug && !slug.startsWith('http')) return slug.replace(/-/g, ' ').slice(0, 256)
  }
  return ''
}

export function catalogGame(
  pgn: string,
  options?: { ownership?: GameOwnership | null; profileId?: number | null },
): GameInput {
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
  const rawUrl = tag('Link') || tag('Site')
  const sourceUrl = /^https?:\/\//i.test(rawUrl) && rawUrl.length <= 512 ? rawUrl : ''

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
    openingName: parseOpeningName(headers),
    termination: tag('Termination').slice(0, 256),
    sourceUrl,
    ownership: options?.ownership ?? null,
    profileId: options?.profileId ?? null,
  }
}
