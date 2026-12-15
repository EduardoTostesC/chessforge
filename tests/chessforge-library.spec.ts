import { expect, test } from '@playwright/test'

test('ChessForge Library exibe 12 GMs (meta 825), estudo interativo com Adivinhe o Lance, 14 livros de referência, PDFs privados, conversor e bloqueio editorial', async ({
  page,
}) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'Biblioteca', exact: true }).click()

  // Hero e métricas
  await expect(page.getByRole('heading', { name: 'ChessForge Library' })).toBeVisible()
  await expect(page.getByText('12 / 825')).toBeVisible()
  await expect(page.getByText(/database\.lichess\.org/)).toBeVisible()

  // Abre a Partida da Ópera (Paul Morphy, 1858) e testa estudo interativo + Adivinhe o Lance + comentários próprios
  await page.getByPlaceholder(/Ex\.: Fischer, Capablanca/).fill('Ópera')
  await page.getByRole('button', { name: 'Estudar partida interativamente' }).first().click()
  await expect(page.getByText(/Equipe Editorial ChessForge \(comentários originais\)/).first()).toBeVisible()

  await page.getByRole('button', { name: /Jogar Modo Adivinhe o Lance/ }).click()
  await page.getByPlaceholder('Ex.: Qb8+, Ba3, Rxc3 ou b3b8').fill('Qb8+')
  await page.getByRole('button', { name: 'Verificar palpite' }).click()
  await expect(page.getByText(/Lance jogado pelo mestre!/)).toBeVisible()

  await page.getByPlaceholder(/Anote seu plano, dúvida/).fill('Sacrifício clássico na 8ª fileira.')
  await page.getByRole('button', { name: 'Salvar comentário próprio' }).click()
  await expect(page.getByText('Sacrifício clássico na 8ª fileira.')).toBeVisible()

  // Livros de Referência (14) + fontes Gutenberg #33870 e #5614
  await page.getByRole('tab', { name: 'Livros de Referência (14)' }).click()
  await expect(page.getByRole('heading', { name: 'My 60 Memorable Games' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Chess Fundamentals' })).toBeVisible()
  await expect(page.getByText(/gutenberg\.org\/ebooks\/33870/)).toBeVisible()
  await expect(page.getByText(/gutenberg\.org\/ebooks\/5614/)).toBeVisible()

  // Biblioteca Privada de PDFs (aviso anti-DRM e isolamento local)
  await page.getByRole('tab', { name: 'Biblioteca Privada (PDFs)' }).click()
  await expect(page.getByText(/não contorna DRM nem PDFs criptografados/)).toBeVisible()

  // Conversor de Notação Descritiva Histórica com Revisão Humana
  await page.getByRole('tab', { name: 'Conversor de Notação' }).click()
  await page.getByRole('button', { name: 'Converter e validar via motor de regras' }).click()
  await expect(page.getByText(/Aguardando revisão humana obrigatória/)).toBeVisible()
  await page.getByRole('button', { name: 'Aprovar após revisão humana' }).click()
  await expect(page.getByText(/Revisado e aprovado por humano/)).toBeVisible()

  // Gerenciar conteúdo (pipeline editorial): confirma bloqueio de PDF privado
  await page.getByRole('tab', { name: 'Gerenciar conteúdo' }).click()
  await page.getByLabel(/Contém PDF privado do usuário/).check()
  await page.getByRole('button', { name: 'Validar manifesto, auditar direitos e importar lote' }).click()
  await expect(page.getByText(/BLOQUEIO EDITORIAL/)).toBeVisible()
})

test('ChessForge Library mantém responsividade Android (390×844) e funcionamento offline sem overflow', async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/')
  await context.setOffline(true)

  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await page.getByRole('button', { name: /Biblioteca/ }).click()
  await expect(page.getByRole('heading', { name: 'ChessForge Library' })).toBeVisible()

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  )
  expect(overflow).toBeLessThanOrEqual(2)

  await context.setOffline(false)
})
