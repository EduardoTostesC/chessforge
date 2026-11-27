import { expect, it } from 'vitest'
import { catalogGame } from './catalog'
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
