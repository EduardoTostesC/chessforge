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

  // 1) Verifica todas as telas principais no desktop (responsividade de troca + acessibilidade)
  const navButtons = [
    'Visão geral',
    'Análise de partidas',
    'Revisão e fila',
    'Player Intelligence',
    'Aberturas e repertório',
    'Academia',
    'Treinador adaptativo',
    'Preparação Pro',
    'Banco de partidas',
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

  // 2) Alternância de tema Claro / Escuro + consistência visual
  await page.getByRole('button', { name: 'Claro', exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await page.getByRole('button', { name: 'Escuro', exact: true }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')

  // 3) Verifica uso offline: dispara evento `offline` e confirma continuidade sem erro
  await page.evaluate(() => window.dispatchEvent(new Event('offline')))
  await page.getByRole('button', { name: 'Análise de partidas', exact: true }).click()
  await expect(page.locator('.board')).toBeVisible()

  // 4) Verifica viewport mobile (390x844) sem quebra estrutural
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(page.getByRole('navigation', { name: 'Navegação inferior mobile' })).toBeVisible()
  const mobileOverflow = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  )
  expect(mobileOverflow).toBeLessThanOrEqual(4)

  // 5) Zero erros de console e zero exceções não tratadas
  expect(consoleErrors).toEqual([])
  expect(pageErrors).toEqual([])

  // Registra tempos reais de navegação para auditoria
  const maxNavMs = Math.max(...Object.values(timings))
  expect(maxNavMs).toBeLessThan(2000)
})
