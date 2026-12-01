import {
  Activity,
  BookOpen,
  Brain,
  ChartNoAxesCombined,
  CloudDownload,
  Compass,
  Database,
  GraduationCap,
  LayoutDashboard,
  MoreHorizontal,
  Settings2,
  Trophy,
  X,
} from 'lucide-react'
import type { View } from './Sidebar'

const PRIMARY_TABS: { key: View; label: string; Icon: typeof LayoutDashboard }[] = [
  { key: 'overview', label: 'Início', Icon: LayoutDashboard },
  { key: 'analysis', label: 'Análise', Icon: ChartNoAxesCombined },
  { key: 'catalog', label: 'Banco', Icon: Database },
  { key: 'academy', label: 'Academia', Icon: GraduationCap },
]

const MORE_ITEMS: { key: View; label: string; description: string; Icon: typeof Activity }[] = [
  { key: 'review', label: 'Revisão e fila', description: 'Análise lance a lance e PGN anotado', Icon: Activity },
  { key: 'intelligence', label: 'Player Intelligence', description: 'Diagnósticos, fraquezas e evolução', Icon: Brain },
  { key: 'openings', label: 'Aberturas e repertório', description: 'Explorador ECO, árvore e FSRS-5', Icon: BookOpen },
  { key: 'coach', label: 'Treinador adaptativo', description: 'Plano diário, semanal e aderência', Icon: Compass },
  { key: 'proprep', label: 'Preparação Pro', description: 'Busca FTS5/posicional, torneios, adversários, Syzygy e relatórios', Icon: Trophy },
  { key: 'integrations', label: 'Integrações', description: 'Sincronização Chess.com e Lichess', Icon: CloudDownload },
  { key: 'settings', label: 'Configurações', description: 'Tema, engine e sincronização', Icon: Settings2 },
]

export function MobileBottomNav({
  view,
  moreOpen,
  onSelect,
  onToggleMore,
}: {
  view: View
  moreOpen: boolean
  onSelect: (view: View) => void
  onToggleMore: (open: boolean) => void
}) {
  const isMoreActive = MORE_ITEMS.some((item) => item.key === view)

  return (
    <>
      {moreOpen && (
        <div
          className="mobile-sheet-backdrop"
          role="presentation"
          onClick={() => onToggleMore(false)}
        >
          <section
            className="mobile-sheet"
            role="dialog"
            aria-modal="true"
            aria-label="Mais módulos do ChessForge"
            onClick={(event) => event.stopPropagation()}
          >
            <header className="mobile-sheet-header">
              <h2>Mais módulos</h2>
              <button
                type="button"
                className="icon-button"
                aria-label="Fechar menu"
                onClick={() => onToggleMore(false)}
              >
                <X size={18} />
              </button>
            </header>
            <div className="mobile-sheet-grid">
              {MORE_ITEMS.map(({ key, label, description, Icon }) => (
                <button
                  key={key}
                  type="button"
                  className={view === key ? 'mobile-sheet-item active' : 'mobile-sheet-item'}
                  onClick={() => {
                    onToggleMore(false)
                    onSelect(key)
                  }}
                >
                  <Icon size={20} />
                  <div>
                    <strong>{label}</strong>
                    <small>{description}</small>
                  </div>
                </button>
              ))}
            </div>
          </section>
        </div>
      )}

      <nav className="mobile-bottom-nav" aria-label="Navegação inferior mobile">
        {PRIMARY_TABS.map(({ key, label, Icon }) => (
          <button
            key={key}
            type="button"
            className={view === key && !moreOpen ? 'mobile-nav-btn active' : 'mobile-nav-btn'}
            aria-current={view === key ? 'page' : undefined}
            onClick={() => {
              onToggleMore(false)
              onSelect(key)
            }}
          >
            <Icon size={20} />
            <span>{label}</span>
          </button>
        ))}
        <button
          type="button"
          className={moreOpen || isMoreActive ? 'mobile-nav-btn active' : 'mobile-nav-btn'}
          aria-expanded={moreOpen}
          onClick={() => onToggleMore(!moreOpen)}
        >
          <MoreHorizontal size={20} />
          <span>Mais</span>
        </button>
      </nav>
    </>
  )
}
