import { importStudy } from './chess'

export const GAME_RESULTS = ['1-0', '0-1', '1/2-1/2', '*'] as const
export type GameResult = typeof GAME_RESULTS[number]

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
}

export type GameSummary = Pick<GameInput, 'white' | 'black' | 'event' | 'playedOn' | 'result'> & {
  id: number
  plyCount: number
  sources: ('chesscom' | 'lichess')[]
}

export type GameQuery = { beforeId: number | null; search: string; result: GameResult | null }
export type GamePage = { games: GameSummary[]; nextCursor: number | null }
export type ImportCounts = { inserted: number; duplicates: number }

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
  }
}
