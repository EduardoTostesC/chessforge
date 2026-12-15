/**
 * Camada centralizada de terminologia do ChessForge (Modo Simples vs. Modo Avançado).
 *
 * Princípio:
 * - Modo Simples (padrão): português brasileiro natural e acessível ao jogador de xadrez.
 *   Preserva 100% dos termos legítimos do xadrez (oposição, zugzwang, cravada, profilaxia,
 *   transposição, variante, estrutura de peões) e informações essenciais (avaliação, precisão,
 *   classificação de lances, diferença antes/depois, relógios, erros críticos).
 *   Oculta siglas estatísticas, nomes de algoritmos internos e jargão de infraestrutura.
 * - Modo Avançado (opcional em Configurações → Aparência e experiência): libera siglas e
 *   indicadores técnicos (RD, FSRS-5, CPL, ACPL, WDL, MultiPV, NNUE, NPS, DTZ, FTS5, UCI).
 */

export type TacticalRatingPresentation = {
  label: string
  valueText: string
  subtitle: string
  technicalDetail: string | null
  isProvisional: boolean
}

/**
 * Formata o rating tático do jogador respeitando o Modo Simples vs. Avançado.
 * No Modo Simples, jamais expõe "RD ±220"; explica em linguagem natural se o nível ainda está
 * sendo estimado com base na incerteza estatística interna.
 */
export function formatTacticalRating(
  rating: number | null | undefined,
  rd: number | null | undefined,
  attempts: number | null | undefined,
  showAdvancedTechnical: boolean,
): TacticalRatingPresentation {
  if (rating == null || Number.isNaN(rating)) {
    return {
      label: 'Rating de táticas',
      valueText: '—',
      subtitle: 'Resolva seus primeiros exercícios para estimar seu nível.',
      technicalDetail: null,
      isProvisional: true,
    }
  }
  const roundedRating = Math.round(rating)
  const effectiveRd = rd ?? 220
  const effectiveAttempts = attempts ?? 0
  const isProvisional = effectiveRd >= 140 || effectiveAttempts < 12

  const naturalSubtitle = isProvisional
    ? 'Seu nível ainda está sendo estimado'
    : 'Estimativa consolidada pelos seus exercícios'

  const technicalDetail = showAdvancedTechnical
    ? `RD ±${Math.round(effectiveRd)} · ${effectiveAttempts} ${effectiveAttempts === 1 ? 'amostra' : 'amostras'}`
    : null

  return {
    label: 'Rating de táticas',
    valueText: String(roundedRating),
    subtitle: showAdvancedTechnical && technicalDetail ? `${naturalSubtitle} (${technicalDetail})` : naturalSubtitle,
    technicalDetail,
    isProvisional,
  }
}

/**
 * Formata rótulo de revisões espaçadas (sem expor "FSRS-5" no Modo Simples).
 */
export function formatSpacedReviewsLabel(count: number, showAdvancedTechnical: boolean): string {
  const base = count === 1 ? '1 revisão pendente' : `${count} revisões pendentes`
  return showAdvancedTechnical ? `${base} (FSRS-5)` : base
}

/**
 * Formata o cabeçalho de perda média por lance (substitui "ACPL" isolado no Modo Simples).
 */
export function formatAverageMoveLossLabel(showAdvancedTechnical: boolean): string {
  return showAdvancedTechnical ? 'Perda média por lance (ACPL)' : 'Perda média por lance'
}

/**
 * Formata perda em centipeões de um lance (evita "CPL" isolado no Modo Simples).
 */
export function formatCentipawnLoss(cpl: number | null | undefined, showAdvancedTechnical: boolean): string {
  if (cpl == null || Number.isNaN(cpl)) return '—'
  const rounded = Math.round(cpl)
  if (showAdvancedTechnical) {
    return `${rounded} CPL`
  }
  if (rounded === 0) return 'Sem perda de avaliação'
  const pawns = (rounded / 100).toFixed(2).replace('.', ',')
  return `−${pawns} peões`
}

/**
 * Formata o rótulo da perda estimada de chance de vitória (evita "ΔW" isolado no Modo Simples).
 */
export function formatWinChanceDrop(winPctLoss: number | null | undefined, showAdvancedTechnical: boolean): string {
  if (winPctLoss == null || Number.isNaN(winPctLoss)) return '—'
  const formatted = winPctLoss.toFixed(1).replace('.', ',')
  return showAdvancedTechnical
    ? `Perda estimada de chance de vitória (ΔW): ${formatted} p.p.`
    : `Perda estimada de chance de vitória: ${formatted} p.p.`
}

/**
 * Formata o título de contagem de linhas alternativas (evita "MultiPV" isolado no Modo Simples).
 */
export function formatAlternativeLinesLabel(count: number, showAdvancedTechnical: boolean): string {
  const base = count === 1 ? '1 linha alternativa' : `${count} linhas alternativas`
  return showAdvancedTechnical ? `${base} (MultiPV ${count})` : base
}

/**
 * Formata rótulo do nível de experiência no onboarding e no perfil.
 */
