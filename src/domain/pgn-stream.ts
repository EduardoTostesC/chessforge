import { MAX_PGN_BYTES } from './chess'
import { GAME_RESULTS } from './catalog'

export async function* pgnRecords(chunks: AsyncIterable<string>) {
  let game = ''
  let truncated = false
  let mode: 'text' | 'tag' | 'brace' | 'line' = 'text'
  let quoted = false
  let escaped = false
  let variations = 0
  let token = ''
  let movetext = false
  let ended = false
  let lineStart = true

  function finishToken() {
    if (!token) return
    ended = GAME_RESULTS.some((result) => result === token)
    movetext = true
    token = ''
  }

  function takeRecord() {
    const record = { pgn: game.trim(), truncated }
    game = ''
    truncated = false
    movetext = false
    ended = false
    return record
  }

  for await (const chunk of chunks) {
    for (const char of chunk) {
      const ignoredLine = lineStart && char === '%'
      lineStart = char === '\n' || char === '\r'
      if (mode === 'tag') {
        if (escaped) escaped = false
        else if (quoted && char === '\\') escaped = true
        else if (char === '"') quoted = !quoted
        else if (char === ']' && !quoted) mode = 'text'
      } else if (mode === 'brace') {
        if (char === '}') mode = 'text'
      } else if (mode === 'line') {
        if (lineStart) mode = 'text'
      } else if (char === '{' || char === ';' || ignoredLine) {
        finishToken()
        mode = char === '{' ? 'brace' : 'line'
      } else if (char === '(' || char === ')') {
        finishToken()
        variations = Math.max(0, variations + (char === '(' ? 1 : -1))
      } else if (variations === 0) {
        if (char === '[') {
          finishToken()
          if (movetext) yield takeRecord()
          mode = 'tag'
        } else if (/\s/.test(char)) {
          finishToken()
        } else {
          if (ended) yield takeRecord()
          if (token.length < 8) token += char
        }
      }
      if (!truncated && (game || !/\s/.test(char))) {
        if (game.length + char.length > MAX_PGN_BYTES) truncated = true
        else game += char
      }
    }
  }

  const final = takeRecord()
  if (final.pgn || final.truncated) yield final
}
