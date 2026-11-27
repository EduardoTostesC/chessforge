import { useState, type DragEvent, type KeyboardEvent } from 'react'
import type { Chess, Move, PieceSymbol, Square } from 'chess.js'
import type { Promotion } from '../domain/chess'

const glyph: Record<PieceSymbol, string> = { k: '♚', q: '♛', r: '♜', b: '♝', n: '♞', p: '♟' }
const name: Record<PieceSymbol, string> = { k: 'Rei', q: 'Dama', r: 'Torre', b: 'Bispo', n: 'Cavalo', p: 'Peão' }
const promotions: Promotion[] = ['q', 'r', 'b', 'n']

type Props = {
  position: Chess
  flipped: boolean
  editable: boolean
  lastMove?: Move
  onMove: (from: Square, to: Square, promotion?: Promotion) => void
}

export function Board({ position, flipped, editable, lastMove, onMove }: Props) {
  const [selection, setSelection] = useState<{ square: Square; position: Chess }>()
  const [focus, setFocus] = useState<Square>('a8')
  const [promotion, setPromotion] = useState<{ from: Square; to: Square; position: Chess }>()
  const selected = selection?.position === position && editable ? selection.square : undefined
  const pending = promotion?.position === position && editable ? promotion : undefined
  const files = [...(flipped ? 'hgfedcba' : 'abcdefgh')]
  const ranks = [...(flipped ? '12345678' : '87654321')]
  const available = selected && editable ? position.moves({ square: selected, verbose: true }) : []
  const targets = new Set(available.map((move) => move.to))

  function setSelected(square?: Square) {
    setSelection(square ? { square, position } : undefined)
  }

  function play(from: Square, to: Square) {
    const moves = position.moves({ square: from, verbose: true }).filter((move) => move.to === to)
    if (!editable || !moves.length) return
    if (moves.some((move) => move.promotion)) {
      setPromotion({ from, to, position })
    } else {
      setSelected(undefined)
      onMove(from, to)
    }
  }

  function select(square: Square) {
    if (selected && targets.has(square)) {
      play(selected, square)
      return
    }
    setSelected(selected !== square && position.get(square)?.color === position.turn() ? square : undefined)
  }

  function drop(event: DragEvent, square: Square) {
    event.preventDefault()
    const from = event.dataTransfer.getData('application/x-chessforge-square')
    if (/^[a-h][1-8]$/.test(from)) play(from as Square, square)
  }

  function moveFocus(event: KeyboardEvent, file: number, rank: number) {
    const offsets: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1],
    }
    const offset = offsets[event.key]
    if (!offset) return
    event.preventDefault()
    event.stopPropagation()
    const nextFile = files[file + offset[0]]
    const nextRank = ranks[rank + offset[1]]
    if (nextFile && nextRank) {
      const next = `${nextFile}${nextRank}` as Square
      event.currentTarget.closest('.board')?.querySelector<HTMLButtonElement>(`[data-square="${next}"]`)?.focus()
    }
  }

  return (
    <div className="board-frame">
      <div className="board" role="group" aria-label="Tabuleiro de xadrez">
        {ranks.flatMap((rank, row) => files.map((file, column) => {
          const square = `${file}${rank}` as Square
          const piece = position.get(square)
          const isLight = (row + column) % 2 === 0
          const last = lastMove?.from === square || lastMove?.to === square
          const checked = piece?.type === 'k' && piece.color === position.turn() && position.isCheck()
          const draggable = editable && piece?.color === position.turn()
          return (
            <button key={square} type="button" data-square={square} tabIndex={square === focus ? 0 : -1}
              aria-label={piece ? `${square}, ${name[piece.type]}, ${piece.color === 'w' ? 'brancas' : 'pretas'}` : square}
              aria-pressed={selected === square} aria-disabled={!editable}
              className={['square', isLight ? 'light-square' : 'dark-square', last && 'last', selected === square && 'selected', checked && 'checked'].filter(Boolean).join(' ')}
              onFocus={() => setFocus(square)} onKeyDown={(event) => moveFocus(event, column, row)}
              onClick={() => editable && select(square)}
              onDragOver={(event) => { if (editable && targets.has(square)) event.preventDefault() }}
              onDrop={(event) => drop(event, square)}>
              {column === 0 && <span className="coord rank" aria-hidden>{rank}</span>}
              {row === 7 && <span className="coord file" aria-hidden>{file}</span>}
              {targets.has(square) && <span className={piece ? 'target capture' : 'target'} aria-hidden />}
              {piece && <span className={`piece ${piece.color === 'w' ? 'white-piece' : 'black-piece'}`}
                aria-hidden draggable={draggable} onDragStart={(event) => {
                  if (!draggable) return
                  event.dataTransfer.setData('application/x-chessforge-square', square)
                  event.dataTransfer.effectAllowed = 'move'
                  setSelected(square)
                }} onDragEnd={() => setSelected(undefined)}>{glyph[piece.type]}</span>}
            </button>
          )
        }))}
      </div>
      {pending && <div className="promotion-overlay">
        <section className="promotion" role="group" aria-label="Escolha da promoção"
          onKeyDown={(event) => { if (event.key === 'Escape') setPromotion(undefined) }}>
          <h3>Promover peão</h3>
          <div className="promotion-options">
            {promotions.map((piece) => <button className="control" key={piece} autoFocus={piece === 'q'} onClick={() => {
              onMove(pending.from, pending.to, piece)
              setPromotion(undefined)
            }}><span aria-hidden className="promotion-glyph">{glyph[piece]}</span>{name[piece]}</button>)}
          </div>
          <button type="button" className="control subtle" onClick={() => setPromotion(undefined)}>Cancelar</button>
        </section>
      </div>}
    </div>
  )
}
