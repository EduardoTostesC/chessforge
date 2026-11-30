import { useEffect, useRef, useState, type DragEvent, type KeyboardEvent, type MouseEvent } from 'react'
import type { Chess, Move, PieceSymbol, Square } from 'chess.js'
import type { Promotion } from '../domain/chess'
import { ChessPiece } from './ChessPiece'

const name: Record<PieceSymbol, string> = { k: 'Rei', q: 'Dama', r: 'Torre', b: 'Bispo', n: 'Cavalo', p: 'Peão' }
const promotions: Promotion[] = ['q', 'r', 'b', 'n']

export type BoardArrow = {
  from: Square
  to: Square
  kind: 'engine' | 'preview' | 'user'
}

type Props = {
  position: Chess
  flipped: boolean
  editable: boolean
  lastMove?: Move
  engineArrow?: { from: Square; to: Square } | null
  previewArrow?: { from: Square; to: Square } | null
  onMove: (from: Square, to: Square, promotion?: Promotion) => void
}

function squareCenter(square: Square, flipped: boolean): [number, number] {
  const fileIndex = square.charCodeAt(0) - 97 // 0..7 (a..h)
  const rankIndex = Number(square[1]) - 1 // 0..7 (1..8)
  const col = flipped ? 7 - fileIndex : fileIndex
  const row = flipped ? rankIndex : 7 - rankIndex
  return [col * 100 + 50, row * 100 + 50]
}

function arrowGeometry(from: Square, to: Square, flipped: boolean) {
  const [x1, y1] = squareCenter(from, flipped)
  const [x2, y2] = squareCenter(to, flipped)
  const dx = x2 - x1
  const dy = y2 - y1
  const length = Math.hypot(dx, dy)
  if (length < 1) return null
  const ux = dx / length
  const uy = dy / length
  const startX = x1 + ux * 18
  const startY = y1 + uy * 18
  const headLen = 28
  const headHalf = 19
  const endX = x2 - ux * 10
  const endY = y2 - uy * 10
  const shaftEndX = endX - ux * (headLen - 4)
  const shaftEndY = endY - uy * (headLen - 4)
  const px = -uy
  const py = ux
  const p1 = `${endX},${endY}`
  const p2 = `${endX - ux * headLen + px * headHalf},${endY - uy * headLen + py * headHalf}`
  const p3 = `${endX - ux * headLen - px * headHalf},${endY - uy * headLen - py * headHalf}`
  return { startX, startY, shaftEndX, shaftEndY, headPoints: `${p1} ${p2} ${p3}` }
}

