import { useCallback, useEffect, useState } from 'react'
import { CalendarClock, CheckCircle2, ExternalLink, RefreshCw } from 'lucide-react'
import { EDU_DOMAIN_LABELS, EDU_LEVEL_LABELS, MASTERY_STATUS_LABELS } from '../domain/educationPreview'
import {
  describeError,
  desktop,
  desktopAvailable,
  type EduDomain,
  type EduLessonOverview,
  type EduLevel,
} from '../infrastructure/desktop'

export function EduReviewsPanel({
  onOpenLesson,
}: {
  onOpenLesson: (domain: EduDomain, lessonId: string) => void
}) {
  const [due, setDue] = useState<EduLessonOverview[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const loadDue = useCallback(async () => {
    if (!desktopAvailable) return
    setBusy(true)
    setError('')
    try {
      const items = await desktop.listDueEduReviews()
      setDue(items)
    } catch (err) {
      setError(describeError(err))
    } finally {
      setBusy(false)
    }
  }, [])

  useEffect(() => {
    void loadDue()
  }, [loadDue])

  return (
    <section className="panel" aria-label="Revisões espaçadas FSRS-5 da Academia">
      <header className="panel-heading">
        <div className="panel-title">
          <span className="panel-symbol">
            <CalendarClock size={18} />
          </span>
          <div>
            <h2>Revisões espaçadas FSRS-5 (Lições curriculares)</h2>
            <p>Confirme retenção ao longo do tempo para consolidar o domínio real de cada lição.</p>
          </div>
        </div>
        {desktopAvailable && (
          <button type="button" className="control subtle compact" disabled={busy} onClick={loadDue}>
            <RefreshCw size={14} /> Atualizar fila FSRS-5
          </button>
        )}
      </header>
      <div className="panel-body edu-body-stack">
        {error && (
          <p className="feedback error" role="alert">
            {error}
          </p>
        )}
        {!desktopAvailable ? (
          <p className="muted">
            Na prévia do navegador, inicie atividades em Táticas, Aberturas, Meio-jogo, Finais ou Campeonatos para acompanhar o cálculo de retenção; o agendamento persistente FSRS-5 opera no banco SQLite v12 do aplicativo nativo.
          </p>
        ) : due.length === 0 ? (
          <div className="edu-empty">
            <CheckCircle2 size={18} />
            <div>
              <strong>Nenhuma lição curricular vencida no momento.</strong>
              <p className="muted">
                Assim que você concluir atividades em qualquer domínio, o agendador FSRS-5 trará automaticamente aqui as lições prontas para revisão de retenção.
              </p>
            </div>
          </div>
        ) : (
          <div className="edu-lesson-list">
            {due.map((item) => (
              <button
                key={item.lessonId}
                type="button"
                className="edu-lesson-row"
                onClick={() => onOpenLesson(item.domain as EduDomain, item.lessonId)}
              >
                <div className="edu-lesson-row-main">
                  <strong>{item.title}</strong>
                  <small className="muted">
                    {EDU_DOMAIN_LABELS[(item.domain as EduDomain) || 'tactics'] ?? item.domain} ·{' '}
                    {EDU_LEVEL_LABELS[(item.level as EduLevel) || 'basic'] ?? item.level} ·{' '}
                    {MASTERY_STATUS_LABELS[item.masteryStatus] ?? item.masteryStatus} ({item.masteryScore}%)
                  </small>
                </div>
                <span className="control accent compact">
                  Revisar agora <ExternalLink size={13} />
                </span>
              </button>
            ))}
          </div>
        )}
      </div>
    </section>
  )
}
