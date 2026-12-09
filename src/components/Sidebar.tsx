import {
  Activity,
  BookMarked,
  BookOpen,
  ChartNoAxesCombined,
  CloudDownload,
  Compass,
  Crown,
  Database,
  Flame,
  LayoutDashboard,
  Library,
  PanelLeftClose,
  PanelLeftOpen,
  Settings2,
  Shield,
  Swords,
  Trophy,
} from 'lucide-react'
import pkg from '../../package.json'

export type View =
  | 'overview'
  | 'tactics'
  | 'openings'
  | 'middlegame'
  | 'endgames'
  | 'books'
  | 'library'
  | 'tournaments'
  | 'analysis'
  | 'catalog'
  | 'coach'
  | 'reviews'
  | 'integrations'
  | 'settings'

type NavItem = { key: View; label: string; Icon: typeof LayoutDashboard }

const NAV_GROUPS: { group: string; items: NavItem[] }[] = [
  {
    group: 'Início',
    items: [
      { key: 'overview', label: 'Visão geral', Icon: LayoutDashboard },
    ],
  },
  {
    group: 'Jogar e Analisar',
    items: [
      { key: 'analysis', label: 'Análise', Icon: ChartNoAxesCombined },
      { key: 'catalog', label: 'Minhas partidas', Icon: Database },
    ],
  },
  {
    group: 'Treinar',
    items: [
      { key: 'tactics', label: 'Táticas', Icon: Swords },
      { key: 'openings', label: 'Aberturas', Icon: BookOpen },
      { key: 'middlegame', label: 'Meio-jogo', Icon: Shield },
      { key: 'endgames', label: 'Finais', Icon: Crown },
    ],
  },
  {
    group: 'Estudar',
    items: [
      { key: 'books', label: 'Livros', Icon: BookMarked },
      { key: 'library', label: 'Biblioteca', Icon: Library },
    ],
  },
  {
    group: 'Evoluir',
    items: [
      { key: 'coach', label: 'Treinador pessoal', Icon: Compass },
      { key: 'reviews', label: 'Revisões', Icon: Activity },
      { key: 'tournaments', label: 'Campeonatos', Icon: Trophy },
    ],
  },
  {
    group: 'Preferências',
    items: [
      { key: 'integrations', label: 'Integrações', Icon: CloudDownload },
      { key: 'settings', label: 'Configurações', Icon: Settings2 },
    ],
  },
]

export function Sidebar({
  view,
  setView,
  collapsed,
  toggle,
}: {
  view: View
  setView: (view: View) => void
  collapsed: boolean
  toggle: () => void
}) {
  return (
    <aside className="sidebar">
      <div className="brand">
        <span className="brand-icon" aria-hidden>
          <Flame size={22} strokeWidth={2.5} />
        </span>
        <span className="brand-type">
          Chess<span>Forge</span>
          <small>Estúdio de xadrez</small>
        </span>
      </div>
      <nav aria-label="Navegação principal">
        {NAV_GROUPS.map(({ group, items }) => (
          <div key={group} className="sidebar-group">
            <p className="sidebar-label">{group}</p>
            {items.map(({ key, label, Icon }) => (
              <button
                key={key}
                type="button"
                className="nav-item"
                title={label}
                aria-label={label}
                aria-current={view === key ? 'page' : undefined}
                onClick={() => setView(key)}
              >
                <Icon size={18} />
                <span>{label}</span>
              </button>
            ))}
          </div>
        ))}
      </nav>
      <div className="sidebar-foot">
        <span className="version">ChessForge v{pkg.version}</span>
        <button
          type="button"
          className="icon-button"
          onClick={toggle}
          aria-label={collapsed ? 'Expandir barra lateral' : 'Recolher barra lateral'}
        >
          {collapsed ? <PanelLeftOpen size={17} /> : <PanelLeftClose size={17} />}
        </button>
      </div>
    </aside>
  )
}