export function Board({ position, flipped, editable, lastMove, engineArrow, previewArrow, onMove }: Props) {
  const [selection, setSelection] = useState<{ square: Square; position: Chess }>()
  const [focus, setFocus] = useState<Square>('a8')
  const [promotion, setPromotion] = useState<{ from: Square; to: Square; position: Chess }>()
  const [marks, setMarks] = useState<Set<Square>>(new Set())
  const [userArrows, setUserArrows] = useState<{ from: Square; to: Square }[]>([])
  const rightDragOrigin = useRef<Square | null>(null)
  const boardRef = useRef<HTMLDivElement>(null)
  const promoDialogRef = useRef<HTMLElement>(null)

  const selected = selection?.position === position && editable ? selection.square : undefined
  const pending = promotion?.position === position && editable ? promotion : undefined
  const files = [...(flipped ? 'hgfedcba' : 'abcdefgh')]
  const ranks = [...(flipped ? '12345678' : '87654321')]
  const available = selected && editable ? position.moves({ square: selected, verbose: true }) : []
  const targets = new Set(available.map((move) => move.to))
  const captureTargets = new Set(available.filter((move) => Boolean(move.captured)).map((move) => move.to))

  // Limpa marcações manuais de estudo ao mudar de posição.
  useEffect(() => {
    setMarks(new Set())
    setUserArrows([])
    rightDragOrigin.current = null
  }, [position])

  function clearAnnotations() {
    if (marks.size) setMarks(new Set())
    if (userArrows.length) setUserArrows([])
  }

  function setSelected(square?: Square) {
    setSelection(square ? { square, position } : undefined)
  }

  function closePromotion() {
    setPromotion(undefined)
    boardRef.current?.querySelector<HTMLButtonElement>(`[data-square="${focus}"]`)?.focus()
  }

  function play(from: Square, to: Square) {
    const moves = position.moves({ square: from, verbose: true }).filter((move) => move.to === to)
    if (!editable || !moves.length) return
    clearAnnotations()
    if (moves.some((move) => move.promotion)) {
      setSelected(undefined)
      setPromotion({ from, to, position })
    } else {
      setSelected(undefined)
      onMove(from, to)
    }
  }

  function select(square: Square) {
    clearAnnotations()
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

  function handleMouseDown(event: MouseEvent, square: Square) {
    if (event.button === 2) {
      rightDragOrigin.current = square
    }
  }

  function handleMouseUp(event: MouseEvent, square: Square) {
    if (event.button !== 2 || !rightDragOrigin.current) return
    const origin = rightDragOrigin.current
    rightDragOrigin.current = null
    if (origin === square) {
      setMarks((prev) => {
        const next = new Set(prev)
        if (next.has(square)) next.delete(square)
        else next.add(square)
        return next
      })
    } else {
      setUserArrows((prev) => {
        const exists = prev.some((arrow) => arrow.from === origin && arrow.to === square)
        if (exists) return prev.filter((arrow) => !(arrow.from === origin && arrow.to === square))
        return [...prev, { from: origin, to: square }]
      })
    }
  }

  function moveFocus(event: KeyboardEvent, file: number, rank: number) {
    if (event.key === 'Escape') {
      if (selected || marks.size || userArrows.length) {
        event.preventDefault()
        setSelected(undefined)
        clearAnnotations()
      }
      return
    }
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
      boardRef.current?.querySelector<HTMLButtonElement>(`[data-square="${next}"]`)?.focus()
    }
  }

  const arrows: BoardArrow[] = []
  if (engineArrow) arrows.push({ ...engineArrow, kind: 'engine' })
  if (previewArrow && (previewArrow.from !== engineArrow?.from || previewArrow.to !== engineArrow?.to)) {
    arrows.push({ ...previewArrow, kind: 'preview' })
  }
  for (const arrow of userArrows) arrows.push({ ...arrow, kind: 'user' })

  const promotionColor = position.turn()

  return (
    <div className="board-frame">
      <div
        ref={boardRef}
        className="board"
        role="group"
        aria-label="Tabuleiro de xadrez"
        onContextMenu={(event) => event.preventDefault()}
        onMouseLeave={() => { rightDragOrigin.current = null }}
      >
        {ranks.flatMap((rank, row) => files.map((file, column) => {
          const square = `${file}${rank}` as Square
          const piece = position.get(square)
          const isLight = (row + column) % 2 === 0
          const last = lastMove?.from === square || lastMove?.to === square
          const checked = piece?.type === 'k' && piece.color === position.turn() && position.isCheck()
          const draggable = editable && piece?.color === position.turn()
          const isCapture = captureTargets.has(square)
          return (
            <button
              key={square}
              type="button"
              data-square={square}
              tabIndex={square === focus ? 0 : -1}
              draggable={draggable}
              aria-label={[
                piece ? `${square}, ${name[piece.type]}, ${piece.color === 'w' ? 'brancas' : 'pretas'}` : square,
                isCapture ? 'captura possível' : targets.has(square) ? 'destino legal' : '',
              ].filter(Boolean).join(', ')}
              aria-pressed={selected === square}
              aria-disabled={!editable}
              className={[
                'square',
                isLight ? 'light-square' : 'dark-square',
                last && 'last',
                selected === square && 'selected',
                checked && 'checked',
                marks.has(square) && 'marked',
              ].filter(Boolean).join(' ')}
              onFocus={() => setFocus(square)}
              onKeyDown={(event) => moveFocus(event, column, row)}
              onClick={() => editable && select(square)}
              onMouseDown={(event) => handleMouseDown(event, square)}
              onMouseUp={(event) => handleMouseUp(event, square)}
              onDragStart={(event) => {
                if (!draggable) return
                event.dataTransfer.setData('application/x-chessforge-square', square)
                event.dataTransfer.effectAllowed = 'move'
                setSelected(square)
              }}
              onDragEnd={() => setSelected(undefined)}
              onDragOver={(event) => { if (editable && targets.has(square)) event.preventDefault() }}
              onDrop={(event) => drop(event, square)}
            >
              {column === 0 && <span className="coord rank" aria-hidden>{rank}</span>}
              {row === 7 && <span className="coord file" aria-hidden>{file}</span>}
              {targets.has(square) && <span className={isCapture ? 'target capture' : 'target'} aria-hidden />}
              {piece && (
                <span className={`piece ${piece.color === 'w' ? 'white-piece' : 'black-piece'}`} aria-hidden>
                  <ChessPiece type={piece.type} color={piece.color} />
                </span>
              )}
            </button>
          )
        }))}
        {arrows.length > 0 && (
          <svg className="board-arrows" viewBox="0 0 800 800" aria-hidden="true">
            {arrows.map((arrow) => {
              const geom = arrowGeometry(arrow.from, arrow.to, flipped)
              if (!geom) return null
              return (
                <g key={`${arrow.kind}-${arrow.from}-${arrow.to}`} className={`arrow arrow-${arrow.kind}`}>
                  <line x1={geom.startX} y1={geom.startY} x2={geom.shaftEndX} y2={geom.shaftEndY} strokeWidth="15" strokeLinecap="round" />
                  <polygon points={geom.headPoints} />
                </g>
              )
            })}
          </svg>
        )}
      </div>
      {pending && (
        <div
          className="promotion-overlay"
          onClick={(event) => { if (event.target === event.currentTarget) closePromotion() }}
        >
          <section
            ref={promoDialogRef}
            className="promotion"
            role="dialog"
            aria-modal="true"
            aria-label="Escolha da promoção"
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault()
                event.stopPropagation()
                closePromotion()
                return
              }
              if (event.key === 'Tab') {
                const buttons = promoDialogRef.current?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')
                if (!buttons?.length) return
                const first = buttons[0]!
                const last = buttons[buttons.length - 1]!
                if (event.shiftKey && document.activeElement === first) {
                  event.preventDefault()
                  last.focus()
                } else if (!event.shiftKey && document.activeElement === last) {
                  event.preventDefault()
                  first.focus()
                }
              }
            }}
          >
            <h3>Promover peão</h3>
            <div className="promotion-options">
              {promotions.map((piece) => (
                <button
                  type="button"
                  className="control"
                  key={piece}
                  autoFocus={piece === 'q'}
                  onClick={() => {
                    const targetSquare = pending.to
                    onMove(pending.from, pending.to, piece)
                    setPromotion(undefined)
                    window.requestAnimationFrame(() => {
                      boardRef.current?.querySelector<HTMLButtonElement>(`[data-square="${targetSquare}"]`)?.focus()
                    })
                  }}
                >
                  <ChessPiece type={piece} color={promotionColor} className="promotion-piece" />
                  {name[piece]}
                </button>
              ))}
            </div>
            <button type="button" className="control subtle" onClick={closePromotion}>Cancelar</button>
          </section>
        </div>
      )}
    </div>
  )
}
