import { invoke, isTauri } from '@tauri-apps/api/core'

export type PlatformOs = 'windows' | 'android' | 'ios' | 'linux' | 'macos' | 'web'

export type PlatformInfo = {
  os: string
  isMobile: boolean
  isAndroid: boolean
  isWindows: boolean
  supportsExternalEngineExe: boolean
  supportsEmbeddedMobileEngine: boolean
  embeddedEngineAvailable: boolean
  embeddedEnginePath: string | null
  backendName: string
}

export type PlatformCapabilities = {
  isNative: boolean
  os: PlatformOs
  isMobile: boolean
  isAndroid: boolean
  isWindows: boolean
  isTouchPrimary: boolean
  supportsExternalEngineExe: boolean
  supportsEmbeddedMobileEngine: boolean
  usesStorageAccessFramework: boolean
  supportsWebShare: boolean
}

function detectOsFromNavigator(): PlatformOs {
  if (typeof navigator === 'undefined') return 'web'
  const ua = navigator.userAgent.toLowerCase()
  if (ua.includes('android')) return 'android'
  if (ua.includes('iphone') || ua.includes('ipad') || ua.includes('ipod')) return 'ios'
  if (ua.includes('windows')) return 'windows'
  if (ua.includes('mac os') || ua.includes('macintosh')) return 'macos'
  if (ua.includes('linux')) return 'linux'
  return 'web'
}

/**
 * Detecta capacidades reais da plataforma sem assumir que toda execução Tauri é desktop Windows.
 */
export function detectPlatformCapabilities(nativeInfo?: PlatformInfo | null): PlatformCapabilities {
  const isNative = isTauri() || Boolean(nativeInfo)
  const detectedOs: PlatformOs = nativeInfo
    ? ((nativeInfo.os as PlatformOs) || detectOsFromNavigator())
    : detectOsFromNavigator()
  const isAndroid = nativeInfo ? nativeInfo.isAndroid : detectedOs === 'android'
  const isMobile = nativeInfo
    ? nativeInfo.isMobile
    : isAndroid || detectedOs === 'ios'
  const isWindows = nativeInfo ? nativeInfo.isWindows : detectedOs === 'windows'
  const isTouchPrimary =
    isMobile ||
    (typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(pointer: coarse)').matches)

  return {
    isNative,
    os: isNative ? detectedOs : 'web',
    isMobile,
    isAndroid,
    isWindows,
    isTouchPrimary,
    supportsExternalEngineExe: nativeInfo ? nativeInfo.supportsExternalEngineExe : isNative && !isMobile,
    supportsEmbeddedMobileEngine: nativeInfo ? nativeInfo.supportsEmbeddedMobileEngine : isNative && isMobile,
    usesStorageAccessFramework: isAndroid,
    supportsWebShare:
      typeof navigator !== 'undefined' && typeof navigator.share === 'function',
  }
}

export const initialPlatformCapabilities = detectPlatformCapabilities()

export async function fetchNativePlatformInfo(): Promise<PlatformInfo | null> {
  if (!isTauri()) return null
  try {
    return await invoke<PlatformInfo>('get_platform_info')
  } catch {
    return null
  }
}

/**
 * Exporta um documento textual (PGN/FEN/relatório) compatível com desktop Windows e Android SAF/Share.
 */
export async function exportTextDocument(
  filename: string,
  content: string,
  mimeType = 'application/x-chess-pgn',
): Promise<'shared' | 'downloaded' | 'copied'> {
  const caps = detectPlatformCapabilities()
  if (caps.isMobile && caps.supportsWebShare && typeof File !== 'undefined') {
    try {
      const file = new File([content], filename, { type: mimeType })
      const nav = navigator as Navigator & {
        canShare?: (data: ShareData) => boolean
      }
      if (!nav.canShare || nav.canShare({ files: [file] })) {
        await navigator.share({ title: filename, files: [file] })
        return 'shared'
      }
      await navigator.share({ title: filename, text: content })
      return 'shared'
    } catch {
      // Usuário cancelou ou WebView não permitiu compartilhamento de arquivo — tenta download/clipboard.
    }
  }

  try {
    const blob = new Blob([content], { type: mimeType })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = filename
    document.body.appendChild(link)
    link.click()
    link.remove()
    window.setTimeout(() => URL.revokeObjectURL(url), 1000)
    return 'downloaded'
  } catch {
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      await navigator.clipboard.writeText(content)
      return 'copied'
    }
    throw new Error('Não foi possível exportar o arquivo neste dispositivo.')
  }
}
