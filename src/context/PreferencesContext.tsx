import { createContext, useContext } from 'react'

export type ExperiencePreferences = {
  /** Desativado por padrão (Modo Simples). Quando ativado, exibe siglas técnicas e detalhes avançados. */
  showAdvancedTechnical: boolean
  /** Ativado por padrão. Controla exibição de sequências, metas semanais e marcos pedagógicos. */
  enableGamification: boolean
  /** Desativado por padrão. Reduz animações e transições para acessibilidade e foco. */
  reduceAnimations: boolean
  /** Ativado por padrão. Controla efeitos sonoros sutis quando aplicáveis. */
  soundEffects: boolean
  /** Desativado por padrão. Permite exibir "Capivarada" em vez de "Erro grave". */
  informalBlunderLabel: boolean
}

export const DEFAULT_EXPERIENCE_PREFERENCES: ExperiencePreferences = {
  showAdvancedTechnical: false,
  enableGamification: true,
  reduceAnimations: false,
  soundEffects: true,
  informalBlunderLabel: false,
}

export const PreferencesContext = createContext<ExperiencePreferences>(DEFAULT_EXPERIENCE_PREFERENCES)

export function useExperiencePreferences(): ExperiencePreferences {
  return useContext(PreferencesContext)
}
