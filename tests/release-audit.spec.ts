import { expect, test } from '@playwright/test'

test('Auditoria 1.0.0-rc.1: acessibilidade, consistência visual (escuro/claro), responsividade, offline e zero erros em todas as telas', async ({ page }) => {
  const consoleErrors: string[] = []
  const pageErrors: string[] = []
  page.on('console', (msg) => {
    if (msg.type() === 'error') consoleErrors.push(msg.text())
  })
  page.on('pageerror', (err) => {
    pageErrors.push(String(err))
  })

  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/')

  // 1) Verifica todos os 13 módulos obrigatórios no desktop (responsividade de troca + acessibilidade)
  const navButtons = [
    'Visão geral',
    'Táticas',
    'Aberturas',
    'Meio-jogo',
    'Finais',
    'Livros',
    'Biblioteca',
    'Campeonatos',
    'Análise',
    'Minhas partidas',
    'Treinador pessoal',
    'Revisões',
    'Integrações',
    'Configurações',
  ]

  const timings: Record<string, number> = {}
  for (const label of navButtons) {
    const t0 = Date.now()
    await page.getByRole('button', { name: label, exact: true }).click()
    await expect(page.locator('main')).toBeVisible()
    timings[label] = Date.now() - t0

    // Verifica acessibilidade básica: nenhum botão visível sem nome acessível
    const unnamedButtons = await page.evaluate(() => {
      const btns = Array.from(document.querySelectorAll('button'))
      return btns.filter((b) => {
        const style = window.getComputedStyle(b)
        if (style.display === 'none' || style.visibility === 'hidden') return false
        const rect = b.getBoundingClientRect()
        if (rect.width === 0 || rect.height === 0) return false
        const name =
          (b.getAttribute('aria-label') || b.getAttribute('title') || b.textContent || '').trim()
        return name.length === 0
      }).length
    })
    expect(unnamedButtons, `Botões sem nome acessível em ${label}`).toBe(0)

    // Verifica ausência de overflow horizontal no desktop 1440px
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    )
    expect(overflow, `Overflow horizontal em ${label}`).toBeLessThanOrEqual(4)
  }

  // 2) Alternância de tema Claro / Escuro + categorias em Configurações
  await page.getByRole('button', { name: 'Claro', exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await page.getByRole('button', { name: 'Escuro', exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('tab', { name: /Análise e Stockfish/ }).click()
  await expect(page.getByRole('heading', { name: 'Stockfish 19' })).toBeVisible()
  await page.getByRole('tab', { name: /Treinamento e linguagem/ }).click()
  await expect(page.getByText(/Terminologia e classificação/)).toBeVisible()
  await page.getByRole('tab', { name: /Sobre e diagnóstico/ }).click()
  await expect(page.getByRole('button', { name: /Exportar diagnóstico técnico/ })).toBeVisible()

  // 3) Verifica uso offline + Modo de concentração na Análise
  await page.evaluate(() => window.dispatchEvent(new Event('offline')))
  await page.getByRole('button', { name: 'Análise', exact: true }).click()
  await expect(page.locator('.board')).toBeVisible()
  await page.getByRole('button', { name: 'Modo de concentração' }).click()
  await expect(page.locator('.app')).toHaveClass(/focus-mode/)
  await page.getByRole('button', { name: 'Sair do modo de concentração' }).click()

  // 4) Verifica matriz de resoluções Windows (1280×720, 1366×768, 1920×1080) e Android (360×800, 390×844, 412×915, 844×390)
  for (const vp of [
    { width: 1280, height: 720 },
    { width: 1366, height: 768 },
    { width: 1920, height: 1080 },
    { width: 360, height: 800 },
    { width: 390, height: 844 },
    { width: 412, height: 915 },
    { width: 844, height: 390 },
  ]) {
    await page.setViewportSize(vp)
    const vpOverflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    )
    expect(vpOverflow, `Overflow horizontal em ${vp.width}×${vp.height}`).toBeLessThanOrEqual(4)
  }

  // Confirma navegação inferior mobile categorizada no smartphone
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(page.getByRole('navigation', { name: 'Navegação inferior mobile' })).toBeVisible()

  // 5) Zero erros de console e zero exceções não tratadas
  expect(consoleErrors).toEqual([])
  expect(pageErrors).toEqual([])

  // Registra tempos reais de navegação para auditoria
  const maxNavMs = Math.max(...Object.values(timings))
  expect(maxNavMs).toBeLessThan(2000)
})
