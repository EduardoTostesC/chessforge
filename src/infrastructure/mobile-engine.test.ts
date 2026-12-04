import { describe, expect, it } from 'vitest'
import { MobileThermalController, mobileEngineProfiles } from './mobile-engine'
import { detectPlatformCapabilities } from './platform'

describe('platform capabilities & mobile engine controller', () => {
  it('distingue execução Android de desktop Windows sem assumir toda sessão Tauri como desktop', () => {
    const androidCaps = detectPlatformCapabilities({
      os: 'android',
      isMobile: true,
      isAndroid: true,
      isWindows: false,
      supportsExternalEngineExe: false,
      supportsEmbeddedMobileEngine: true,
      embeddedEngineAvailable: false,
      embeddedEnginePath: null,
      backendName: 'android-native-lib-uci',
    })
    expect(androidCaps.isAndroid).toBe(true)
    expect(androidCaps.isMobile).toBe(true)
    expect(androidCaps.supportsExternalEngineExe).toBe(false)
    expect(androidCaps.supportsEmbeddedMobileEngine).toBe(true)
    expect(androidCaps.usesStorageAccessFramework).toBe(true)

    const winCaps = detectPlatformCapabilities({
      os: 'windows',
      isMobile: false,
      isAndroid: false,
      isWindows: true,
      supportsExternalEngineExe: true,
      supportsEmbeddedMobileEngine: false,
      embeddedEngineAvailable: false,
      embeddedEnginePath: null,
      backendName: 'windows-process-uci',
    })
    expect(winCaps.isWindows).toBe(true)
    expect(winCaps.isMobile).toBe(false)
    expect(winCaps.usesStorageAccessFramework).toBe(false)
  })

  it('aplica limites móveis nos perfis Econômico/Equilibrado/Profundo e reduz carga sob throttle térmico', () => {
    const ctrl = new MobileThermalController()
    const deep = mobileEngineProfiles['Profundo']
    expect(deep.hashMb).toBeLessThanOrEqual(48)
    expect(deep.threads).toBeLessThanOrEqual(2)

    const throttled = ctrl.applyThermalBudget(deep, {
      throttled: true,
      reason: 'Aquecimento detectado',
      batteryLevelPct: 18,
      charging: false,
      sustainedComputeSec: 70,
    })
    expect(throttled.depth).toBeLessThan(deep.depth)
    expect(throttled.threads).toBe(1)
    expect(throttled.timeMs).toBeLessThan(deep.timeMs)
    expect(throttled.hashMb).toBeLessThanOrEqual(24)
  })
})
