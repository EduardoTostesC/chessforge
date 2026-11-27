import { Cpu, Play, Settings2, Square } from 'lucide-react'
import type { Color } from 'chess.js'
import { formatVariation } from '../domain/chess'
import { formatScore, whiteWdl } from '../domain/evaluation'
import type { Analysis, EngineOptions } from '../infrastructure/desktop'

export const profiles = {
  'Rápido': { depth: 12, timeMs: 1500, multiPv: 2, threads: 1, hashMb: 32 },
  'Padrão': { depth: 18, timeMs: 5000, multiPv: 3, threads: 2, hashMb: 64 },
  'Profundo': { depth: 24, timeMs: 15000, multiPv: 3, threads: 4, hashMb: 128 },
} satisfies Record<string, EngineOptions>
export type Profile = keyof typeof profiles

export function EnginePanel({ fen, turn, status, configured, result, error, profile, setProfile, onSettings, onAnalyze, onCancel }: {
  fen: string
  turn: Color
  status: 'idle' | 'running' | 'cancelling'
  configured: boolean
  result: Analysis | null
  error: string
  profile: Profile
  setProfile: (profile: Profile) => void
  onSettings: () => void
  onAnalyze: () => void
  onCancel: () => void
}) {
  const options = profiles[profile]
  const main = result?.lines[0]
  const wdl = main && whiteWdl(main, turn)
  return <section className="panel engine-panel">
    <header className="panel-heading">
      <div className="panel-title"><span className="panel-symbol"><Cpu size={19} /></span><div><h2>Engine de análise</h2><p>{result?.engine ?? 'Stockfish via UCI'}</p></div></div>
      <button type="button" className="icon-button settings-control" aria-label="Configurações da engine" onClick={onSettings}><Settings2 size={17} /></button>
    </header>
    <div className="panel-body">
      {configured ? <>
        <div className="row between engine-profile"><label htmlFor="profile">Perfil</label>
          <select id="profile" value={profile} disabled={status !== 'idle'} onChange={(event) => setProfile(event.target.value as Profile)}>
            {Object.keys(profiles).map((option) => <option key={option}>{option}</option>)}
          </select>
        </div>
        <p className="muted engine-limits">Até {options.depth} de profundidade · {(options.timeMs / 1000).toLocaleString('pt-BR')} s · {options.multiPv} linhas</p>
        {status === 'idle'
          ? <button type="button" className="control accent wide" onClick={onAnalyze}><Play size={16} /> Analisar posição</button>
          : <button type="button" className="control wide" disabled={status === 'cancelling'} onClick={onCancel}><Square size={14} /> {status === 'cancelling' ? 'Cancelando…' : 'Cancelar análise'}</button>}
      </> : <div className="engine-empty">
        <p>Selecione o executável do Stockfish para analisar a posição e comparar os melhores lances.</p>
        <button type="button" className="control accent wide" onClick={onSettings}><Settings2 size={17} /> Configurar Stockfish</button>
      </div>}
      <div aria-live="polite">
        {status === 'running' && <p className="muted engine-feedback">Analisando a posição no seu computador…</p>}
        {error && <p className="error engine-feedback">{error}</p>}
        {result && <div className="engine-results">
          <div className="row between"><h3>Linhas da engine</h3>{main && <span className="muted">Prof. {main.depth}</span>}</div>
          {result.lines.map((line) => <div className="pv" key={line.rank}>
            <strong className="line-score">{formatScore(line, turn)}</strong>
            <span>{formatVariation(fen, line.pv) || 'Variante indisponível'}</span>
          </div>)}
          {result.bestMove && <p className="muted best-move">Melhor lance · {formatVariation(fen, [result.bestMove]) || result.bestMove}</p>}
          {!main && <p className="muted">A engine encerrou a busca sem fornecer variantes.</p>}
          {wdl && <p className="muted best-move">Brancas · V {(wdl[0] / 10).toLocaleString('pt-BR')}% · E {(wdl[1] / 10).toLocaleString('pt-BR')}% · D {(wdl[2] / 10).toLocaleString('pt-BR')}%</p>}
          {main?.nodes != null && <p className="muted best-move">{main.nodes.toLocaleString('pt-BR')} nós{main.nps != null ? ` · ${main.nps.toLocaleString('pt-BR')} nós/s` : ''}</p>}
        </div>}
      </div>
    </div>
  </section>
}
