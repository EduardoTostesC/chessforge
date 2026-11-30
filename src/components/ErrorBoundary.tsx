import { Component, type ErrorInfo, type ReactNode } from 'react'

type State = { error: string | null }

export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null }

  static getDerivedStateFromError(error: Error): State {
    return { error: error.message || 'Erro inesperado ao renderizar a interface.' }
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error('ChessForge ErrorBoundary:', error, info.componentStack)
  }

  render() {
    if (this.state.error) {
      const theme = document.documentElement.dataset.theme === 'light' ? 'light' : 'dark'
      return (
        <div className="app" data-theme={theme}>
          <main className="error-fallback">
            <section className="panel">
              <header className="panel-heading">
                <div>
                  <h2>Algo deu errado na interface</h2>
                  <p>Seus dados locais no SQLite continuam preservados.</p>
                </div>
              </header>
              <div className="panel-body settings-body">
                <p className="error" role="alert">{this.state.error}</p>
                <button type="button" className="control accent" onClick={() => window.location.reload()}>
                  Recarregar aplicativo
                </button>
              </div>
            </section>
          </main>
        </div>
      )
    }
    return this.props.children
  }
}
