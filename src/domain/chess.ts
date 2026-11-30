import { Chess, DEFAULT_POSITION, validateFen, type Color, type Move, type Square } from 'chess.js'

export const MAX_PGN_BYTES = 256 * 1024
export type Promotion = 'q' | 'r' | 'b' | 'n'
export type Format = 'pgn' | 'fen'

export type Study = {
  pgn: string
  root: string
  moves: Move[]
  white: string
  black: string
  headers: Record<string, string>
  hasVariations: boolean
}

export function loadFen(input: string): Chess {
  const fen = input.trim()
  const fields = fen.split(/ +/)
  const [placement, , castling, ep, halfmove, fullmove] = fields
  const validCounter = (value: string) => /^\d+$/.test(value) && Number(value) <= 100_000
  if (fields.length !== 6 || fen.length > 128 || !/^[ -~]+$/.test(fen)
    || !validCounter(halfmove) || !validCounter(fullmove) || Number(fullmove) < 1
    || !validateFen(fields.join(' ')).ok || /(^|\/)[^/]*[1-8][1-8]/.test(placement)) {
    throw new Error('FEN inválida. Verifique os seis campos da posição.')
  }

  const game = new Chess(fields.join(' '))
  const squares = game.board().flat().filter((piece) => piece !== null)
  const previous: Color = game.turn() === 'w' ? 'b' : 'w'
  const king = squares.find((piece) => piece.type === 'k' && piece.color === previous)!
  if (game.isAttacked(king.square, game.turn())) {
    throw new Error('FEN inválida. O lado que acabou de jogar está em xeque.')
  }
  for (const color of ['w', 'b'] as const) {
    const pieces = squares.filter((piece) => piece.color === color)
    if (pieces.length > 16 || pieces.filter((piece) => piece.type === 'p').length > 8) {
      throw new Error('FEN inválida. Há peças ou peões em excesso.')
    }
    const rank = color === 'w' ? '1' : '8'
    const rights = color === 'w' ? ['K', 'Q'] : ['k', 'q']
    for (const [index, file] of ['h', 'a'].entries()) {
      if (castling.includes(rights[index])) {
        const rook = game.get(`${file}${rank}` as Square)
        const homeKing = game.get(`e${rank}` as Square)
        if (rook?.type !== 'r' || rook.color !== color || homeKing?.type !== 'k' || homeKing.color !== color) {
          throw new Error('FEN inválida. Os direitos de roque exigem rei e torre nas casas de origem.')
        }
      }
    }
  }
  if (ep !== '-') {
    const [file, rank] = ep
    const [target, pawnRank, origin] = game.turn() === 'w' ? ['6', '5', '7'] : ['3', '4', '2']
    const pawn = game.get(`${file}${pawnRank}` as Square)
    if (rank !== target || pawn?.type !== 'p' || pawn.color !== previous
      || game.get(ep as Square) || game.get(`${file}${origin}` as Square) || Number(halfmove) !== 0) {
      throw new Error('FEN inválida. A casa de en passant não é compatível com a posição.')
    }
  }
  return game
}

function toStudy(game: Chess, pgn = game.pgn(), hasVariations = false): Study {
  const moves = game.history({ verbose: true })
  const header = game.getHeaders()
  const name = (value?: string) => value && value !== '?' ? value : ''
  return {
    pgn, moves, hasVariations, headers: header,
    root: moves[0]?.before ?? game.fen({ forceEnpassantSquare: true }),
    white: name(header.White),
    black: name(header.Black),
  }
}

export function newStudy(): Study {
  return toStudy(new Chess())
}

export function importStudy(input: string, format: Format): Study {
  if (format === 'fen') return toStudy(loadFen(input))
  // Ignora parênteses em comentários e cabeçalhos ao detectar variantes.
  const pgn = input.trim()
  if (!pgn || new TextEncoder().encode(pgn).length > MAX_PGN_BYTES) {
    throw new Error('Informe um PGN de até 256 KiB.')
  }
  const movetext = pgn.replace(/\{[^}]*\}|;[^\r\n]*|^%[^\r\n]*|^\s*\[.*\]\s*$/gm, ' ')
  const hasVariations = movetext.includes('(')
  const game = new Chess()
  try {
    game.loadPgn(pgn, { strict: true })
  } catch {
    throw new Error('PGN inválido. Importe uma única partida em notação algébrica padrão.')
  }
  const header = game.getHeaders()
  if (header.Variant && !/^(standard|chess|normal)$/i.test(header.Variant)) {
    throw new Error('Apenas partidas de xadrez clássico são aceitas.')
  }
  if (header.FEN) {
    if (header.SetUp !== '1') {
      throw new Error('Um PGN com FEN exige o cabeçalho SetUp "1".')
    }
    loadFen(header.FEN)
  }
  const study = toStudy(game, pgn, hasVariations)
  loadFen(study.root)
  return study
}

export function positionAt(study: Study, cursor: number): Chess {
  const position = new Chess(study.root)
  for (const move of study.moves.slice(0, cursor)) position.move(move)
  return position
}

export function appendMove(study: Study, from: Square, to: Square, promotion?: Promotion): Study {
  if (study.hasVariations) {
    throw new Error('O PGN tem variantes. Abra a FEN atual em uma nova sessão para continuar a posição.')
  }
  const game = new Chess(DEFAULT_POSITION)
  game.loadPgn(study.pgn, { strict: true })
  game.move({ from, to, promotion })
  const result = game.isCheckmate() ? (game.turn() === 'w' ? '0-1' : '1-0') : '*'
  game.setHeader('Result', game.isStalemate() || game.isInsufficientMaterial() ? '1/2-1/2' : result)
  return toStudy(game)
}

export function positionLabel(position: Chess) {
  const turn = position.turn() === 'w' ? 'Brancas' : 'Pretas'
  if (position.isCheckmate()) return 'Xeque-mate'
  if (position.isStalemate()) return 'Empate por afogamento'
  if (position.isInsufficientMaterial()) return 'Empate por material insuficiente'
  if (position.isThreefoldRepetition() || position.isDrawByFiftyMoves()) return 'Empate reivindicável'
  if (position.isCheck()) return `${turn} em xeque`
  return `${turn} a jogar`
}

export function parseUciArrow(uci?: string | null): { from: Square; to: Square } | null {
  if (!uci || !/^[a-h][1-8][a-h][1-8][qrbn]?$/.test(uci)) return null
  return { from: uci.slice(0, 2) as Square, to: uci.slice(2, 4) as Square }
}

export function formatVariation(fen: string, uci: string[]): string {
  let game: Chess
  try {
    game = new Chess(fen)
  } catch {
    return ''
  }
  const san: string[] = []
  for (const move of uci) {
    try {
      const [number, turn] = [Number(game.fen().split(' ')[5]), game.turn()]
      const played = game.move(move)
      if (turn === 'w') san.push(`${number}. ${played.san}`)
      else san.push(san.length ? played.san : `${number}... ${played.san}`)
    } catch {
      return ''
    }
  }
  return san.join(' ')
}
