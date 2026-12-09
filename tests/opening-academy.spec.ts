import { expect, test } from '@playwright/test'

test('Opening Academy exibe 37 famílias, subvariantes nomeadas, curso completo, prática adaptativa e pipeline editorial', async ({
  page,
}) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'Aberturas', exact: true }).click()

  // Aba principal Opening Academy (37 Famílias)
  await expect(page.getByRole('heading', { name: 'ChessForge Opening Academy' })).toBeVisible()
  await expect(page.getByText(/37 famílias obrigatórias/).first()).toBeVisible()
  await expect(page.getByText(/lichess-org\/chess-openings/).first()).toBeVisible()

  // Filtro por grupo: Semiabertas (7) e busca por Najdorf
  await page.getByRole('button', { name: 'Semiabertas (7)' }).click()
  await page.getByLabel('Buscar aberturas e subvariantes').fill('Najdorf')
  await expect(page.getByRole('heading', { name: 'Defesa Siciliana' })).toBeVisible()

  // Abre curso da Defesa Siciliana e confirma 10 subvariantes, 4 níveis, aviso de incerteza e validação dupla
  await page.getByRole('button', { name: 'Abrir curso' }).first().click()
  await expect(page.getByRole('heading', { name: 'Defesa Siciliana', exact: true })).toBeVisible()
  await expect(page.getByText(/Nota de atualização e incerteza teórica/)).toBeVisible()
  await expect(page.getByText(/Dupla validação confirmada \(cozy-chess \+ chess\.js\)/)).toBeVisible()
  await expect(page.getByText('Variantes Principais (10)')).toBeVisible()
  await expect(page.getByText('FCO: Fundamental Chess Openings')).toBeVisible()
  await expect(page.getByText('Chess Structures: A Grandmaster Guide')).toBeVisible()

  // Marca nível Básico como estudado
  await page.getByRole('button', { name: 'Marcar nível Básico como estudado' }).click()
  await expect(page.getByText(/Nível 'basic'/)).toBeVisible()

  // Prática adaptativa com as 3 políticas
  await page.getByRole('tab', { name: 'Prática Adaptativa (FSRS-5)' }).click()
  const policySelect = page.getByLabel('Política de seleção de continuações')
  await policySelect.selectOption('observed_frequency')
  await policySelect.selectOption('repertoire_coverage')
  await policySelect.selectOption('pedagogical_objective')
  await page.getByRole('button', { name: 'Gerar posição de prática' }).click()
  await expect(page.getByText(/Retenção FSRS-5 da linha/)).toBeVisible()

  // Repertórios por modalidade
  await page.getByRole('tab', { name: 'Repertórios por Modalidade & Lacunas' }).click()
  await expect(page.getByRole('heading', { name: 'Criar Repertório por Cor e Modalidade' })).toBeVisible()
  await expect(page.getByLabel('Modalidade')).toBeVisible()

  // Pipeline editorial com validação chess.js ao vivo
  await page.getByRole('tab', { name: 'Pipeline Editorial & Validação' }).click()
  await expect(page.getByText(/Pré-validação chess\.js OK/)).toBeVisible()
  await page.getByLabel('Sequência PGN (validada ao vivo em chess.js)').fill('1. e4 e5 2. Qh8#')
  await expect(page.getByText(/Pré-validação chess\.js falhou/)).toBeVisible()
})

test('Opening Academy mantém responsividade mobile Android (390×844) sem overflow horizontal', async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/')
  await page.getByRole('navigation', { name: 'Navegação inferior mobile' }).getByRole('button', { name: 'Mais' }).click()
  await page.getByRole('dialog', { name: 'Mais módulos do ChessForge' }).getByRole('button', { name: /Aberturas/ }).click()
  await expect(page.getByRole('heading', { name: 'ChessForge Opening Academy' })).toBeVisible()

  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
  expect(overflow).toBeLessThanOrEqual(2)
})
