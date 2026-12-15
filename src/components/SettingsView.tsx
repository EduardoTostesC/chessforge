import { useEffect, useState } from 'react'
import { CloudDownload, Compass, Cpu, FileDown, FolderOpen, HardDrive, Info, MonitorCog, Moon, RotateCcw, SlidersHorizontal, Sparkles, Sun } from 'lucide-react'
import {
  describeError,
  desktop,
  desktopAvailable,
  exportTextDocument,
  initialPlatformCapabilities,
  type BackupApplyReport,
  type PlatformCapabilities,
  type PlatformInfo,
  type Settings,
  type TechnicalDiagnosticsView,
} from '../infrastructure/desktop'
import { BackupPanel } from './BackupPanel'

type SettingsCategory = 'general' | 'analysis' | 'training' | 'backup' | 'about'

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`
  return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`
}

export function SettingsView({
  settings,
  busy,
  engineBusy,
  platformCaps = initialPlatformCapabilities,
  platformInfo = null,
  informalBlunderLabel = false,
  onToggleInformalBlunder,
  onOpenOnboarding,
  onChoose,
  onChange,
  onBackupApplied,
}: {
  settings: Settings
  busy: boolean
  engineBusy?: boolean
  platformCaps?: PlatformCapabilities
  platformInfo?: PlatformInfo | null
  informalBlunderLabel?: boolean
  onToggleInformalBlunder?: (enabled: boolean) => void
  onOpenOnboarding?: () => void
  onChoose: () => void
  onChange: (settings: Settings) => void
  onBackupApplied?: (report: BackupApplyReport) => void
}) {
  const [category, setCategory] = useState<SettingsCategory>('general')
  const lockEngine = busy || Boolean(engineBusy)
  const isMobile = platformCaps.isMobile
  const threadChoices = isMobile ? [1, 2, 4] : [1, 2, 4, 6, 8, 12, 16]
  const bgThreadChoices = isMobile ? [1, 2] : [1, 2, 4, 6, 8]
  const hashChoices = isMobile ? [16, 24, 32, 48, 64] : [16, 32, 64, 128, 256, 512, 1024]
  const [diag, setDiag] = useState<TechnicalDiagnosticsView | null>(null)
  const [diagFeedback, setDiagFeedback] = useState<string>('')

  useEffect(() => {
    if (!desktopAvailable) return
    let mounted = true
    desktop.getTechnicalDiagnostics().then((info) => {
      if (mounted) setDiag(info)
    }).catch(() => {
      // Diagnóstico opcional em modo prévia web
    })
    return () => { mounted = false }
  }, [settings.enginePath])

  async function handleExportDiagnostics() {
    setDiagFeedback('')
    try {
      const latest = desktopAvailable
        ? await desktop.getTechnicalDiagnostics()
        : {
            appVersion: '1.0.0-rc.4',
            os: platformCaps.os,
            arch: 'web-preview',
            sqliteSchemaVersion: 19,
            databaseBytes: 0,
            totalGames: 0,
            personalProfiles: 0,
            linkedAccounts: 0,
            analyzedGames: 0,
            booksInstalled: 13,
            tournamentsCount: 0,
            dueReviewsCount: 0,
            embeddedEngineAvailable: Boolean(platformInfo?.embeddedEngineAvailable),
            engineConfigured: Boolean(settings.enginePath),
            engineBackend: platformInfo?.backendName ?? 'web-preview',
            engineName: platformInfo?.embeddedEngineAvailable ? 'Stockfish 19 (embutido)' : null,
            privacyNotice: 'Relatório 100% local e sanitizado: nenhum PGN pessoal, credencial, token ou PDF privado foi incluído.',
          }
      setDiag(latest)
      const payload = JSON.stringify(
        {
          generatedAtUtc: new Date().toISOString(),
          diagnostics: latest,
          uiSettings: {
            theme: settings.theme,
            syncOnStartup: Boolean(settings.syncOnStartup),
            analysisThreads: settings.analysisThreads ?? (isMobile ? 1 : 2),
            analysisHashMb: settings.analysisHashMb ?? (isMobile ? 32 : 64),
          },
        },
        null,
        2,
      )
      await exportTextDocument(payload, `chessforge-diagnostico-v${latest.appVersion}.json`, 'application/json')
      setDiagFeedback('Relatório técnico sanitizado exportado localmente (nenhum dado pessoal enviado pela rede).')
    } catch (err) {
      setDiagFeedback(`Falha ao exportar diagnóstico: ${describeError(err)}`)
    }
  }

  const embeddedReady = Boolean(platformInfo?.embeddedEngineAvailable || diag?.embeddedEngineAvailable)
  const usingCustomPath = Boolean(
    settings.enginePath && platformInfo?.embeddedEnginePath && settings.enginePath !== platformInfo.embeddedEnginePath,
  )

  return (
    <div className="settings-shell">
      <div className="settings-tabs" role="tablist" aria-label="Categorias de Configurações">
        <button type="button" role="tab" aria-selected={category === 'general'} className={category === 'general' ? 'control accent compact' : 'control subtle compact'} onClick={() => setCategory('general')}>
          <MonitorCog size={15} /> Aparência e experiência
        </button>
        <button type="button" role="tab" aria-selected={category === 'analysis'} className={category === 'analysis' ? 'control accent compact' : 'control subtle compact'} onClick={() => setCategory('analysis')}>
          <Cpu size={15} /> Análise e Stockfish
        </button>
        <button type="button" role="tab" aria-selected={category === 'training'} className={category === 'training' ? 'control accent compact' : 'control subtle compact'} onClick={() => setCategory('training')}>
          <SlidersHorizontal size={15} /> Treinamento e linguagem
        </button>
        <button type="button" role="tab" aria-selected={category === 'backup'} className={category === 'backup' ? 'control accent compact' : 'control subtle compact'} onClick={() => setCategory('backup')}>
          <HardDrive size={15} /> Backup e transferência
        </button>
        <button type="button" role="tab" aria-selected={category === 'about'} className={category === 'about' ? 'control accent compact' : 'control subtle compact'} onClick={() => setCategory('about')}>
          <Info size={15} /> Sobre e diagnóstico
        </button>
      </div>

      {category === 'general' && (
        <div className="settings-grid">
          <section className="panel">
            <header className="panel-heading">
              <div className="panel-title"><span className="panel-symbol"><MonitorCog size={19} /></span><div><h2>Aparência</h2><p>Escolha o tema mais confortável para estudar</p></div></div>
            </header>
            <div className="panel-body settings-body">
              <div className="row wrap">
                <button type="button" className="control" aria-pressed={settings.theme === 'dark'} disabled={busy}
                  onClick={() => onChange({ ...settings, theme: 'dark' })}><Moon size={16} /> Escuro</button>
                <button type="button" className="control" aria-pressed={settings.theme === 'light'} disabled={busy}
                  onClick={() => onChange({ ...settings, theme: 'light' })}><Sun size={16} /> Claro</button>
              </div>
              <hr className="settings-divider" />
              <div className="settings-toggle-stack">
                <label className="auto-analyze-toggle">
                  <input
                    type="checkbox"
                    checked={Boolean(settings.showAdvancedTechnical)}
                    disabled={busy}
                    onChange={(event) => onChange({ ...settings, showAdvancedTechnical: event.target.checked })}
                  />
                  <span>
                    <strong>Mostrar informações técnicas avançadas</strong>
                    <small className="muted" style={{ display: 'block' }}>
                      Exibe métricas estatísticas, detalhes da engine, informações de algoritmos e indicadores especializados.
                    </small>
                  </span>
                </label>
                <label className="auto-analyze-toggle">
                  <input
                    type="checkbox"
                    checked={settings.enableGamification ?? true}
                    disabled={busy}
                    onChange={(event) => onChange({ ...settings, enableGamification: event.target.checked })}
                  />
                  <span>
                    <strong>Mostrar sequências e marcos de aprendizado</strong>
                    <small className="muted" style={{ display: 'block' }}>
                      Exibe sequência consistente (respeitando dias de descanso) e conquistas pedagógicas.
                    </small>
                  </span>
                </label>
                <label className="auto-analyze-toggle">
                  <input
                    type="checkbox"
                    checked={Boolean(settings.reduceAnimations)}
                    disabled={busy}
                    onChange={(event) => onChange({ ...settings, reduceAnimations: event.target.checked })}
                  />
                  <span>
                    <strong>Reduzir animações</strong>
                    <small className="muted" style={{ display: 'block' }}>
                      Diminui transições visuais para maior conforto e foco.
                    </small>
                  </span>
                </label>
                <label className="auto-analyze-toggle">
                  <input
                    type="checkbox"
                    checked={settings.soundEffects ?? true}
                    disabled={busy}
                    onChange={(event) => onChange({ ...settings, soundEffects: event.target.checked })}
                  />
                  <span>
                    <strong>Sons sutis de tabuleiro e feedback</strong>
                    <small className="muted" style={{ display: 'block' }}>
                      Ativa ou silencia feedback sonoro durante exercícios.
                    </small>
                  </span>
                </label>
              </div>
            </div>
          </section>

          <section className="panel">
            <header className="panel-heading">
              <div className="panel-title"><span className="panel-symbol"><Compass size={19} /></span><div><h2>Meu plano e personalização</h2><p>Revise objetivos, metas, disponibilidade ou refaça o diagnóstico</p></div></div>
            </header>
            <div className="panel-body settings-body">
              <p className="muted">
                Você pode atualizar seus objetivos, horários semanais, dias de descanso ou metas de rating a qualquer momento — seu histórico e progresso nunca são apagados.
              </p>
              {onOpenOnboarding && (
                <button type="button" className="control accent" onClick={onOpenOnboarding}>
                  <Sparkles size={15} /> Editar plano inicial e metas
                </button>
              )}
            </div>
          </section>

          <section className="panel">
            <header className="panel-heading">
              <div className="panel-title"><span className="panel-symbol"><CloudDownload size={19} /></span><div><h2>Sincronização ao abrir</h2><p>Atualização automática opcional das suas contas</p></div></div>
            </header>
            <div className="panel-body settings-body">
              <p className="muted">
                {desktopAvailable
                  ? 'Quando ativada, importa automaticamente novas partidas públicas das contas Chess.com/Lichess vinculadas.'
                  : 'Disponível no aplicativo instalado para Windows e Android.'}
              </p>
              <label className="auto-analyze-toggle">
                <input
                  type="checkbox"
                  checked={Boolean(settings.syncOnStartup)}
                  disabled={!desktopAvailable || busy}
                  onChange={(event) => onChange({ ...settings, syncOnStartup: event.target.checked })}
                />
                Sincronizar contas vinculadas ao abrir o ChessForge
              </label>
            </div>
          </section>
        </div>
      )}

      {category === 'analysis' && (
        <div className="settings-grid">
          <section className="panel">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><Cpu size={19} /></span>
                <div>
                  <h2>Stockfish 19</h2>
                  <p>{isMobile ? 'Motor embutido nativamente no aplicativo Android' : 'Motor incluído na instalação (pronto para uso)'}</p>
                </div>
              </div>
            </header>
            <div className="panel-body settings-body">
              {isMobile ? (
                <>
                  <p className="muted">
                    No Android, o Stockfish 19 nativo já vem incluído no aplicativo — pronto para usar offline sem downloads extras.
                  </p>
                  <p className="path-label">
                    Status:{' '}
                    <strong>
                      {embeddedReady
                        ? 'Stockfish 19 embutido pronto'
                        : 'Biblioteca nativa não detectada nesta prévia'}
                    </strong>
                  </p>
                </>
              ) : (
                <>
                  <p className="muted">{desktopAvailable
                    ? embeddedReady
                      ? 'O Stockfish 19 oficial já está incluído no ChessForge e ativo automaticamente. Opcionalmente, você pode apontar outro motor UCI.'
                      : 'Selecione o executável do Stockfish para habilitar a análise local.'
                    : 'A execução local do Stockfish 19 está integrada ao aplicativo instalado (Windows e Android).'}</p>
                  {settings.enginePath && <p className="path-label" title={settings.enginePath}>{settings.enginePath}</p>}
                  <div className="row wrap">
                    <button type="button" className="control accent" onClick={onChoose} disabled={!desktopAvailable || lockEngine}>
                      <FolderOpen size={17} /> {settings.enginePath ? 'Usar outro executável UCI' : 'Selecionar executável'}
                    </button>
                    {usingCustomPath && embeddedReady && <button type="button" className="control" disabled={lockEngine}
                      onClick={() => onChange({ ...settings, enginePath: platformInfo?.embeddedEnginePath ?? null })}>
                      <RotateCcw size={15} /> Restaurar Stockfish 19 embutido
                    </button>}
                    {settings.enginePath && !embeddedReady && <button type="button" className="control" disabled={lockEngine}
                      onClick={() => onChange({ ...settings, enginePath: null })}>Remover engine</button>}
                  </div>
                </>
              )}
              <div className="settings-resources-grid">
                <div className="catalog-field">
                  <label htmlFor="settings-threads">Núcleos de CPU (análise ao vivo)</label>
                  <select
                    id="settings-threads"
                    value={settings.analysisThreads ?? (isMobile ? 1 : 2)}
                    disabled={!desktopAvailable || lockEngine}
                    onChange={(event) => onChange({ ...settings, analysisThreads: Number(event.target.value) })}
                  >
                    {threadChoices.map((n) => (
                      <option key={n} value={n}>{n} {n === 1 ? 'núcleo' : 'núcleos'}</option>
                    ))}
                  </select>
                </div>
                <div className="catalog-field">
                  <label htmlFor="settings-bg-threads">Núcleos de CPU (fila em segundo plano)</label>
                  <select
                    id="settings-bg-threads"
                    value={settings.backgroundAnalysisThreads ?? 1}
                    disabled={!desktopAvailable || lockEngine}
                    onChange={(event) => onChange({ ...settings, backgroundAnalysisThreads: Number(event.target.value) })}
                  >
                    {bgThreadChoices.map((n) => (
                      <option key={n} value={n}>{n} {n === 1 ? 'núcleo' : 'núcleos'}</option>
                    ))}
                  </select>
                </div>
                <div className="catalog-field">
                  <label htmlFor="settings-hash">Memória da análise (Hash MB)</label>
                  <select
                    id="settings-hash"
                    value={settings.analysisHashMb ?? (isMobile ? 32 : 64)}
                    disabled={!desktopAvailable || lockEngine}
                    onChange={(event) => onChange({ ...settings, analysisHashMb: Number(event.target.value) })}
                  >
                    {hashChoices.map((mb) => (
                      <option key={mb} value={mb}>{mb} MB</option>
                    ))}
                  </select>
                </div>
              </div>
            </div>
          </section>
        </div>
      )}

      {category === 'training' && (
        <div className="settings-grid">
          <section className="panel">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><SlidersHorizontal size={19} /></span>
                <div>
                  <h2>Terminologia e classificação de lances</h2>
                  <p>Personalize como os erros críticos aparecem na revisão</p>
                </div>
              </div>
            </header>
            <div className="panel-body settings-body">
              <p className="muted">
                Por padrão, o ChessForge usa a nomenclatura profissional: <strong>Melhor lance</strong>, <strong>Bom lance</strong>, <strong>Imprecisão</strong>, <strong>Erro</strong> e <strong>Erro grave</strong>. Os limiares matemáticos não mudam.
              </p>
              <label className="auto-analyze-toggle">
                <input
                  type="checkbox"
                  checked={informalBlunderLabel}
                  onChange={(event) => onToggleInformalBlunder?.(event.target.checked)}
                />
                Usar expressão informal &ldquo;Capivarada&rdquo; no lugar de &ldquo;Erro grave&rdquo;
              </label>
            </div>
          </section>
        </div>
      )}

      {category === 'backup' && (
        <div className="settings-grid">
          <BackupPanel busy={busy} platformCaps={platformCaps} onApplied={onBackupApplied} />
        </div>
      )}

      {category === 'about' && (
        <div className="settings-grid">
          <section className="panel" aria-label="Informações técnicas e diagnóstico">
            <header className="panel-heading">
              <div className="panel-title">
                <span className="panel-symbol"><Info size={19} /></span>
                <div>
                  <h2>Sobre, armazenamento e diagnóstico</h2>
                  <p>Versão instalada, tamanho do banco local, licenças e relatório técnico</p>
                </div>
              </div>
            </header>
            <div className="panel-body settings-body">
              <dl className="overview-stats">
                <div><dt>Versão</dt><dd>{diag?.appVersion ?? '1.0.0-rc.4'}</dd></div>
                <div><dt>Esquema SQLite</dt><dd>v{diag?.sqliteSchemaVersion ?? 19}</dd></div>
                <div><dt>Armazenamento</dt><dd>{diag ? formatBytes(diag.databaseBytes) : '—'}</dd></div>
                <div><dt>Livros instalados</dt><dd>{diag?.booksInstalled ?? 13}</dd></div>
              </dl>
              <p className="muted">
                Motor Stockfish 19 distribuído como processo UCI isolado sob licença GNU GPLv3 (texto integral em{' '}
                <code>licenses/stockfish/COPYING.txt</code> e inventário em <code>THIRD_PARTY_LICENSES.md</code>).
                Nenhum dado pessoal, PGN ou log é enviado automaticamente para servidores externos.
              </p>
              <div className="row wrap">
                <button type="button" className="control" onClick={handleExportDiagnostics}>
                  <FileDown size={16} /> Exportar diagnóstico técnico (JSON)
                </button>
              </div>
              {diagFeedback && <p className="feedback">{diagFeedback}</p>}
            </div>
          </section>
        </div>
      )}
    </div>
  )
}
