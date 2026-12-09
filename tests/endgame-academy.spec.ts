import { expect, test } from '@playwright/test'

test('Endgame Academy exibe 40 módulos nos 4 níveis, Saavedra/Réti, 10 modos de estudo, Syzygy e Meus Finais Reais', async ({
  page,
}) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'Finais', exact: true }).click()

  // Aba principal Endgame Academy (40 Módulos)
  await expect(page.getByRole('heading', { name: 'ChessForge Endgame Academy' })).toBeVisible()
  await expect(page.getByText(/40 módulos estruturados/)).toBeVisible()

  // Filtra Especialista (6) e busca Saavedra
  await page.getByRole('button', { name: 'Especialista (6)' }).click()
  await page.getByLabel('Buscar módulos de finais').fill('Saavedra')
  await expect(page.getByRole('heading', { name: 'Estudos clássicos: Saavedra e Réti' })).toBeVisible()

  // Abre o módulo e verifica lição demonstrativa + dupla validação + referências pedagógicas
  await page.getByRole('button', { name: 'Estudar final' }).first().click()
  await expect(page.getByRole('heading', { name: 'Estudos clássicos: Saavedra e Réti', exact: true })).toBeVisible()
  await expect(page.getByText(/Dupla validação confirmada \(cozy-chess \+ chess\.js\)/)).toBeVisible()
  await expect(page.getByText('100 Endgames You Must Know')).toBeVisible()
  await expect(page.getByText("Dvoretsky's Endgame Manual")).toBeVisible()

  // Avança passo na demonstração e marca demonstração concluída
  await page.getByRole('button', { name: 'Próximo lance →' }).click()
  await page.getByRole('button', { name: 'Marcar demonstração concluída' }).click()
  await expect(page.getByText(/Lição demonstrativa concluída/)).toBeVisible()

  // Aba 10 Modos de Estudo
  await page.getByRole('tab', { name: '10 Modos de Estudo' }).click()
  await expect(page.getByRole('heading', { name: '10 Modos Especializados de Treinamento em Finais' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Avaliação sem dicas' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Treinamento cronometrado' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Finais das próprias partidas' })).toBeVisible()

  // Aba Tablebases Syzygy & Regras (WDL vs DTZ vs Mate e 50 lances)
  await page.getByRole('tab', { name: 'Tablebases Syzygy & Regras' }).click()
  await expect(page.getByText(/Conjunto Compacto \(3–4 peças\)/)).toBeVisible()
  await expect(page.getByText(/Conjunto Recomendado \(3–5 peças\)/)).toBeVisible()
  await page.getByRole('button', { name: 'Consultar WDL / DTZ / Mate' }).click()
  await expect(page.getByText(/DTZ \(meios-lances até zerar 50 lances\)/)).toBeVisible()

  // Aba Meus Finais Reais
  await page.getByRole('tab', { name: 'Meus Finais Reais' }).click()
  await page.getByRole('button', { name: 'Analisar finais reais e gerar exercícios' }).click()
  await expect(page.getByText(/Vitórias desperdiçadas/)).toBeVisible()
})

test('Endgame Academy mantém responsividade Android (390×844) e funcionamento offline sem overflow', async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/')
  await context.setOffline(true)

  await page.getByRole('navigation', { name: 'Navegação inferior mobile' }).getByRole('button', { name: 'Mais' }).click()
  await page.getByRole('dialog', { name: 'Mais módulos do ChessForge' }).getByRole('button', { name: /Finais/ }).click()
  await expect(page.getByRole('heading', { name: 'ChessForge Endgame Academy' })).toBeVisible()

  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
  expect(overflow).toBeLessThanOrEqual(2)

  await context.setOffline(false)
})
