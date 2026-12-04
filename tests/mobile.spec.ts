import { expect, test } from '@playwright/test'

test('Interface mobile (retrato/paisagem): navegação inferior, tap-to-move, arraste Pointer Events, cancelamento de gesto, promoção tátil, inversão e botão Voltar', async ({ page }) => {
  // Viewport smartphone retrato (390x844 — padrão Android/mobile moderno)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/')

  // 1) Navegação inferior visível com 5 abas e barra de avaliação horizontal no retrato (largura > altura)
  const bottomNav = page.getByRole('navigation', { name: 'Navegação inferior mobile' })
  await expect(bottomNav).toBeVisible()
  const portraitEvalBox = (await page.locator('.eval-bar').boundingBox())!
  expect(portraitEvalBox.width).toBeGreaterThan(portraitEvalBox.height)

  // 2) Tap-to-move (e2 -> e4)
  await page.locator('[data-square="e2"]').click()
  await page.locator('[data-square="e4"]').click()
  await expect(page.locator('[data-square="e4"] .piece')).toBeVisible()

  // 3) Arraste com Pointer Events (e7 -> e5)
  const e7 = page.locator('[data-square="e7"]')
  const e5 = page.locator('[data-square="e5"]')
  const b7 = (await e7.boundingBox())!
  const b5 = (await e5.boundingBox())!
  await page.mouse.move(b7.x + b7.width / 2, b7.y + b7.height / 2)
  await page.mouse.down()
  await page.mouse.move(b5.x + b5.width / 2, b5.y + b5.height / 2, { steps: 6 })
  await page.mouse.up()
  await expect(page.locator('[data-square="e5"] .piece')).toBeVisible()

  // 4) Cancelamento de gesto (pointercancel durante arraste não move a peça)
  const g1 = page.locator('[data-square="g1"]')
  const f3 = page.locator('[data-square="f3"]')
  const bg1 = (await g1.boundingBox())!
  const bf3 = (await f3.boundingBox())!
  await page.mouse.move(bg1.x + bg1.width / 2, bg1.y + bg1.height / 2)
  await page.mouse.down()
  await page.mouse.move(bf3.x + bf3.width / 2, bf3.y + bf3.height / 2, { steps: 4 })
  await page.locator('.board').dispatchEvent('pointercancel', { pointerId: 1, bubbles: true })
  await page.mouse.up()
  await expect(page.locator('[data-square="g1"] .piece')).toBeVisible()

  // 5) Promoção tátil via FEN
  await page.getByRole('button', { name: 'PGN / FEN' }).click()
  await page.getByRole('button', { name: 'FEN', exact: true }).click()
  await page.getByLabel('Texto FEN').fill('4k3/P7/8/8/8/8/8/4K3 w - - 0 1')
  await page.getByRole('button', { name: 'Importar FEN' }).click()
  await page.locator('[data-square="a7"]').click()
  await page.locator('[data-square="a8"]').click()
  await expect(page.getByRole('dialog', { name: 'Escolha da promoção' })).toBeVisible()
  await page.getByRole('button', { name: 'Dama' }).click()
  await expect(page.getByRole('dialog', { name: 'Escolha da promoção' })).toBeHidden()
  await expect(page.locator('[data-square="a8"] .piece')).toBeVisible()

  // 6) Inversão do tabuleiro
  await page.getByRole('button', { name: 'Inverter' }).click()
  const firstSquareAfterFlip = await page.locator('.board .square').first().getAttribute('data-square')
  expect(firstSquareAfterFlip).toBe('h1')

  // 7) Menu "Mais" (bottom sheet) + navegação + suporte ao botão Voltar do Android (popstate)
  await bottomNav.getByRole('button', { name: 'Mais' }).click()
  const moreDialog = page.getByRole('dialog', { name: 'Mais módulos do ChessForge' })
  await expect(moreDialog).toBeVisible()
  await moreDialog.getByRole('button', { name: /Configurações/ }).click()
  await expect(page.getByRole('heading', { name: 'Configurações' })).toBeVisible()

  // Simula botão Voltar do Android (`popstate`) -> retorna à Análise
  await page.evaluate(() => window.dispatchEvent(new PopStateEvent('popstate')))
  await expect(page.getByRole('heading', { name: 'Análise', exact: true })).toBeVisible()

  // 8) Rotação do dispositivo para paisagem (844x390) -> mantém tabuleiro visível e alterna EvalBar para vertical
  await page.setViewportSize({ width: 844, height: 390 })
  await expect(page.locator('.board')).toBeVisible()
  const landscapeEvalBox = (await page.locator('.eval-bar').boundingBox())!
  expect(landscapeEvalBox.height).toBeGreaterThan(landscapeEvalBox.width)
})
