import { Cpu, Play, Settings2, Square as StopIcon, Zap } from 'lucide-react'
import type { Color, Square } from 'chess.js'
import { useExperiencePreferences } from '../context/PreferencesContext'
import { formatVariation, parseUciArrow } from '../domain/chess'
import { formatScore, whiteWdl } from '../domain/evaluation'
import { formatAlternativeLinesLabel } from '../domain/terminology'
import type { Analysis, EngineOptions } from '../infrastructure/desktop'
import { mobileEngineProfiles, type MobileEngineProfileName } from '../infrastructure/mobile-engine'

export const profiles = {
  'Rápido': { depth: 12, timeMs: 1500, multiPv: 2, threads: 1, hashMb: 32 },
  'Padrão': { depth: 18, timeMs: 5000, multiPv: 3, threads: 2, hashMb: 64 },
  'Profundo': { depth: 24, timeMs: 15000, multiPv: 3, threads: 4, hashMb: 128 },
} satisfies Record<string, EngineOptions>
export type Profile = keyof typeof profiles
export type AnyEngineProfile = Profile | MobileEngineProfileName

export function resolveProfileOptions(profile: AnyEngineProfile, isMobile: boolean): EngineOptions {
  if (isMobile && profile in mobileEngineProfiles) {
    return mobileEngineProfiles[profile as MobileEngineProfileName]
  }
  if (profile in profiles) {
    return profiles[profile as Profile]
  }
  return isMobile ? mobileEngineProfiles['Equilibrado'] : profiles['Padrão']
}

