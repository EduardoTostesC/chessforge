import { expect, test } from '@playwright/test'

test('Strategy Academy exibe 28 conceitos, Laboratório de Cálculo (9 categorias + blind + alternativas), Adivinhe o Lance (5 categorias) e Integração', async ({
  page,
}) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'Meio-jogo', exact: true }).click()

  // Hero e política de transparência de engines
  await expect(page.getByRole('heading', { name: 'ChessForge Strategy Academy' })).toBeVisible()
  await expect(page.getByText(/Transparência sobre engines:/)).toBeVisible()

  // Filtra Estruturas & Avaliação (12) e abre Princípios de avaliação posicional
  await page.getByRole('button', { name: 'Estruturas & Avaliação (12)' }).click()
  await expect(page.getByRole('heading', { name: 'Princípios de avaliação posicional' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Estrutura Carlsbad' })).toBeVisible()

  await page.getByRole('button', { name: 'Estudar conceito & Partida Modelo' }).first().click()
  await expect(page.getByText(/Critérios de Avaliação Posicional/)).toBeVisible()
  await expect(page.getByText(/Aberturas relacionadas \(Opening Academy\)/)).toBeVisible()
  await expect(page.getByText(/Finais resultantes \(Endgame Academy\)/)).toBeVisible()

  // Adivinhe o Lance: diferencia Lance jogado pelo mestre (Ne4) vs Lance preferido pela engine (d6)
  const guessBox = page.getByPlaceholder('Ex.: Ne4, d6, c5 ou f6e4')
  await guessBox.fill('Ne4')
  await page.getByRole('button', { name: 'Avaliar lance (5 categorias)' }).click()
  await expect(page.getByText(/Categoria: Lance jogado pelo mestre/)).toBeVisible()

  await guessBox.fill('d6')
  await page.getByRole('button', { name: 'Avaliar lance (5 categorias)' }).click()
  await expect(page.getByText(/Categoria: Lance preferido pela engine/)).toBeVisible()

  await guessBox.fill('f4')
  await page.getByRole('button', { name: 'Avaliar lance (5 categorias)' }).click()
  await expect(page.getByText(/Categoria: Erro objetivo/)).toBeVisible()

  // Aba Laboratório de Cálculo (9 Categorias)
  await page.getByRole('tab', { name: 'Laboratório de Cálculo (9 Categorias)' }).click()
  await expect(page.getByRole('heading', { name: 'Laboratório de Cálculo Estratégico (9 Categorias)' })).toBeVisible()

  // 1. Testa Cálculo sem mover peças (blind mode) com variante livre em SAN
  await page.getByRole('button', { name: 'Cálculo sem mover peças' }).first().click()
  await expect(page.getByText(/Cálculo sem mover peças ativo:/)).toBeVisible()
  await page.getByPlaceholder('Ex.: Bd2 Bxd2+ Nxd2 ou c1d2 b4d2 b1d2').fill('9. Bb5+ Bd7 10. Bxd7+ Kxd7 11. Qxd4')
  await page.getByLabel('Sua avaliação da posição resultante').selectOption('white_winning')
  await page.getByPlaceholder(/Descreva por que escolheu/).fill('Xeque descoberto ganha a dama em d4.')
  await page.getByRole('button', { name: 'Avaliar variante proposta' }).click()
  await expect(page.getByText(/Veredito: Plano principal/)).toBeVisible()

  // 2. Testa Comparação de alternativas aceitando O-O sem exigir única PV!
  await page.getByRole('button', { name: 'Comparação de alternativas' }).first().click()
  await page.getByPlaceholder('Ex.: Bd2 Bxd2+ Nxd2 ou c1d2 b4d2 b1d2').fill('O-O')
  await page.getByLabel('Sua avaliação da posição resultante').selectOption('white_better')
  await page.getByRole('button', { name: 'Avaliar variante proposta' }).click()
  await expect(page.getByText(/Veredito: Alternativa defensável aceita/)).toBeVisible()

  // Aba Adivinhe o Lance (28 Partidas)
  await page.getByRole('tab', { name: 'Adivinhe o Lance (28 Partidas)' }).click()
  await expect(page.getByRole('heading', { name: 'Modo Adivinhe o Lance — 28 Partidas Históricas Verificadas' })).toBeVisible()

  // Aba Integração com Meu Jogo
  await page.getByRole('tab', { name: 'Integração com Meu Jogo' }).click()
  await expect(page.getByText(/Integração com Suas Partidas, Aberturas e Finais/)).toBeVisible()
  await expect(page.getByText(/Lições recomendadas para o seu meio-jogo/)).toBeVisible()
})

test('Strategy Academy mantém responsividade Android (390×844) e funcionamento offline sem overflow', async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/')
  await context.setOffline(true)

  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await page.getByRole('button', { name: /Meio-jogo/ }).click()
  await expect(page.getByRole('heading', { name: 'ChessForge Strategy Academy' })).toBeVisible()

  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
  expect(overflow).toBeLessThanOrEqual(2)

  await context.setOffline(false)
})
