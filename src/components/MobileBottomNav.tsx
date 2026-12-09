import {
  Activity,
  BookMarked,
  BookOpen,
  ChartNoAxesCombined,
  CloudDownload,
  Compass,
  Crown,
  Database,
  LayoutDashboard,
  Library,
  MoreHorizontal,
  Settings2,
  Shield,
  Swords,
  Trophy,
  X,
} from 'lucide-react'
import type { View } from './Sidebar'

type MobileDestination = {
  key: View
  label: string
  description: string
  Icon: typeof LayoutDashboard
}

const SHEET_SECTIONS: { title: string; items: MobileDestination[] }[] = [
  {
    title: 'Treinar',
    items: [
      { key: 'tactics', label: 'Táticas', description: 'Trilhas, cálculo e seus erros', Icon: Swords },
      { key: 'openings', label: 'Aberturas', description: 'Cursos, repertório e explorador', Icon: BookOpen },
      { key: 'middlegame', label: 'Meio-jogo', description: 'Estratégia, cálculo e partidas modelo', Icon: Shield },
      { key: 'endgames', label: 'Finais', description: 'Técnica essencial, prática e tablebases', Icon: Crown },
    ],
  },
  {
    title: 'Analisar e Partidas',
    items: [
      { key: 'analysis', label: 'Análise', description: 'Tabuleiro livre com Stockfish 19', Icon: ChartNoAxesCombined },
      { key: 'catalog', label: 'Minhas partidas', description: 'Partidas importadas e busca rápida', Icon: Database },
      { key: 'reviews', label: 'Revisões', description: 'Revisão de partidas e revisão espaçada', Icon: Activity },
    ],
  },
  {
    title: 'Estudar e Evoluir',
    items: [
      { key: 'books', label: 'Livros', description: 'Livros interativos, leitura e exercícios', Icon: BookMarked },
      { key: 'library', label: 'Biblioteca', description: 'Partidas históricas, estudos e PDFs locais', Icon: Library },
      { key: 'coach', label: 'Treinador pessoal', description: 'Plano diário e diagnóstico do jogador', Icon: Compass },
      { key: 'tournaments', label: 'Campeonatos', description: 'Preparação competitiva e adversários', Icon: Trophy },
    ],
  },
  {
    title: 'Preferências',
    items: [
      { key: 'integrations', label: 'Integrações', description: 'Conectar Chess.com e Lichess', Icon: CloudDownload },
      { key: 'settings', label: 'Configurações', description: 'Aparência, engine, backup e diagnóstico', Icon: Settings2 },
    ],
  },
]

const TRAIN_VIEWS: View[] = ['tactics', 'openings', 'middlegame', 'endgames']
const ANALYZE_VIEWS: View[] = ['analysis', 'catalog', 'reviews']
const STUDY_VIEWS: View[] = ['books', 'library']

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
  const isTrainActive = TRAIN_VIEWS.includes(view)
  const isAnalyzeActive = ANALYZE_VIEWS.includes(view)
  const isStudyActive = STUDY_VIEWS.includes(view)
  const isMoreActive = !isTrainActive && !isAnalyzeActive && !isStudyActive && view !== 'overview'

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
              <h2>Explorar módulos</h2>
              <button
                type="button"
                className="icon-button"
                aria-label="Fechar menu"
                onClick={() => onToggleMore(false)}
              >
                <X size={18} />
              </button>
            </header>
            <div className="mobile-sheet-sections">
              {SHEET_SECTIONS.map((section) => (
                <div key={section.title} className="mobile-sheet-section">
                  <p className="mobile-sheet-section-title">{section.title}</p>
                  <div className="mobile-sheet-grid">
                    {section.items.map(({ key, label, description, Icon }) => (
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
                </div>
              ))}
            </div>
          </section>
        </div>
      )}

      <nav className="mobile-bottom-nav" aria-label="Navegação inferior mobile">
        <button
          type="button"
          className={view === 'overview' && !moreOpen ? 'mobile-nav-item active' : 'mobile-nav-item'}
          aria-current={view === 'overview' ? 'page' : undefined}
          onClick={() => {
            onToggleMore(false)
            onSelect('overview')
          }}
        >
          <LayoutDashboard size={20} />
          <span>Início</span>
        </button>

        <button
          type="button"
          className={isTrainActive && !moreOpen ? 'mobile-nav-item active' : 'mobile-nav-item'}
          aria-current={isTrainActive ? 'page' : undefined}
          onClick={() => {
            onToggleMore(false)
            onSelect(isTrainActive ? view : 'tactics')
          }}
        >
          <Swords size={20} />
          <span>Treinar</span>
        </button>

        <button
          type="button"
          className={isAnalyzeActive && !moreOpen ? 'mobile-nav-item active' : 'mobile-nav-item'}
          aria-current={isAnalyzeActive ? 'page' : undefined}
          onClick={() => {
            onToggleMore(false)
            onSelect(isAnalyzeActive ? view : 'analysis')
          }}
        >
          <ChartNoAxesCombined size={20} />
          <span>Analisar</span>
        </button>

        <button
          type="button"
          className={isStudyActive && !moreOpen ? 'mobile-nav-item active' : 'mobile-nav-item'}
          aria-current={isStudyActive ? 'page' : undefined}
          onClick={() => {
            onToggleMore(false)
            onSelect(isStudyActive ? view : 'books')
          }}
        >
          <BookMarked size={20} />
          <span>Estudar</span>
        </button>

        <button
          type="button"
          className={moreOpen || isMoreActive ? 'mobile-nav-item active' : 'mobile-nav-item'}
          aria-expanded={moreOpen}
          aria-haspopup="dialog"
          onClick={() => onToggleMore(!moreOpen)}
        >
          <MoreHorizontal size={20} />
          <span>Mais</span>
        </button>
      </nav>
    </>
  )
}