export function EnginePanel({
  fen,
  turn,
  status,
  configured,
  isMobile = false,
  thermalNotice = null,
  result,
  error,
  profile,
  autoAnalyze,
  setAutoAnalyze,
  setProfile,
  onSettings,
  onAnalyze,
  onCancel,
  onPlayUci,
  onHoverArrow,
}: {
  fen: string
  turn: Color
  status: 'idle' | 'running' | 'cancelling'
  configured: boolean
  isMobile?: boolean
  thermalNotice?: string | null
  result: Analysis | null
  error: string
  profile: AnyEngineProfile
  autoAnalyze: boolean
  setAutoAnalyze: (value: boolean) => void
  setProfile: (profile: AnyEngineProfile) => void
  onSettings: () => void
  onAnalyze: () => void
  onCancel: () => void
  onPlayUci?: (uci: string) => void
  onHoverArrow?: (arrow: { from: Square; to: Square } | null) => void
}) {
  const prefs = useExperiencePreferences()
  const activeCatalog = isMobile ? mobileEngineProfiles : profiles
  const activeKey = (profile in activeCatalog
    ? profile
    : isMobile
      ? 'Equilibrado'
      : 'Padrão') as AnyEngineProfile
  const options = resolveProfileOptions(activeKey, isMobile)
  const main = result?.lines[0]
  const wdl = main && whiteWdl(main, turn)
  const wdlTotal = wdl ? Math.max(1, wdl[0] + wdl[1] + wdl[2]) : 1000

  return (
    <section className="panel engine-panel">
      <header className="panel-heading">
        <div className="panel-title">
          <span className="panel-symbol"><Cpu size={19} /></span>
          <div>
            <h2>Análise com Stockfish</h2>
            <p>{result?.engine ?? 'Motor local integrado'}</p>
          </div>
        </div>
        <button type="button" className="icon-button settings-control" aria-label="Configurações da engine" onClick={onSettings}>
          <Settings2 size={17} />
        </button>
      </header>
      <div className="panel-body">
        {configured ? (
          <>
            <div className="row between engine-profile">
              <label htmlFor="profile">Perfil</label>
              <select id="profile" value={activeKey} disabled={status !== 'idle'} onChange={(event) => setProfile(event.target.value as AnyEngineProfile)}>
                {Object.keys(activeCatalog).map((option) => <option key={option}>{option}</option>)}
              </select>
            </div>
            <p className="muted engine-limits">
              Profundidade até {options.depth} · {(options.timeMs / 1000).toLocaleString('pt-BR')} s · {formatAlternativeLinesLabel(options.multiPv, prefs.showAdvancedTechnical)}
            </p>
            {thermalNotice && (
              <p className="muted engine-feedback" role="status">{thermalNotice}</p>
            )}
            <div className="engine-controls">
              {status === 'idle'
                ? <button type="button" className="control accent wide" onClick={onAnalyze}><Play size={16} /> Analisar posição</button>
                : <button type="button" className="control wide" disabled={status === 'cancelling'} onClick={onCancel}><StopIcon size={14} /> {status === 'cancelling' ? 'Cancelando…' : 'Cancelar análise'}</button>}
              <label className="auto-analyze-toggle">
                <input
                  type="checkbox"
                  checked={autoAnalyze}
                  onChange={(event) => setAutoAnalyze(event.target.checked)}
                />
                <Zap size={13} /> Analisar automaticamente ao navegar
              </label>
            </div>
          </>
        ) : (
          <div className="engine-empty">
            <p>
              {isMobile
                ? 'A engine nativa mobile (libstockfish.so) não está disponível nesta sessão. Consulte Configurações para detalhes.'
                : 'Selecione ou verifique o Stockfish em Configurações para analisar a posição e comparar os melhores lances.'}
            </p>
            <button type="button" className="control accent wide" onClick={onSettings}>
              <Settings2 size={17} /> {isMobile ? 'Ver status da engine mobile' : 'Configurar Stockfish'}
            </button>
          </div>
        )}
        <div aria-live="polite">
          {status === 'running' && (
            <p className="muted engine-feedback">
              {main
                ? `Analisando em tempo real · Profundidade ${main.depth}…`
                : 'Analisando a posição atual…'}
            </p>
          )}
          {error && <p className="error engine-feedback">{error}</p>}
          {result && (
            <div className="engine-results" onMouseLeave={() => onHoverArrow?.(null)}>
              <div className="row between">
                <h3>Linhas alternativas</h3>
                {main && (
                  <span className="muted mono-tag">
                    Profundidade {main.depth}
                  </span>
                )}
              </div>
              {result.lines.map((line) => {
                const firstMove = line.pv[0]
                const sanLine = line.pv.length ? formatVariation(fen, line.pv) : ''
                const scoreText = formatScore(line, turn)
                const playable = Boolean(firstMove && onPlayUci)
                return playable ? (
                  <button
                    type="button"
                    className="pv pv-button"
                    key={line.rank}
                    title="Clique para testar o primeiro lance desta linha no tabuleiro"
                    onMouseEnter={() => onHoverArrow?.(parseUciArrow(firstMove))}
                    onFocus={() => onHoverArrow?.(parseUciArrow(firstMove))}
                    onBlur={() => onHoverArrow?.(null)}
                    onClick={() => firstMove && onPlayUci?.(firstMove)}
                  >
                    <strong className="line-score">{scoreText}</strong>
                    <span className="pv-moves">{sanLine || 'Variante indisponível'}</span>
                  </button>
                ) : (
                  <div className="pv" key={line.rank}>
                    <strong className="line-score">{scoreText}</strong>
                    <span className="pv-moves">{line.pv.length === 0 ? 'Posição final (sem lances legais)' : (sanLine || 'Variante indisponível')}</span>
                  </div>
                )
              })}
              {result.bestMove && (
                <p className="muted best-move">
                  Melhor lance · <strong>{formatVariation(fen, [result.bestMove]) || result.bestMove}</strong>
                </p>
              )}
              {!main && <p className="muted">A engine encerrou a busca sem fornecer variantes.</p>}
              {wdl && (
                <div className="wdl-block" aria-label={`Chance estimada (Brancas): vitória ${(wdl[0] / 10).toLocaleString('pt-BR')}%, empate ${(wdl[1] / 10).toLocaleString('pt-BR')}%, derrota ${(wdl[2] / 10).toLocaleString('pt-BR')}%`}>
                  <div className="wdl-bar" aria-hidden="true">
                    {wdl[0] > 0 && <span className="wdl-win" style={{ flexGrow: wdl[0] / wdlTotal }} />}
                    {wdl[1] > 0 && <span className="wdl-draw" style={{ flexGrow: wdl[1] / wdlTotal }} />}
                    {wdl[2] > 0 && <span className="wdl-loss" style={{ flexGrow: wdl[2] / wdlTotal }} />}
                  </div>
                  <div className="wdl-legend muted">
                    <span>Chance estimada (Brancas): Vitória {(wdl[0] / 10).toLocaleString('pt-BR')}%</span>
                    <span>Empate {(wdl[1] / 10).toLocaleString('pt-BR')}%</span>
                    <span>Derrota {(wdl[2] / 10).toLocaleString('pt-BR')}%</span>
                  </div>
                </div>
              )}
              {prefs.showAdvancedTechnical && (main?.nodes != null || result.nnueNetwork) && (
                <details className="advanced-details">
                  <summary>Detalhes técnicos da busca</summary>
                  <div className="advanced-details-body muted">
                    {main && <span>Profundidade seletiva: {main.depth}{main.seldepth ? `/${main.seldepth}` : ''}</span>}
                    {main?.nodes != null && (
                      <span>
                        Nós avaliados: {main.nodes.toLocaleString('pt-BR')}
                        {main.nps != null ? ` (${main.nps.toLocaleString('pt-BR')} nós/s)` : ''}
                      </span>
                    )}
                    {result.nnueNetwork && <span>Rede NNUE: {result.nnueNetwork}</span>}
                    <span>Memória hash: {options.hashMb} MB</span>
                  </div>
                </details>
              )}
            </div>
          )}
        </div>
      </div>
    </section>
  )
}