export function formatExperienceLevel(level: string): string {
  switch (level) {
    case 'never_played':
      return 'Nunca joguei'
    case 'rules_only':
      return 'Conheço as regras básicas'
    case 'beginner':
      return 'Iniciante'
    case 'intermediate':
      return 'Intermediário'
    case 'advanced':
      return 'Avançado'
    case 'competitive':
      return 'Jogador competitivo'
    default:
      return 'Em descoberta'
  }
}

/**
 * Formata o nome de plataforma de xadrez de maneira amigável e consistente.
 */
export function formatPlatformDisplay(platform: string): string {
  switch (platform.toLowerCase()) {
    case 'chesscom':
    case 'chess.com':
      return 'Chess.com'
    case 'lichess':
      return 'Lichess'
    case 'fide':
      return 'FIDE'
    case 'cbx':
      return 'CBX'
    case 'club':
      return 'Federação / Clube'
    case 'chessforge_tactics':
      return 'Táticas do ChessForge'
    default:
      return 'Outra plataforma'
  }
}

/**
 * Formata modalidade de ritmo em português natural.
 */
export function formatModalityDisplay(modality: string): string {
  switch (modality.toLowerCase()) {
    case 'bullet':
      return 'Bullet'
    case 'blitz':
      return 'Blitz'
    case 'rapid':
      return 'Rápidas'
    case 'classical':
      return 'Pensadas'
    case 'correspondence':
      return 'Correspondência'
    case 'daily':
      return 'Diárias'
    case 'tactics':
      return 'Táticas'
    case 'all':
      return 'Todas as modalidades'
    default:
      return modality || 'Geral'
  }
}

/**
 * Formata objetivo principal selecionado no onboarding.
 */
export function formatPrimaryGoal(goal: string, customText?: string): string {
  switch (goal) {
    case 'improve_all':
      return 'Melhorar em todos os aspectos'
    case 'learn_from_scratch':
      return 'Aprender a jogar do zero'
    case 'increase_rating':
      return 'Aumentar meu rating'
    case 'improve_tactics':
      return 'Melhorar minhas táticas'
    case 'build_openings':
      return 'Desenvolver meu repertório de aberturas'
    case 'improve_middlegame':
      return 'Aprimorar meu meio-jogo'
    case 'improve_endgames':
      return 'Melhorar meus finais'
    case 'analyze_games':
      return 'Aprender a analisar minhas partidas'
    case 'prepare_tournaments':
      return 'Preparar-me para campeonatos'
    case 'become_competitive':
      return 'Tornar-me um jogador competitivo'
    case 'play_for_fun':
      return 'Jogar por diversão'
    case 'custom':
      return customText?.trim() || 'Objetivo personalizado'
    default:
      return 'Evoluir no xadrez'
  }
}

/**
 * Lista de termos técnicos internos que NÃO devem aparecer nas telas principais
 * quando o Modo Simples (padrão) está ativo. Utilizada por testes automatizados de regressão.
 */
export const SIMPLE_MODE_FORBIDDEN_JARGON = [
  /\bRD\s*[±+-]?\s*\d+/i,
  /\bFSRS-?5\b/i,
  /\bACPL\b/,
  /\bMultiPV\b/i,
  /\bNNUE\b/,
  /\bFTS5\b/,
  /\bPipeline Editorial\b/i,
  /\bTactical Academy\b/i,
  /\bAdaptive Coach\b/i,
  /\bPlayer Intelligence\b/i,
] as const

export const CHESS_GLOSSARY: Array<{ term: string; simpleMeaning: string; technicalNote?: string }> = [
  {
    term: 'Avaliação da posição',
    simpleMeaning: 'Estimativa de quem está melhor, medida em peões equivalentes (+ favorece as Brancas, − favorece as Pretas).',
    technicalNote: 'Calculada em centipeões (100 cp = 1 peão) ou lances até o xeque-mate.',
  },
  {
    term: 'Precisão da partida',
    simpleMeaning: 'Indica quão próximas da melhor decisão disponível foram suas jogadas ao longo da partida.',
    technicalNote: 'Derivada internamente pelo ChessForge a partir da perda estimada de chance de vitória por lance.',
  },
  {
    term: 'Revisão espaçada',
    simpleMeaning: 'Agenda automaticamente os exercícios e aberturas para você revisar pouco antes de esquecê-los.',
    technicalNote: 'Implementada localmente com o algoritmo FSRS-5.',
  },
  {
    term: 'Rating de táticas',
    simpleMeaning: 'Mede a dificuldade ideal dos problemas táticos para o seu nível atual — separado do seu rating de partidas.',
    technicalNote: 'Calculado com atualização adaptativa e desvio de incerteza (RD).',
  },
  {
    term: 'Oposição e Zugzwang',
    simpleMeaning: 'Conceitos essenciais de finais: controlar casas-chave com o rei e forçar o adversário a piorar a própria posição.',
  },
  {
    term: 'Profilaxia',
    simpleMeaning: 'Antecipar o plano do adversário e neutralizar sua ideia antes que ela aconteça.',
  },
]
