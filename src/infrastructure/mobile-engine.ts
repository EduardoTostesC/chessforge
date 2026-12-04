import type { EngineOptions } from './desktop'

export type MobileEngineProfileName = 'Econômico' | 'Equilibrado' | 'Profundo'

/**
 * Perfis dedicados de análise para Android/Mobile com limites seguros de CPU, hash e tempo,
 * protegendo bateria, memória do WebView e aquecimento térmico.
 */
export const mobileEngineProfiles: Record<MobileEngineProfileName, EngineOptions> = {
  'Econômico': { depth: 10, timeMs: 1200, multiPv: 1, threads: 1, hashMb: 16 },
  'Equilibrado': { depth: 14, timeMs: 3000, multiPv: 2, threads: 1, hashMb: 32 },
  'Profundo': { depth: 18, timeMs: 6500, multiPv: 2, threads: 2, hashMb: 48 },
}

export type ThermalPowerState = {
  throttled: boolean
  reason: string | null
  batteryLevelPct: number | null
  charging: boolean | null
  sustainedComputeSec: number
}

const SUSTAINED_HEAT_WINDOW_MS = 180_000 // Janela rolante de 3 minutos
const SUSTAINED_HEAT_THRESHOLD_MS = 60_000 // > 60 s de busca ativa em 3 min reduz carga

type BatteryManagerLike = {
  level: number
  charging: boolean
}

/**
 * Controlador de carga térmica, bateria e ciclo de vida para análise mobile.
 * Reduz automaticamente profundidade/threads/tempo em bateria baixa (< 20% fora da tomada)
 * ou uso intenso contínuo, além de coordenar pausa em segundo plano (`visibilitychange`).
 */
export class MobileThermalController {
  private computeSpans: { endMs: number; durationMs: number }[] = []
  private activeStartMs: number | null = null

  markSearchStarted() {
    this.activeStartMs = Date.now()
  }

  markSearchFinished() {
    if (this.activeStartMs == null) return
    const now = Date.now()
    const duration = Math.max(0, now - this.activeStartMs)
    this.activeStartMs = null
    this.computeSpans.push({ endMs: now, durationMs: duration })
    this.prune(now)
  }

  private prune(now: number) {
    const cutoff = now - SUSTAINED_HEAT_WINDOW_MS
    this.computeSpans = this.computeSpans.filter((s) => s.endMs >= cutoff)
  }

  async evaluateState(): Promise<ThermalPowerState> {
    const now = Date.now()
    this.prune(now)
    let totalMs = this.computeSpans.reduce((acc, s) => acc + s.durationMs, 0)
    if (this.activeStartMs != null) {
      totalMs += Math.max(0, now - this.activeStartMs)
    }

    let batteryLevelPct: number | null = null
    let charging: boolean | null = null
    try {
      const nav = navigator as Navigator & {
        getBattery?: () => Promise<BatteryManagerLike>
      }
      if (typeof nav.getBattery === 'function') {
        const bat = await nav.getBattery()
        batteryLevelPct = Math.round(bat.level * 100)
        charging = bat.charging
      }
    } catch {
      // API de bateria não exposta pela WebView — segue apenas com janela térmica.
    }

    if (batteryLevelPct != null && batteryLevelPct <= 20 && charging === false) {
      return {
        throttled: true,
        reason: `Bateria em ${batteryLevelPct}% fora do carregador — carga reduzida automaticamente.`,
        batteryLevelPct,
        charging,
        sustainedComputeSec: Math.round(totalMs / 1000),
      }
    }

    if (totalMs >= SUSTAINED_HEAT_THRESHOLD_MS) {
      return {
        throttled: true,
        reason: 'Uso contínuo elevado detectado — limites reduzidos para conter aquecimento.',
        batteryLevelPct,
        charging,
        sustainedComputeSec: Math.round(totalMs / 1000),
      }
    }

    return {
      throttled: false,
      reason: null,
      batteryLevelPct,
      charging,
      sustainedComputeSec: Math.round(totalMs / 1000),
    }
  }

  applyThermalBudget(options: EngineOptions, state: ThermalPowerState): EngineOptions {
    if (!state.throttled) return options
    return {
      depth: Math.max(8, options.depth - 3),
      timeMs: Math.max(800, Math.round(options.timeMs * 0.6)),
      multiPv: Math.min(options.multiPv, 2),
      threads: 1,
      hashMb: Math.min(options.hashMb, 24),
    }
  }
}

export const mobileThermalController = new MobileThermalController()

/**
 * Registra pausa automática da análise quando o aplicativo entra em segundo plano
 * (`visibilitychange` / `pagehide`) no Android e Desktop.
 */
export function registerBackgroundPause(onPause: () => void): () => void {
  if (typeof document === 'undefined' || typeof window === 'undefined') {
    return () => {}
  }
  const handleVisibility = () => {
    if (document.visibilityState === 'hidden') {
      onPause()
    }
  }
  const handlePageHide = () => {
    onPause()
  }
  document.addEventListener('visibilitychange', handleVisibility)
  window.addEventListener('pagehide', handlePageHide)
  return () => {
    document.removeEventListener('visibilitychange', handleVisibility)
    window.removeEventListener('pagehide', handlePageHide)
  }
}
