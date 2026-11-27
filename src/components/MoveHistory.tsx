import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight, ListOrdered } from 'lucide-react'
import type { Study } from '../domain/chess'

export function MoveHistory({ study, cursor, setCursor }: {
  study: Study; cursor: number; setCursor: (cursor: number) => void
}) {
  const rows: { number: string; white?: { san: string; ply: number }; black?: { san: string; ply: number } }[] = []
  study.moves.forEach((move, index) => {
    const number = move.before.split(' ')[5]
    const last = rows.at(-1)
    const row = last?.number === number ? last : { number }
    if (row !== last) rows.push(row)
    row[move.color === 'w' ? 'white' : 'black'] = { san: move.san, ply: index + 1 }
  })

  const actions = [
    { icon: ChevronsLeft, label: 'Posição inicial', to: 0, disabled: cursor === 0 },
    { icon: ChevronLeft, label: 'Lance anterior', to: cursor - 1, disabled: cursor === 0 },
    { icon: ChevronRight, label: 'Próximo lance', to: cursor + 1, disabled: cursor === study.moves.length },
    { icon: ChevronsRight, label: 'Último lance', to: study.moves.length, disabled: cursor === study.moves.length },
  ]

  return <section className="panel history-panel">
    <header className="panel-heading">
      <div className="panel-title"><span className="panel-symbol"><ListOrdered size={19} /></span><div><h2>Histórico de lances</h2><p>{study.moves.length} {study.moves.length === 1 ? 'meio-lance' : 'meios-lances'}</p></div></div>
    </header>
    {rows.length ? <div className="moves" aria-label="Lista de lances">
      {rows.map(({ number, white, black }) => <div className="move-row" key={number}>
        <span className="move-number">{number}.</span>
        {[white, black].map((move, index) => move ? <button type="button" key={index}
          aria-current={cursor === move.ply ? 'step' : undefined} aria-label={`${number}${index === 0 ? '.' : '...'} ${move.san}`}
          onClick={(event) => { setCursor(move.ply); event.currentTarget.scrollIntoView({ block: 'nearest' }) }}>{move.san}</button> : <span key={index}>—</span>)}
      </div>)}
    </div> : <div className="history-empty">Faça um lance ou importe um PGN para começar.</div>}
    <footer className="history-actions">
      {actions.map(({ icon: Icon, label, to, disabled }) => <button type="button" key={label} className="icon-button"
        aria-label={label} title={label} disabled={disabled} onClick={() => setCursor(to)}><Icon size={17} /></button>)}
    </footer>
  </section>
}
