import { expect, it } from 'vitest'
import { catalogGame, formatModality, formatTimeControl } from './catalog'
import { MAX_PGN_BYTES } from './chess'
import { pgnRecords } from './pgn-stream'

async function records(input: string, size = 3) {
  async function* chunks() {
    for (let i = 0; i < input.length; i += size) yield input.slice(i, i + size)
  }
  const output: { pgn: string; truncated: boolean }[] = []
  for await (const record of pgnRecords(chunks())) output.push(record)
  return output
}

it('separa PGNs com cabeçalhos, variantes e comentários entre chunks', async () => {
  const input = '[Event "Taça [A]"]\r\n[White "Álvaro"]\r\n\r\n1. e4 (1. d4 {1-0}) e5 1-0 {fim}\n\n[Event "Final"]\n\n1. d4 d5 *'
  const result = await records(input)
  expect(result).toHaveLength(2)
  const first = catalogGame(result[0]!.pgn)
  expect(first).toMatchObject({ event: 'Taça [A]', white: 'Álvaro', moves: ['e2e4', 'e7e5'], result: '1-0' })
  expect(first.pgn).toContain('(1. d4 {1-0})')
  expect(catalogGame(result[1]!.pgn).event).toBe('Final')
})

it('separa partidas sem cabeçalho e preserva o resultado', async () => {
  const result = await records('1. e4 e5 1/2-1/2\n\n1. d4 Nf6 0-1\n', 1)
  expect(result.map((record) => catalogGame(record!.pgn).result)).toEqual(['1/2-1/2', '0-1'])
})

it('descarta o excesso de uma partida grande e recupera a próxima', async () => {
  const result = await records(`1. e4 {${'a'.repeat(MAX_PGN_BYTES)}} *\n\n1. d4 *`, 4096)
  expect(result[0]?.truncated).toBe(true)
  expect(result[0]?.pgn.length).toBeLessThanOrEqual(MAX_PGN_BYTES)
  expect(catalogGame(result[1]!.pgn).moves).toEqual(['d2d4'])
})

it('rejeita posições customizadas sem declaração SetUp e lances ilegais', () => {
  expect(() => catalogGame('[FEN "4k3/P7/8/8/8/8/8/4K3 w - - 0 1"]\n\n1. e4 *')).toThrow('SetUp')
  expect(() => catalogGame('1. e5 *')).toThrow('PGN inválido')
})

it('mede o limite em bytes UTF-8, separa stubs sem lances e recupera após aspas abertas em tag', async () => {
  const multiByte = `1. e4 {${'á'.repeat(MAX_PGN_BYTES / 2 + 10)}} *\n\n1. d4 *`
  const utf8Result = await records(multiByte, 4096)
  expect(utf8Result[0]?.truncated).toBe(true)
  expect(new TextEncoder().encode(utf8Result[0]!.pgn).length).toBeLessThanOrEqual(MAX_PGN_BYTES)
  expect(catalogGame(utf8Result[1]!.pgn).moves).toEqual(['d2d4'])

  const withStub = '[Event "Sem lances"]\n[White "Ana"]\n\n[Event "Válida"]\n[White "Bia"]\n\n1. e4 e5 1-0'
  const stubResult = await records(withStub, 7)
  expect(stubResult).toHaveLength(2)
  expect(() => catalogGame(stubResult[0]!.pgn)).toThrow()
  expect(catalogGame(stubResult[1]!.pgn)).toMatchObject({ event: 'Válida', white: 'Bia', moves: ['e2e4', 'e7e5'] })

  const brokenTag = '[Event "Aspas abertas\n\n[Event "Recuperada"]\n\n1. c4 e5 1-0'
  const recovered = await records(brokenTag, 5)
  expect(recovered).toHaveLength(2)
  expect(catalogGame(recovered[1]!.pgn)).toMatchObject({ event: 'Recuperada', moves: ['c2c4', 'e7e5'] })
})

