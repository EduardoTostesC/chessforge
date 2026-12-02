import { describe, expect, it } from 'vitest'
import {
  checkOpeningTranspositionWithChessJs,
  validateOpeningFenWithChessJs,
  validateOpeningPgnWithChessJs,
} from './openingValidation'

describe('openingValidation (validação independente em chess.js)', () => {
  const mandatoryLines: Array<[string, string]> = [
    // Italiana (4 subvariantes obrigatórias)
    ['Italiana · Giuoco Piano', '1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 5. d4 exd4 6. cxd4 Bb4+'],
    ['Italiana · Giuoco Pianissimo', '1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 5. d3 d6 6. O-O a6'],
    ['Italiana · Dois Cavalos', '1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. Ng5 d5 5. exd5 Na5'],
    ['Italiana · Gambito Evans', '1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. b4 Bxb4 5. c3 Ba5 6. d4'],
    // Ruy López (5 subvariantes obrigatórias)
    ['Ruy López · Fechada', '1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O'],
    ['Ruy López · Aberta', '1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Nxe4 6. d4 b5 7. Bb3 d5'],
    ['Ruy López · Berlim', '1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 4. O-O Nxe4 5. d4 Nd6 6. Bxc6 dxc6'],
    ['Ruy López · Ataque Marshall', '1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 O-O 8. c3 d5'],
    ['Ruy López · Trocas', '1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Bxc6 dxc6 5. O-O'],
    // Siciliana (10 subvariantes obrigatórias)
    ['Siciliana · Najdorf', '1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6'],
    ['Siciliana · Dragão', '1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 g6'],
    ['Siciliana · Dragão Acelerado', '1. e4 c5 2. Nf3 Nc6 3. d4 cxd4 4. Nxd4 g6'],
    ['Siciliana · Clássica', '1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 Nc6'],
    ['Siciliana · Scheveningen', '1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 e6'],
    ['Siciliana · Sveshnikov', '1. e4 c5 2. Nf3 Nc6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 e5'],
    ['Siciliana · Taimanov', '1. e4 c5 2. Nf3 e6 3. d4 cxd4 4. Nxd4 Nc6'],
    ['Siciliana · Kan', '1. e4 c5 2. Nf3 e6 3. d4 cxd4 4. Nxd4 a6'],
    ['Siciliana · Alapin', '1. e4 c5 2. c3 Nf6 3. e5 Nd5 4. d4'],
    ['Siciliana · Rossolimo', '1. e4 c5 2. Nf3 Nc6 3. Bb5 g6 4. O-O Bg7'],
    // Francesa (5 subvariantes)
    ['Francesa · Avançada', '1. e4 e6 2. d4 d5 3. e5 c5 4. c3 Nc6 5. Nf3 Qb6'],
    ['Francesa · Trocas', '1. e4 e6 2. d4 d5 3. exd5 exd5 4. Nf3 Nf6 5. Bd3 Bd6'],
    ['Francesa · Tarrasch', '1. e4 e6 2. d4 d5 3. Nd2 Nf6 4. e5 Nfd7 5. Bd3 c5 6. c3 Nc6'],
    ['Francesa · Winawer', '1. e4 e6 2. d4 d5 3. Nc3 Bb4 4. e5 c5 5. a3 Bxc3+ 6. bxc3'],
    ['Francesa · Clássica', '1. e4 e6 2. d4 d5 3. Nc3 Nf6 4. e5 Nfd7 5. f4 c5 6. Nf3 Nc6 7. Be3'],
    // Caro-Kann (4 subvariantes)
    ['Caro-Kann · Avançada', '1. e4 c6 2. d4 d5 3. e5 Bf5 4. Nf3 e6 5. Be2 c5'],
    ['Caro-Kann · Clássica', '1. e4 c6 2. d4 d5 3. Nc3 dxe4 4. Nxe4 Bf5 5. Ng3 Bg6 6. h4 h6'],
    ['Caro-Kann · Trocas', '1. e4 c6 2. d4 d5 3. exd5 cxd5 4. Bd3 Nc6 5. c3 Nf6 6. Bf4'],
    ['Caro-Kann · Ataque Panov', '1. e4 c6 2. d4 d5 3. exd5 cxd5 4. c4 Nf6 5. Nc3 e6 6. Nf3 Bb4'],
  ]

  it('valida independentemente em chess.js todas as 28 subvariantes nomeadas obrigatórias', () => {
    for (const [label, pgn] of mandatoryLines) {
      const res = validateOpeningPgnWithChessJs(pgn)
      expect(res.valid, `${label} falhou no chess.js: ${res.error}`).toBe(true)
      expect(res.finalFen).toBeTruthy()
      expect(res.posKey).toBeTruthy()
      expect(res.movesSan.length).toBeGreaterThanOrEqual(4)
    }
  })

  it('confirma transposições exatas por chave posicional canônica', () => {
    const italian = checkOpeningTranspositionWithChessJs(
      '1. e4 e5 2. Nf3 Nc6 3. Bc4',
      '1. e4 e5 2. Bc4 Nc6 3. Nf3',
    )
    expect(italian.validBoth).toBe(true)
    expect(italian.transposesToSamePosition).toBe(true)

    const qgd = checkOpeningTranspositionWithChessJs(
      '1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Nf3 Be7',
      '1. c4 e6 2. Nc3 d5 3. d4 Nf6 4. Nf3 Be7',
    )
    expect(qgd.validBoth).toBe(true)
    expect(qgd.transposesToSamePosition).toBe(true)
  })

  it('rejeita lances ilegais e FENs inválidos', () => {
    const illegal = validateOpeningPgnWithChessJs('1. e4 e5 2. Qh8#')
    expect(illegal.valid).toBe(false)
    expect(illegal.error).toContain('Qh8#')

    const badFen = validateOpeningFenWithChessJs('8/8/8/8/8/8/8/8 w - - 0 1')
    expect(badFen.valid).toBe(false)
  })
})
