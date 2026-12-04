import { describe, expect, it } from 'vitest'
import { appendMove, formatVariation, importStudy, loadFen, newStudy, positionAt, positionLabel } from './chess'

describe('estudo de xadrez', () => {
  it('rejeita lances ilegais e preserva a sessão anterior', () => {
    const original = newStudy()
    expect(() => appendMove(original, 'e2', 'e5')).toThrow()
    const changed = appendMove(original, 'e2', 'e4')
    expect(original.moves).toHaveLength(0)
    expect(positionAt(changed, 0).get('e2')?.type).toBe('p')
    expect(positionAt(changed, 1).get('e4')?.type).toBe('p')
  })

  it('executa roque, en passant e promoção em partidas PGN', () => {
    const castle = importStudy('1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. O-O *', 'pgn')
    expect(positionAt(castle, 7).get('f1')?.type).toBe('r')
    const capture = importStudy('1. e4 a6 2. e5 d5 3. exd6 *', 'pgn')
    expect(positionAt(capture, 5).get('d5')).toBeUndefined()
    expect(positionAt(capture, 5).get('d6')?.type).toBe('p')
    const promoted = appendMove(importStudy('4k3/P7/8/8/8/8/8/4K3 w - - 0 18', 'fen'), 'a7', 'a8', 'n')
    expect(promoted.moves[0].san).toBe('a8=N')
    expect(positionLabel(positionAt(promoted, 1))).toBe('Empate por material insuficiente')
    expect(importStudy(promoted.pgn, 'pgn').moves[0].san).toBe('a8=N')
  })

  it('reconstrói o histórico para identificar repetição e mate', () => {
    const repetition = importStudy('1. Nf3 Nf6 2. Ng1 Ng8 3. Nf3 Nf6 4. Ng1 Ng8 *', 'pgn')
    expect(positionLabel(positionAt(repetition, 8))).toBe('Empate reivindicável')
    expect(positionLabel(positionAt(repetition, 7))).toBe('Pretas a jogar')
    const mate = importStudy('1. f3 e5 2. g4 Qh4# 0-1', 'pgn')
    expect(positionLabel(positionAt(mate, 4))).toBe('Xeque-mate')
    expect(positionLabel(loadFen('7k/5K2/6Q1/8/8/8/8/8 b - - 0 1'))).toBe('Empate por afogamento')
  })

  it('valida FEN e rejeita PGN fora do xadrez clássico ou de uma única partida', () => {
    expect(() => loadFen('8/8/8/8/8/8/4k3/4K3 w - - 0 1')).toThrow()
    expect(() => loadFen('8/8/8/8/8/8/3k4/4K3 w - - 0 1')).toThrow()
    expect(() => loadFen('4k3/8/8/8/8/8/8/4K3 w K - 0 1')).toThrow()
    expect(() => loadFen('4k3/8/8/8/8/8/8/4K3 w - d6 0 1')).toThrow()
    expect(() => importStudy('1. e5 *', 'pgn')).toThrow()
    expect(() => importStudy('1. e4 *\n\n[Event "Outra"]\n\n1. d4 *', 'pgn')).toThrow()
    expect(() => importStudy('[Variant "Chess960"]\n\n1. e4 *', 'pgn')).toThrow()
    expect(() => importStudy('[FEN "4k3/8/8/8/8/8/PPPPPPPP/RNBQKBNR w KQ - 0 1"]\n\n1. e4 *', 'pgn')).toThrow('SetUp')
    expect(importStudy('[SetUp "1"]\n[FEN "4k3/P7/8/8/8/8/8/4K3 w - - 0 1"]\n\n1. a8=Q *', 'pgn').root).toBe('4k3/P7/8/8/8/8/8/4K3 w - - 0 1')
  })

  it('preserva PGN original com variantes e navega sua linha principal', () => {
    const pgn = '[Event "Teste"]\n\n1. e4 (1. d4 d5) e5 *'
    const study = importStudy(pgn, 'pgn')
    expect(study.pgn).toBe(pgn)
    expect(study.hasVariations).toBe(true)
    expect(study.preserveOriginal).toBe(true)
    expect(study.moves.map((move) => move.san)).toEqual(['e4', 'e5'])
    expect(() => appendMove(study, 'd2', 'd4')).toThrow()
    expect(importStudy('1. e4 {comentário (exemplo)} e5 *', 'pgn').hasVariations).toBe(false)

    // Cabeçalho com chave `{` não pode mascarar variante real `(`.
    const braceInHeader = importStudy('[Event "Torneio {A}"]\n\n1. e4 (1. d4 d5) e5 *', 'pgn')
    expect(braceInHeader.hasVariations).toBe(true)
    expect(braceInHeader.preserveOriginal).toBe(true)

    // Cabeçalho com parêntese na mesma linha do movetext não gera falso positivo.
    const sameLineHeader = importStudy('[Event "Copa (1)"] 1. e4 e5 *', 'pgn')
    expect(sameLineHeader.hasVariations).toBe(false)

    // PGN com NAGs ou comentários de linha `;` é protegido contra sobrescrita por appendMove.
    const withNag = importStudy('1. e4! e5 $2 *', 'pgn')
    expect(withNag.hasVariations).toBe(false)
    expect(withNag.preserveOriginal).toBe(true)
    expect(() => appendMove(withNag, 'g1', 'f3')).toThrow()
  })

  it('converte variantes UCI para notação algébrica e rejeita lances ou FEN inválidos', () => {
    const after = positionAt(appendMove(newStudy(), 'e2', 'e4'), 1).fen()
    expect(formatVariation(after, ['e7e5', 'g1f3'])).toBe('1... e5 2. Nf3')
    expect(formatVariation(after, ['e7e3'])).toBe('')
    expect(formatVariation('fen inválida', ['e2e4'])).toBe('')
  })
})
