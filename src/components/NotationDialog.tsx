import { useEffect, useRef, useState, type ChangeEvent, type FormEvent } from 'react'
import { Check, Clipboard, Download, FileUp, X } from 'lucide-react'
import { MAX_PGN_BYTES, type Format, type Study } from '../domain/chess'
import { describeError } from '../infrastructure/desktop'

function exportFilename(study: Study, format: Format): string {
  if (format === 'fen') return 'chessforge-posicao.fen'
  const slug = (text: string) => text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '')
    .slice(0, 28)
  const white = slug(study.white)
  const black = slug(study.black)
  if (white && black) return `${white}-vs-${black}.pgn`
  return 'chessforge-partida.pgn'
}

export function NotationDialog({ onClose, onImport, study, fen }: {
  onClose: () => void
  onImport: (value: string, format: Format) => void
  study: Study
  fen: string
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const copyTimer = useRef<number | null>(null)
  const [format, setFormat] = useState<Format>('pgn')
  const [value, setValue] = useState('')
  const [error, setError] = useState('')
  const [copied, setCopied] = useState(false)
  const [reading, setReading] = useState(false)

  useEffect(() => {
    const element = dialog.current
    element?.showModal()
    return () => {
      if (copyTimer.current !== null) window.clearTimeout(copyTimer.current)
      element?.close()
    }
  }, [])

  async function readFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.currentTarget.files?.[0]
    event.currentTarget.value = ''
    if (!file) return
    if (file.size > MAX_PGN_BYTES) {
      setError('Selecione um arquivo com até 256 KiB.')
      return
    }
    setReading(true)
    setError('')
    try {
      const buffer = await file.arrayBuffer()
      let content: string
      try {
        content = new TextDecoder('utf-8', { fatal: true }).decode(buffer)
      } catch {
        throw new Error('O arquivo não está em UTF-8 válido. Salve o arquivo em UTF-8 antes de importar.')
      }
      setValue(content)
      setFormat(file.name.toLowerCase().endsWith('.fen') ? 'fen' : 'pgn')
    } catch (error) {
      setError(describeError(error))
    } finally {
      setReading(false)
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    try {
      onImport(value, format)
      onClose()
    } catch (error) {
      setError(describeError(error))
    }
  }

  async function copyCurrent() {
    const content = format === 'pgn' ? study.pgn : fen
    try {
      await navigator.clipboard.writeText(content)
      setCopied(true)
      if (copyTimer.current !== null) window.clearTimeout(copyTimer.current)
      copyTimer.current = window.setTimeout(() => {
        setCopied(false)
        copyTimer.current = null
      }, 1800)
    } catch {
      setError(`Não foi possível copiar o ${format.toUpperCase()}. Use a exportação em arquivo.`)
    }
  }

  function download() {
    const content = format === 'pgn' ? study.pgn : fen
    const url = URL.createObjectURL(new Blob([content + '\n'], { type: 'text/plain;charset=utf-8' }))
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = exportFilename(study, format)
    anchor.click()
    window.setTimeout(() => URL.revokeObjectURL(url), 10_000)
  }

  return (
    <dialog ref={dialog} className="notation-dialog" onCancel={onClose}>
      <form onSubmit={submit}>
        <header className="panel-heading">
          <div><h2>Arquivos de xadrez</h2><p>Importe uma partida PGN ou uma posição FEN.</p></div>
          <button type="button" className="icon-button" aria-label="Fechar" onClick={onClose}><X size={18} /></button>
        </header>
        <div className="notation-body">
          <div className="row between">
            <div className="segmented" aria-label="Formato">
              {(['pgn', 'fen'] as const).map((option) => (
                <button
                  key={option}
                  type="button"
                  aria-pressed={format === option}
                  onClick={() => { setFormat(option); setError(''); setCopied(false) }}
                >
                  {option.toUpperCase()}
                </button>
              ))}
            </div>
            <label className="control">
              <FileUp size={16} /> Abrir arquivo
              <input type="file" accept=".pgn,.fen,.txt" className="visually-hidden" onChange={readFile} disabled={reading} />
            </label>
          </div>
          <textarea
            aria-label={`Texto ${format.toUpperCase()}`}
            value={value}
            placeholder={format === 'pgn' ? '1. e4 e5 2. Nf3 *' : 'Cole a posição no formato FEN'}
            spellCheck={false}
            onChange={(event) => { setValue(event.target.value); setError('') }}
          />
          <p className="muted">A importação substitui a partida aberta na mesa.</p>
          {error && <p className="error" role="alert">{error}</p>}
        </div>
        <footer className="dialog-actions">
          <div className="row wrap">
            <button type="button" className="control" onClick={download}>
              <Download size={15} /> Exportar {format.toUpperCase()} atual
            </button>
            <button type="button" className="control subtle" onClick={copyCurrent}>
              {copied ? <Check size={15} /> : <Clipboard size={15} />}
              {copied ? `${format.toUpperCase()} copiado` : `Copiar ${format.toUpperCase()}`}
            </button>
          </div>
          <button type="submit" className="control accent" disabled={!value.trim() || reading}>
            Importar {format.toUpperCase()}
          </button>
        </footer>
      </form>
    </dialog>
  )
}
