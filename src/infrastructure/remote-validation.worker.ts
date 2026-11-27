import { catalogGame } from '../domain/catalog'
import type { ValidationRequest, ValidationReply } from './sync'

self.onmessage = (event: MessageEvent<ValidationRequest>) => {
  const { run, batch, pgns } = event.data
  const rows = pgns.map((pgn) => {
    try {
      return catalogGame(pgn)
    } catch {
      return null
    }
  })
  postMessage({ run, batch, rows } satisfies ValidationReply)
}
