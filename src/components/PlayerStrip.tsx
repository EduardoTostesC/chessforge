import type { Color, PieceSymbol } from 'chess.js'
import { ChessPiece } from './ChessPiece'

type Props = {
  color: Color
  name: string
  rating?: string
  active: boolean
  captured: Exclude<PieceSymbol, 'k'>[]
  advantage: number
}

export function PlayerStrip({ color, name, rating, active, captured, advantage }: Props) {
  const capturedColor: Color = color === 'w' ? 'b' : 'w'
  return (
    <div className={`player-strip ${active ? 'active' : ''}`} data-side={color}>
      <div className="player-identity">
        <span className={`player-swatch ${color === 'b' ? 'black' : 'white'}`} aria-hidden />
        <strong className="player-name">{name || (color === 'w' ? 'Brancas' : 'Pretas')}</strong>
        {rating && <span className="player-rating">{rating}</span>}
      </div>
      <div className="player-material" aria-label={advantage > 0 ? `Vantagem material de +${advantage}` : undefined}>
        {captured.length > 0 && (
          <span className="captured-list" aria-hidden>
            {captured.map((piece, index) => (
              <ChessPiece key={`${piece}-${index}`} type={piece} color={capturedColor} className="captured-piece" />
            ))}
          </span>
        )}
        {advantage > 0 && <span className="material-diff">+{advantage}</span>}
      </div>
    </div>
  )
}
