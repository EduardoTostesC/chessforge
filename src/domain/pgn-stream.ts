import { MAX_PGN_BYTES } from './chess'
import { GAME_RESULTS } from './catalog'

function utf8Bytes(char: string): number {
  const code = char.codePointAt(0) ?? 0
  if (code <= 0x7f) return 1
  if (code <= 0x7ff) return 2
  if (code <= 0xffff) return 3
  return 4
}

export async function* pgnRecords(chunks: AsyncIterable<string>) {
  let game = ''
  let bytes = 0
  let pendingSpace = ''
  let pendingSpaceBytes = 0
  let truncated = false
  let mode: 'text' | 'tag' | 'brace' | 'line' = 'text'
  let quoted = false
  let escaped = false
  let variations = 0
  let token = ''
  let movetext = false
  let ended = false
  let hasTags = false
  let sawBlankAfterTag = false
  let lineStart = true
  let lineHadContent = false
  let prevWasCr = false

  function finishToken() {
    if (!token) return
    ended = GAME_RESULTS.some((result) => result === token)
    movetext = true
    token = ''
  }

  function takeRecord() {
    const record = { pgn: game.trim(), truncated }
    game = ''
    bytes = 0
    pendingSpace = ''
    pendingSpaceBytes = 0
    truncated = false
    mode = 'text'
    quoted = false
    escaped = false
    variations = 0
    token = ''
    movetext = false
    ended = false
    hasTags = false
    sawBlankAfterTag = false
    lineHadContent = false
    return record
  }

  for await (const chunk of chunks) {
    for (const char of chunk) {
      const isCr = char === '\r'
      const isLf = char === '\n'
      const isNewline = isCr || isLf
      const ignoredLine = lineStart && char === '%'
      if (isNewline) {
        if (!(isLf && prevWasCr)) {
          if (!lineHadContent && hasTags && !movetext && mode === 'text') {
            sawBlankAfterTag = true
          }
          lineHadContent = false
        }
        lineStart = true
      } else {
        if (!/\s/.test(char)) lineHadContent = true
        lineStart = false
      }
      prevWasCr = isCr

      if (mode === 'tag') {
        if (isNewline) {
          // Tags PGN válidas não atravessam quebra de linha; evita travamento com aspas abertas.
          mode = 'text'
          quoted = false
          escaped = false
        } else if (escaped) {
          escaped = false
        } else if (quoted && char === '\\') {
          escaped = true
        } else if (char === '"') {
          quoted = !quoted
        } else if (char === ']' && !quoted) {
          mode = 'text'
        }
      } else if (mode === 'brace') {
        if (char === '}') mode = 'text'
      } else if (mode === 'line') {
        if (isNewline) mode = 'text'
      } else if (char === '{' || char === ';' || ignoredLine) {
        finishToken()
        mode = char === '{' ? 'brace' : 'line'
      } else if (char === '(' || char === ')') {
        finishToken()
        variations = Math.max(0, variations + (char === '(' ? 1 : -1))
      } else if (variations === 0) {
        if (char === '[') {
          finishToken()
          if (movetext || (hasTags && sawBlankAfterTag)) yield takeRecord()
          hasTags = true
          sawBlankAfterTag = false
          mode = 'tag'
        } else if (/\s/.test(char)) {
          finishToken()
        } else {
          if (ended) yield takeRecord()
          if (token.length < 8) token += char
        }
      }

      // Espaços finais após o término da partida não contam contra MAX_PGN_BYTES até surgir conteúdo real.
      if (!truncated) {
        if (!/\s/.test(char)) {
          const size = utf8Bytes(char)
          if (bytes + pendingSpaceBytes + size > MAX_PGN_BYTES) {
            truncated = true
            pendingSpace = ''
            pendingSpaceBytes = 0
          } else {
            if (pendingSpace) {
              game += pendingSpace
              bytes += pendingSpaceBytes
              pendingSpace = ''
              pendingSpaceBytes = 0
            }
            game += char
            bytes += size
          }
        } else if (game) {
          const size = utf8Bytes(char)
          if (bytes + pendingSpaceBytes + size <= MAX_PGN_BYTES) {
            pendingSpace += char
            pendingSpaceBytes += size
          } else {
            pendingSpaceBytes += size
          }
        }
      }
    }
  }

  const final = takeRecord()
  if (final.pgn || final.truncated) yield final
}
