import { Chess } from 'chess.js'
import type { NotationConversionView } from '../infrastructure/desktop'

export const PGN_PREFERENCE_NOTICE_TS =
  'Prefira arquivos PGN fornecidos pelo usuário quando disponíveis, pois são mais confiáveis do que conversão ou extração automática de texto/PDF. Todo resultado convertido requer revisão humana antes de publicação.'

export function validateLibraryPgnWithChessJs(pgn: string): {
  legal: boolean
  initialFen: string
  movesSan: string[]
  movesUci: string[]
  fensByPly: string[]
  error: string | null
} {
  try {
    const chess = new Chess()
    chess.loadPgn(pgn)
    const history = chess.history({ verbose: true })
    const headers = chess.header()
    const initialFen =
      headers.SetUp === '1' && headers.FEN
        ? headers.FEN
        : 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'
    const replay = new Chess(initialFen)
    const fensByPly = [replay.fen()]
    const movesSan: string[] = []
    const movesUci: string[] = []
    for (const mv of history) {
      const played = replay.move(mv.san)
      if (!played) {
        return {
          legal: false,
          initialFen,
          movesSan,
          movesUci,
          fensByPly,
          error: `Lance ilegal '${mv.san}' na validação chess.js.`,
        }
      }
      movesSan.push(played.san)
      movesUci.push(`${played.from}${played.to}${played.promotion ?? ''}`)
      fensByPly.push(replay.fen())
    }
    return { legal: true, initialFen, movesSan, movesUci, fensByPly, error: null }
  } catch (err) {
    return {
      legal: false,
      initialFen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
      movesSan: [],
      movesUci: [],
      fensByPly: [],
      error: err instanceof Error ? err.message : String(err),
    }
  }
}

export function detectPdfEncryptionMarker(bytes: Uint8Array): {
  validHeader: boolean
  hasDrmOrEncryption: boolean
} {
  if (bytes.length < 8) return { validHeader: false, hasDrmOrEncryption: false }
  const head = String.fromCharCode(...bytes.slice(0, 5))
  if (head !== '%PDF-') return { validHeader: false, hasDrmOrEncryption: false }
  // Procura marcador /Encrypt sem contornar DRM
  const needle = [47, 69, 110, 99, 114, 121, 112, 116] // "/Encrypt"
  for (let i = 0; i <= bytes.length - needle.length; i++) {
    let match = true
    for (let j = 0; j < needle.length; j++) {
      if (bytes[i + j] !== needle[j]) {
        match = false
        break
      }
    }
    if (match) return { validHeader: true, hasDrmOrEncryption: true }
  }
  return { validHeader: true, hasDrmOrEncryption: false }
}

const DESC_FILES_EN: Record<string, string[]> = {
  QR: ['a'],
  QN: ['b'],
  QKT: ['b'],
  QB: ['c'],
  Q: ['d'],
  K: ['e'],
  KB: ['f'],
  KN: ['g'],
  KKT: ['g'],
  KR: ['h'],
  R: ['a', 'h'],
  N: ['b', 'g'],
  KT: ['b', 'g'],
  B: ['c', 'f'],
}

const DESC_FILES_PT: Record<string, string[]> = {
  TD: ['a'],
  CD: ['b'],
  BD: ['c'],
  D: ['d'],
  R: ['e'],
  BR: ['f'],
  CR: ['g'],
  TR: ['h'],
  T: ['a', 'h'],
  C: ['b', 'g'],
  B: ['c', 'f'],
}

const DESC_PIECE_EN: Record<string, string> = {
  P: 'p',
  N: 'n',
  KT: 'n',
  KN: 'n',
  QN: 'n',
  B: 'b',
  KB: 'b',
  QB: 'b',
  R: 'r',
  KR: 'r',
  QR: 'r',
  Q: 'q',
  K: 'k',
}

const DESC_PIECE_PT: Record<string, string> = {
  P: 'p',
  C: 'n',
  CR: 'n',
  CD: 'n',
  B: 'b',
  BR: 'b',
  BD: 'b',
  T: 'r',
  TR: 'r',
  TD: 'r',
  D: 'q',
  R: 'k',
}

