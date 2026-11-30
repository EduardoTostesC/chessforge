import { useEffect, useRef } from 'react'
import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight, GitBranch, ListOrdered, Undo2 } from 'lucide-react'
import type { Move } from 'chess.js'
import type { Study } from '../domain/chess'

export type ExplorationState = {
  anchor: number
  moves: Move[]
  index: number
}

export function MoveHistory({
  study,
  cursor,
  exploration,
  setCursor,
  onStepExploration,
  onExitExploration,
  onUndoExploration,
}: {
  study: Study
  cursor: number
  exploration: ExplorationState | null
  setCursor: (cursor: number) => void
  onStepExploration: (index: number) => void
  onExitExploration: () => void
  onUndoExploration: () => void
}) {
  const listRef = useRef<HTMLDivElement>(null)
  const rows: { number: string; white?: { san: string; ply: number }; black?: { san: string; ply: number } }[] = []
  study.moves.forEach((move, index) => {
    const number = move.before.split(' ')[5]
    const last = rows.at(-1)
    const row = last?.number === number ? last : { number }
    if (row !== last) rows.push(row)
    row[move.color === 'w' ? 'white' : 'black'] = { san: move.san, ply: index + 1 }
  })

  // Rola apenas o container interno de lances (sem deslocar a viewport da janela).
  useEffect(() => {
    const container = listRef.current
    if (!container) return
    if (cursor === 0) {
      container.scrollTop = 0
      return
    }
    const active = container.querySelector<HTMLButtonElement>('[aria-current="step"]')
    if (!active) return
    const pad = 6
    const containerRect = container.getBoundingClientRect()
    const activeRect = active.getBoundingClientRect()
    const top = activeRect.top - containerRect.top + container.scrollTop
    const bottom = top + activeRect.height
    if (top < container.scrollTop + pad) {
      container.scrollTop = Math.max(0, top - pad)
    } else if (bottom > container.scrollTop + container.clientHeight - pad) {
      container.scrollTop = bottom - container.clientHeight + pad
    }
  }, [cursor, study.pgn])

  const activePly = exploration ? exploration.anchor : cursor
  const metaParts = [
    study.headers.ECO && study.headers.ECO !== '?' ? study.headers.ECO : '',
    study.headers.Event && study.headers.Event !== '?' ? study.headers.Event : '',
    study.headers.Date && !/^\?{4}/.test(study.headers.Date) ? study.headers.Date : '',
    study.headers.Result && study.headers.Result !== '*' && study.headers.Result !== '?' ? study.headers.Result : '',
  ].filter(Boolean)

  const actions = [
    {
      icon: ChevronsLeft,
      label: 'Posição inicial',
      onClick: () => { onExitExploration(); setCursor(0) },
      disabled: !exploration && cursor === 0,
    },
    {
      icon: ChevronLeft,
      label: 'Lance anterior',
      onClick: () => {
        if (exploration) {
          if (exploration.index > 1) onStepExploration(exploration.index - 1)
          else onExitExploration()
        } else {
          setCursor(Math.max(0, cursor - 1))
        }
      },
      disabled: !exploration && cursor === 0,
    },
    {
      icon: ChevronRight,
      label: 'Próximo lance',
      onClick: () => {
        if (exploration) {
          if (exploration.index < exploration.moves.length) onStepExploration(exploration.index + 1)
        } else {
          setCursor(Math.min(study.moves.length, cursor + 1))
        }
      },
      disabled: exploration ? exploration.index >= exploration.moves.length : cursor === study.moves.length,
    },
    {
      icon: ChevronsRight,
      label: 'Último lance',
      onClick: () => {
        if (exploration) onStepExploration(exploration.moves.length)
        else setCursor(study.moves.length)
      },
      disabled: exploration ? exploration.index >= exploration.moves.length : cursor === study.moves.length,
    },
  ]

  return (
    <section className="panel history-panel">
      <header className="panel-heading">
        <div className="panel-title">
          <span className="panel-symbol"><ListOrdered size={19} /></span>
          <div>
            <h2>Histórico de lances</h2>
            <p>{study.moves.length} {study.moves.length === 1 ? 'meio-lance' : 'meios-lances'}</p>
          </div>
        </div>
        {study.headers.ECO && study.headers.ECO !== '?' && (
          <span className="eco-badge" title="Código ECO da abertura">{study.headers.ECO}</span>
        )}
      </header>
      {metaParts.length > 0 && (
        <div className="history-meta">{metaParts.join(' · ')}</div>
      )}
      {exploration && (
        <div className="exploration-bar" role="status">
          <div className="exploration-head">
            <span className="exploration-label"><GitBranch size={14} /> Linha de exploração</span>
            <div className="row">
              <button type="button" className="control subtle compact" onClick={onUndoExploration} title="Remover último lance explorado">
                <Undo2 size={13} /> Desfazer
              </button>
              <button type="button" className="control compact" onClick={onExitExploration}>
                Voltar à linha principal
              </button>
            </div>
          </div>
          <div className="exploration-moves">
            {exploration.moves.map((move, idx) => {
              const num = move.before.split(' ')[5]
              const prefix = move.color === 'w' ? `${num}. ` : idx === 0 ? `${num}... ` : ''
              const step = idx + 1
              return (
                <button
                  type="button"
                  key={`${step}-${move.lan}`}
                  className={`exploration-move ${exploration.index === step ? 'current' : ''}`}
                  onClick={() => onStepExploration(step)}
                >
                  {prefix}{move.san}
                </button>
              )
            })}
          </div>
        </div>
      )}
      {rows.length ? (
        <div ref={listRef} className="moves" aria-label="Lista de lances">
          {rows.map(({ number, white, black }) => (
            <div className="move-row" key={number}>
              <span className="move-number">{number}.</span>
              {[white, black].map((move, index) => move ? (
                <button
                  type="button"
                  key={index}
                  aria-current={activePly === move.ply ? 'step' : undefined}
                  aria-label={`${number}${index === 0 ? '.' : '...'} ${move.san}`}
                  onClick={() => {
                    onExitExploration()
                    setCursor(move.ply)
                  }}
                >
                  {move.san}
                </button>
              ) : <span key={index} className="muted">—</span>)}
            </div>
          ))}
        </div>
      ) : (
        <div className="history-empty">Faça um lance ou importe um PGN para começar.</div>
      )}
      <footer className="history-actions">
        {actions.map(({ icon: Icon, label, onClick, disabled }) => (
          <button
            type="button"
            key={label}
            className="icon-button"
            aria-label={label}
            title={label}
            disabled={disabled}
            onClick={onClick}
          >
            <Icon size={17} />
          </button>
        ))}
      </footer>
    </section>
  )
}
