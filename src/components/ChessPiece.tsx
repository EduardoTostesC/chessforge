import type { Color, PieceSymbol } from 'chess.js'

type Props = {
  type: PieceSymbol
  color: Color
  className?: string
}

/**
 * Peças Staunton vetoriais originais com traços limpos em 45x45,
 * oferecendo contraste consistente em casas claras e escuras nos temas claro e escuro.
 */
export function ChessPiece({ type, color, className = 'piece-svg' }: Props) {
  const white = color === 'w'
  const fill = white ? '#faf7ea' : '#232722'
  const stroke = white ? '#242921' : '#141713'
  const detail = white ? '#242921' : '#e5e3cf'

  return (
    <svg
      viewBox="0 0 45 45"
      className={className}
      aria-hidden="true"
      focusable="false"
    >
      {type === 'p' && (
        <g fill={fill} stroke={stroke} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
          <circle cx="22.5" cy="13.2" r="4.6" />
          <path d="M18.3 18.8c1.4-.6 7-.6 8.4 0-1.1 2.2-1.2 4.9.9 7.8 2.1 2.8 4.2 5.2 4.4 9.9H13c.2-4.7 2.3-7.1 4.4-9.9 2.1-2.9 2-5.6.9-7.8Z" />
          <path d="M16.8 18.8h11.4" stroke={detail} strokeWidth="1.35" />
          <path d="M11.5 36.5h22v2.4h-22Z" />
          {!white && <path d="M15.8 33.4h13.4" stroke={detail} strokeWidth="1.15" opacity="0.6" />}
        </g>
      )}
      {type === 'r' && (
        <g fill={fill} stroke={stroke} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
          <path d="M11 9.5h4.5v3.2h4.2V9.5h5.6v3.2h4.2V9.5H34v6.6l-3 2.5v11.6l3 2.8v3.6H11V33l3-2.8V18.6l-3-2.5Z" />
          <path d="M10 36.6h25v2.4H10Z" />
          <path d="M14 18.6h17M14 30.2h17M11.8 33.2h21.4" stroke={detail} strokeWidth="1.25" fill="none" />
        </g>
      )}
      {type === 'n' && (
        <g fill={fill} stroke={stroke} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
          <path d="M13 36.5c.6-6.2 3.1-9.6 5.9-12.5-1.9.7-4.5 1.8-6.4 1.3-1.4-.4-1.7-2-.7-3.4 2.2-3 4.8-5.9 6.6-9.5-.8-1.5-.9-3.1-.3-4.1 1.6.5 3.1 1.6 4.1 2.9 2.2-.3 4.9.3 7.2 2.2 3.7 3 5.2 8.7 4.7 16.5-.2 2.5-.6 4.7-1.1 6.6Z" />
          <path d="M11 36.5h23v2.4H11Z" />
          <circle cx="19.3" cy="15.8" r="1.15" fill={detail} stroke="none" />
          <path d="M23.5 13.8c3.6 1.5 6.4 5.9 6.1 14.3-.2 2.4-.5 4.2-.9 5.5" fill="none" stroke={detail} strokeWidth="1.25" />
          <path d="M15 22.8c.7-.3 1.4-.6 2.1-.9" fill="none" stroke={detail} strokeWidth="1.2" />
        </g>
      )}
      {type === 'b' && (
        <g fill={fill} stroke={stroke} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
          <circle cx="22.5" cy="8.2" r="2.3" />
          <path d="M22.5 10.7c-5.4 3.4-8.4 8.3-7.6 14.4.3 2.5 1.7 4.3 3.2 5.4h8.8c1.5-1.1 2.9-2.9 3.2-5.4.8-6.1-2.2-11-7.6-14.4Z" />
          <path d="M15.8 30.5h13.4l1.8 3.2H14Z" />
          <path d="M10.5 36.6c4.2-1.8 8-2.4 12-1 4-1.4 7.8-.8 12 1v2.2c-4.2-1.4-8-1.7-12-.4-4-1.3-7.8-1-12 .4Z" />
          <path d="M22.5 15.8v5.4M19.8 18.5h5.4M17.2 27.6h10.6" fill="none" stroke={detail} strokeWidth="1.35" />
        </g>
      )}
      {type === 'q' && (
        <g fill={fill} stroke={stroke} strokeWidth="1.55" strokeLinecap="round" strokeLinejoin="round">
          <circle cx="8.2" cy="14" r="2.1" />
          <circle cx="15" cy="10.2" r="2.1" />
          <circle cx="22.5" cy="8.5" r="2.2" />
          <circle cx="30" cy="10.2" r="2.1" />
          <circle cx="36.8" cy="14" r="2.1" />
          <path d="M9.4 16.2 13.4 31h18.2l4-14.8-6.2 7.5-.4-11.2-6.5 9.2-6.5-9.2-.4 11.2Z" />
          <path d="M12.2 31h20.6c.7 1.7.8 3.5.4 5.5H11.8c-.4-2-.3-3.8.4-5.5Z" />
          <path d="M10.5 36.5h24v2.4h-24Z" />
          <path d="M13.5 31.2c3.2-1.1 14.8-1.1 18 0M13 34.1c3.5-.9 15.5-.9 19 0" fill="none" stroke={detail} strokeWidth="1.2" />
        </g>
      )}
      {type === 'k' && (
        <g fill={fill} stroke={stroke} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
          <path d="M22.5 6.4v6.2M19.7 9.1h5.6" fill="none" stroke={stroke} strokeWidth="2.1" />
          {!white && <path d="M22.5 7.2v4.8M20.3 9.1h4.4" fill="none" stroke={detail} strokeWidth="1" />}
          <path d="M22.5 13.8c-2.6-2.4-6.9-2.8-9.6-.5-2.7 2.4-2.7 6.8-.1 10.6 1.5 2.1 2.7 3.7 3.1 5.6h13.2c.4-1.9 1.6-3.5 3.1-5.6 2.6-3.8 2.6-8.2-.1-10.6-2.7-2.3-7-1.9-9.6.5Z" />
          <path d="M22.5 14v15.5" fill="none" stroke={detail} strokeWidth="1.25" />
          <path d="M13.8 29.5h17.4c.5 2 .7 4 .4 6.5H13.4c-.3-2.5-.1-4.5.4-6.5Z" />
          <path d="M11 36.5h23v2.4H11Z" />
          <path d="M14.5 32.5c3-1 13-1 16 0M14.2 35c3.2-.8 13.4-.8 16.6 0" fill="none" stroke={detail} strokeWidth="1.2" />
        </g>
      )}
    </svg>
  )
}
