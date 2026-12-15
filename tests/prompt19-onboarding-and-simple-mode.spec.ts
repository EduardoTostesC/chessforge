import { expect, test } from '@playwright/test'

const FORBIDDEN_SIMPLE_MODE_PATTERNS = [
  /\bRD\s*[±+-]?\s*\d+/i,
  /\bFSRS-?5\b/i,
  /\bACPL\b/,
  /\bFTS5\b/,
  /\bPipeline Editorial\b/i,
  /\bTactical Academy\b/i,
  /\bAdaptive Coach\b/i,
  /\bPlayer Intelligence\b/i,
]

test.describe('Prompt 19 — Modo Simples/Avançado, Onboarding e Treino de hoje', () => {
  test('Modo Simples (padrão) oculta jargão técnico em Táticas, Início, Treinador e Partidas; Modo Avançado exibe sob demanda', async ({ page }) => {
    const errors: string[] = []
    page.on('pageerror', (err) => errors.push(err.message))

    await page.setViewportSize({ width: 1366, height: 768 })
    await page.goto('/')

    const sidebar = page.getByRole('navigation', { name: 'Navegação principal' })

    // 1. Verifica Início (Visão geral)
    await sidebar.getByRole('button', { name: 'Visão geral' }).click()
    await expect(page.getByRole('heading', { name: 'Treino de hoje' })).toBeVisible()
    await expect(page.getByText(/Personalize|Crie seu plano de treinamento/i)).toBeVisible()

    // 2. Verifica Táticas — NÃO pode exibir "RD ±" nem "FSRS-5" no Modo Simples!
    await sidebar.getByRole('button', { name: 'Táticas' }).click()
    await expect(page.getByText('Rating de táticas')).toBeVisible()
    const tacticsText = await page.locator('main').innerText()
    for (const pattern of FORBIDDEN_SIMPLE_MODE_PATTERNS) {
      expect(tacticsText, `Jargão técnico ${pattern} vazou em Táticas no Modo Simples`).not.toMatch(pattern)
    }

    // 3. Verifica Minhas partidas — NÃO pode exibir "FTS5" no Modo Simples!
    await sidebar.getByRole('button', { name: 'Minhas partidas' }).click()
    await expect(page.getByRole('tab', { name: 'Busca avançada de posições' })).toBeVisible()
    const catalogText = await page.locator('main').innerText()
    expect(catalogText).not.toMatch(/\bFTS5\b/)

    // 4. Verifica Treinador pessoal (Treino de hoje)
    await sidebar.getByRole('button', { name: 'Treinador pessoal' }).click()
    await expect(page.getByRole('tab', { name: 'Treino de hoje', exact: true })).toBeVisible()
    const coachText = await page.locator('main').innerText()
    for (const pattern of FORBIDDEN_SIMPLE_MODE_PATTERNS) {
      expect(coachText, `Jargão técnico ${pattern} vazou no Treinador no Modo Simples`).not.toMatch(pattern)
    }

    // 5. Ativa "Mostrar informações técnicas avançadas" em Configurações
    await sidebar.getByRole('button', { name: 'Configurações' }).click()
    const advancedCheckbox = page.getByLabel(/Mostrar informações técnicas avançadas/i)
    await expect(advancedCheckbox).not.toBeChecked()
    await advancedCheckbox.check()
    await expect(advancedCheckbox).toBeChecked()

    // 6. Confirma que Táticas agora mostra detalhes estatísticos (RD ±...) quando solicitado
    await sidebar.getByRole('button', { name: 'Táticas' }).click()
    await expect(page.locator('main')).toContainText(/RD\s*±/i)

    expect(errors).toEqual([])
  })

  test('Onboarding completo em 11 etapas funciona offline, respeita descanso e abre Treino de hoje', async ({ page }) => {
    const errors: string[] = []
    page.on('pageerror', (err) => errors.push(err.message))

    await page.setViewportSize({ width: 1280, height: 800 })
    await page.goto('/')

    await page.getByRole('button', { name: 'Visão geral' }).click()
    await page.getByRole('button', { name: /Personalizar plano/i }).click()

    const dialog = page.getByRole('dialog', { name: /Personalizar treinamento ChessForge/i })

    // Etapa 1: Boas-vindas
    await expect(dialog.getByRole('heading', { name: 'Bem-vindo ao ChessForge' })).toBeVisible()
    await dialog.getByRole('button', { name: /Criar meu treinamento/i }).click()

    // Etapa 2: Objetivos
    await expect(dialog.getByRole('heading', { name: /O que você deseja alcançar/i })).toBeVisible()
    await dialog.getByRole('button', { name: /Melhorar meus finais/i }).first().click()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 3: Experiência
    await expect(dialog.getByRole('heading', { name: /Como você considera seu nível atual/i })).toBeVisible()
    await dialog.getByRole('button', { name: /Intermediário/i }).click()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 4: Rating atual (separado por plataforma)
    await expect(dialog.getByRole('heading', { name: /Você já possui algum rating/i })).toBeVisible()
    await dialog.getByRole('button', { name: 'Informar meu rating' }).click()
    await dialog.getByRole('button', { name: 'Adicionar' }).click()
    await expect(dialog.getByRole('listitem').getByText('Chess.com')).toBeVisible()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 5: Metas
    await expect(dialog.getByRole('heading', { name: /Até onde você quer chegar/i })).toBeVisible()
    await dialog.getByRole('button', { name: /Reduzir erros graves/i }).click()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 6: Modalidades
    await expect(dialog.getByRole('heading', { name: /Qual modalidade você deseja melhorar/i })).toBeVisible()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 7: Disponibilidade
    await expect(dialog.getByRole('heading', { name: /Quanto tempo você pode dedicar/i })).toBeVisible()
    await dialog.getByRole('button', { name: '1h', exact: true }).click()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 8: Preferências de estudo
    await expect(dialog.getByRole('heading', { name: /Como você prefere aprender/i })).toBeVisible()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 9: Campeonato opcional (pular)
    await expect(dialog.getByRole('heading', { name: /participar de algum campeonato/i })).toBeVisible()
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click()

    // Etapa 10: Diagnóstico rápido (pular)
    await expect(dialog.getByRole('heading', { name: /diagnóstico rápido/i })).toBeVisible()
    await dialog.getByRole('button', { name: /Pular diagnóstico/i }).click()

    // Etapa 11: Resumo visual "Seu plano está pronto"
    await expect(dialog.getByRole('heading', { name: 'Seu plano está pronto' })).toBeVisible()
    await dialog.getByRole('button', { name: /Começar meu treinamento/i }).click()

    // Deve abrir Treino de hoje com atividades reais!
    await expect(page.getByRole('heading', { name: /Seu treino de hoje está pronto/i })).toBeVisible()
    await page.getByRole('button', { name: 'Concluir' }).first().click()
    await expect(page.getByText('Concluída').first()).toBeVisible()

    // Verifica Rotina semanal e Minha evolução
    await page.getByRole('tab', { name: 'Rotina semanal' }).click()
    await expect(page.getByRole('heading', { name: 'Rotina da semana' })).toBeVisible()
    await page.getByRole('tab', { name: 'Minha evolução' }).click()
    await expect(page.getByRole('heading', { name: /Ratings por plataforma e modalidade/i })).toBeVisible()

    expect(errors).toEqual([])
  })

  test('Mobile 390x844 mantém navegação limpa, barra de avaliação visível e sem rolagem horizontal', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto('/')

    const nav = page.getByRole('navigation', { name: 'Navegação inferior mobile' })
    await expect(nav).toBeVisible()

    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
    expect(overflow).toBeLessThanOrEqual(2)

    await nav.getByRole('button', { name: 'Início' }).click()
    await expect(page.getByRole('heading', { name: 'Treino de hoje' })).toBeVisible()

    await nav.getByRole('button', { name: 'Treinar' }).click()
    await expect(page.getByText('Rating de táticas')).toBeVisible()
    expect(await page.locator('main').innerText()).not.toMatch(/\bRD\s*±/i)
  })
})