function normalizeFigurineAndPt(tok: string): string {
  let s = tok
    .replace(/[♔♚]/g, 'K')
    .replace(/[♕♛]/g, 'Q')
    .replace(/[♖♜]/g, 'R')
    .replace(/[♗♝]/g, 'B')
    .replace(/[♘♞]/g, 'N')
    .replace(/×/g, 'x')
    .replace(/[–—−]/g, '-')
    .replace('0-0-0', 'O-O-O')
    .replace('0-0', 'O-O')
  if (s.startsWith('D')) s = `Q${s.slice(1)}`
  else if (s.startsWith('T')) s = `R${s.slice(1)}`
  else if (s.startsWith('C')) s = `N${s.slice(1)}`
  else if (s.startsWith('R') && s.length >= 2 && s[1] !== '-') s = `K${s.slice(1)}`
  return s
}

function tryDescriptiveWithChessJs(
  chess: Chess,
  rawTok: string,
  portuguese: boolean,
): { san: string; uci: string; warning?: string } | null {
  const up = rawTok
    .replace(/[–—−]/g, '-')
    .replace(/×/g, 'x')
    .replace(/[!?+#]+$/, '')
    .replace(/ch$/i, '')
    .toUpperCase()
  if (up === 'O-O' || up === '0-0' || up === 'CASTLES' || up === 'CASTLES(K)') {
    try {
      const m = chess.move('O-O')
      if (m) return { san: m.san, uci: `${m.from}${m.to}` }
    } catch {
      return null
    }
  }
  if (up === 'O-O-O' || up === '0-0-0' || up === 'CASTLES(Q)' || up === 'CASTLES(QR)') {
    try {
      const m = chess.move('O-O-O')
      if (m) return { san: m.san, uci: `${m.from}${m.to}` }
    } catch {
      return null
    }
  }

  const legal = chess.moves({ verbose: true })
  const isWhite = chess.turn() === 'w'

  if (up.includes('-')) {
    const [lhs, rhs] = up.split('-', 2)
    const piece = portuguese
      ? (DESC_PIECE_PT[lhs] ?? DESC_PIECE_EN[lhs])
      : (DESC_PIECE_EN[lhs] ?? DESC_PIECE_PT[lhs])
    if (!piece || !rhs) return null

    let rankDigit = 0
    let fileCode = ''
    if (/[1-8]$/.test(rhs)) {
      rankDigit = Number(rhs[rhs.length - 1])
      fileCode = rhs.slice(0, -1)
    } else if (/^[1-8]/.test(rhs)) {
      rankDigit = Number(rhs[0])
      fileCode = rhs.slice(1)
    }
    if (rankDigit < 1 || rankDigit > 8) return null
    const targetRank = String(isWhite ? rankDigit : 9 - rankDigit)
    const files = portuguese
      ? (DESC_FILES_PT[fileCode] ?? DESC_FILES_EN[fileCode] ?? [])
      : (DESC_FILES_EN[fileCode] ?? DESC_FILES_PT[fileCode] ?? [])
    if (files.length === 0) return null

    const matches = legal.filter(
      (m) =>
        m.piece === piece &&
        !m.captured &&
        m.to[1] === targetRank &&
        files.includes(m.to[0]),
    )
    if (matches.length >= 1) {
      const chosen = chess.move(matches[0].san)
      return {
        san: chosen.san,
        uci: `${chosen.from}${chosen.to}${chosen.promotion ?? ''}`,
        warning:
          matches.length > 1
            ? `Token descritivo ambíguo '${rawTok}' (${matches.length} opções legais); escolhido ${chosen.san} — revisão humana obrigatória.`
            : undefined,
      }
    }
  } else if (up.includes('X')) {
    const [lhs, rhs] = up.split('X', 2)
    const atk = portuguese
      ? (DESC_PIECE_PT[lhs] ?? DESC_PIECE_EN[lhs])
      : (DESC_PIECE_EN[lhs] ?? DESC_PIECE_PT[lhs])
    const tgt = portuguese
      ? (DESC_PIECE_PT[rhs] ?? DESC_PIECE_EN[rhs])
      : (DESC_PIECE_EN[rhs] ?? DESC_PIECE_PT[rhs])
    if (!atk || !tgt) return null
    const matches = legal.filter((m) => m.piece === atk && m.captured === tgt)
    if (matches.length >= 1) {
      const chosen = chess.move(matches[0].san)
      return {
        san: chosen.san,
        uci: `${chosen.from}${chosen.to}${chosen.promotion ?? ''}`,
        warning:
          matches.length > 1
            ? `Captura descritiva ambígua '${rawTok}' (${matches.length} opções); escolhido ${chosen.san} — revisão humana obrigatória.`
            : undefined,
      }
    }
  }
  return null
}

export function convertNotationLocallyWithChessJs(
  rawInput: string,
  sourceNotationKind:
    | 'algebraic_pgn'
    | 'descriptive_english'
    | 'descriptive_portuguese'
    | 'mixed_text_extract',
  startFen?: string | null,
): NotationConversionView {
  const extractedFens: string[] = []
  for (const line of rawInput.split(/\r?\n/)) {
    const cand = line
      .trim()
      .replace(/^\[FEN\s+"/i, '')
      .replace(/^FEN:\s*/i, '')
      .replace(/"\]$/, '')
      .trim()
    if (cand.split(/\s+/).length === 6 && cand.split('/').length === 8) {
      try {
        new Chess(cand)
        if (!extractedFens.includes(cand)) extractedFens.push(cand)
      } catch {
        // ignora
      }
    }
  }

  const initFen =
    (startFen && startFen.trim()) ||
    extractedFens[0] ||
    'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'
  const chess = new Chess(initFen)
  const body = rawInput
    .split(/\r?\n/)
    .filter((l) => !/^\[.*\]$/.test(l.trim()))
    .join(' ')

  const warnings: string[] = []
  const movesSan: string[] = []
  const movesUci: string[] = []
  const pgnTokens: string[] = []
  const preferPt = sourceNotationKind === 'descriptive_portuguese'

  // Tokenizador simples preservando comentários {...}
  const regex = /\{[^}]*\}|\([^)]*\)|\S+/g
  let ply = 0
  for (const match of body.matchAll(regex)) {
    const rawTok = match[0].trim()
    if (!rawTok || rawTok === '1-0' || rawTok === '0-1' || rawTok === '1/2-1/2' || rawTok === '*') {
      continue
    }
    if (rawTok.startsWith('{')) {
      pgnTokens.push(rawTok)
      continue
    }
    if (rawTok.startsWith('(')) {
      pgnTokens.push(`{Variante detectada (revisar): ${rawTok}}`)
      warnings.push(`Variante preservada como nota para conferência humana: ${rawTok}`)
      continue
    }
    const stripped = rawTok.replace(/^[0-9.]+/, '').replace(/[;,]+$/, '')
    if (!stripped) continue
    const cleanPart = stripped.replace(/[!?]+$/, '')
    const nag = stripped.slice(cleanPart.length)

    let played: { san: string; uci: string } | null = null
    if (
      sourceNotationKind === 'descriptive_english' ||
      sourceNotationKind === 'descriptive_portuguese'
    ) {
      const d = tryDescriptiveWithChessJs(chess, cleanPart, preferPt)
      if (d) {
        if (d.warning) warnings.push(d.warning)
        played = { san: d.san, uci: d.uci }
      }
    }
    if (!played) {
      const norm = normalizeFigurineAndPt(cleanPart)
      try {
        const m = chess.move(norm)
        if (m) played = { san: m.san, uci: `${m.from}${m.to}${m.promotion ?? ''}` }
      } catch {
        const d = tryDescriptiveWithChessJs(chess, cleanPart, false)
        if (d) {
          if (d.warning) warnings.push(d.warning)
          played = { san: d.san, uci: d.uci }
        }
      }
    }

    if (played) {
      if (ply % 2 === 0) pgnTokens.push(`${Math.floor(ply / 2) + 1}.`)
      pgnTokens.push(`${played.san}${nag}`)
      movesSan.push(played.san)
      movesUci.push(played.uci)
      ply += 1
    } else {
      warnings.push(`Token não reconhecido ou ilegal '${rawTok}' no ply ${ply + 1} — requer revisão humana.`)
    }
  }

  return {
    id: null,
    pdfId: null,
    pageNumber: null,
    sourceNotationKind,
    rawInput,
    convertedPgn: pgnTokens.join(' '),
    movesSan,
    movesUci,
    resultingFen: chess.fen(),
    extractedFens,
    warnings,
    requiresHumanReview: true,
    humanReviewed: false,
    reviewerNotes: '',
    pgnPreferenceNotice: PGN_PREFERENCE_NOTICE_TS,
  }
}