it('extrai ECO, ratings e controle de tempo do PGN e formata ritmo para leitura enxadrística', () => {
  const parsed = catalogGame('[White "Caruana"][Black "Nepo"][WhiteElo "2803"][BlackElo "2758"][ECO "C88"][TimeControl "7200+30"]\n\n1. e4 e5 1/2-1/2')
  expect(parsed).toMatchObject({ eco: 'C88', whiteElo: 2803, blackElo: 2758, timeControl: '7200+30' })
  expect(formatTimeControl('600+0')).toBe('10+0')
  expect(formatTimeControl('300+2')).toBe('5+2')
  expect(formatTimeControl('1/259200')).toBe('3 dias/lance')
  expect(formatModality('rapid')).toBe('Rápidas')
  expect(formatModality('classical')).toBe('Clássicas')
})

it('não marca truncamento por espaços finais após o limite e aceita quebras CR-only', async () => {
  const prefix = '1. e4 {'
  const suffix = '} *'
  const filler = 'a'.repeat(MAX_PGN_BYTES - prefix.length - suffix.length)
  const exactMax = `${prefix}${filler}${suffix}`
  expect(new TextEncoder().encode(exactMax).length).toBe(MAX_PGN_BYTES)
  const nearLimit = await records(`${exactMax}\n\n1. d4 *`, 4096)
  expect(nearLimit).toHaveLength(2)
  expect(nearLimit[0]?.truncated).toBe(false)
  expect(nearLimit[0]?.pgn.length).toBe(MAX_PGN_BYTES)
  expect(catalogGame(nearLimit[1]!.pgn).moves).toEqual(['d2d4'])

  const crOnly = await records('[Event "Stub"]\r\r[Event "Real"]\r\r1. e4 e5 1-0', 5)
  expect(crOnly).toHaveLength(2)
  expect(catalogGame(crOnly[1]!.pgn).event).toBe('Real')
})

it('extrai metadados completos de fixtures Chess.com, Lichess e PGN presencial composto', () => {
  const chesscomRapid = catalogGame(
    '[Event "Live Chess"]\n[Site "Chess.com"]\n[Date "2026.10.20"]\n[White "Eduardo"]\n[Black "Rival1"]\n[Result "1-0"]\n[ECO "B90"]\n[ECOUrl "https://www.chess.com/openings/Sicilian-Defense-Najdorf-Variation"]\n[TimeControl "900+10"]\n[Termination "Eduardo won by checkmate"]\n[Link "https://www.chess.com/game/live/123456"]\n\n1. e4 {[%clk 0:15:00]} c5 {[%clk 0:14:58]} 2. Nf3 d6 1-0',
  )
  expect(chesscomRapid).toMatchObject({
    eco: 'B90',
    openingName: 'Sicilian Defense Najdorf Variation',
    termination: 'Eduardo won by checkmate',
    sourceUrl: 'https://www.chess.com/game/live/123456',
    timeControl: '900+10',
  })

  const otbClassical = catalogGame(
    '[Event "Campeonato Brasileiro Absoluto"]\n[Site "São Paulo"]\n[Date "2026.09.10"]\n[White "Eduardo"]\n[Black "Mestre"]\n[Result "1/2-1/2"]\n[ECO "C88"]\n[Opening "Ruy Lopez: Closed"]\n[TimeControl "40/5400+30:1800+30"]\n\n1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 1/2-1/2',
    { ownership: 'personal', profileId: 1 },
  )
  expect(otbClassical).toMatchObject({
    openingName: 'Ruy Lopez: Closed',
    timeControl: '40/5400+30:1800+30',
    ownership: 'personal',
    profileId: 1,
  })
  expect(formatTimeControl('40/5400+30:1800+30')).toBe('40/90m+30 : 30m+30')
  expect(formatTimeControl('Ritmo livre')).toBe('Ritmo livre')
})
