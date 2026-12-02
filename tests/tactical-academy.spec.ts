import { expect, test } from '@playwright/test'

test('ChessForge Tactical Academy: 31 trilhas, 12 modos, ciclos de repetição, separação conhecidas vs inéditas, pacotes offline e mobile', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/')

  // 1) Abre a aba própria Táticas
  await page.getByRole('navigation', { name: 'Navegação principal' }).getByRole('button', { name: 'Táticas', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Táticas', exact: true })).toBeVisible()

  // 2) Confirma separação explícita entre Resolução inédita vs. Reconhecimento (conhecidas)
  await expect(page.getByText('Resolução inédita (1ª vez)')).toBeVisible()
  await expect(page.getByText('Reconhecimento (conhecidas)')).toBeVisible()

  // 3) Confirma os 12 modos de treinamento e inicia um modo (Prova de domínio inédita)
  await expect(page.getByRole('heading', { name: 'Cálculo sem mover peças' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Sequência sem dicas' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Prova de domínio (inéditas)' })).toBeVisible()
  await page.locator('article.tac-mode-card', { hasText: 'Prova de domínio (inéditas)' }).getByRole('button', { name: /Iniciar modo/ }).click()
  await expect(page.getByText(/Sem dicas/)).toBeVisible()
  await expect(page.getByText(/Somente inéditas/)).toBeVisible()
  await page.getByRole('button', { name: 'Trocar modo' }).click()

  // 4) Abre Trilhas táticas (31 temas), filtra por Zugzwang e confirma lição + checklist + demo
  await page.getByRole('tab', { name: /Trilhas táticas \(31 temas\)/ }).click()
  await page.getByLabel('Filtrar temas táticos').fill('Zugzwang')
  await page.getByRole('button', { name: /Zugzwang/ }).click()
  await expect(page.getByRole('heading', { name: 'Zugzwang', exact: true, level: 2 })).toBeVisible()
  await expect(page.getByText('Checklist prático')).toBeVisible()
  await expect(page.getByText(/Demonstração interativa verificada/)).toBeVisible()

  // 5) Abre Ciclos de repetição (original), cria conjunto de 50 exercícios e confirma nota honesta
  await page.getByRole('tab', { name: /Ciclos de repetição/ }).click()
  await expect(page.getByText(/nunca copiando seleções comerciais protegidas/)).toBeVisible()
  await page.getByRole('button', { name: '50 exercícios' }).click()
  await page.getByRole('button', { name: /Criar conjunto e iniciar Ciclo 1/ }).click()
  await expect(page.getByText(/Ciclo 1/).first()).toBeVisible()

  // 6) Abre Base Lichess CC0 & Pacotes Offline, instala pacote opcional para Android/Windows
  await page.getByRole('tab', { name: /Lichess CC0 & Pacotes Offline/ }).click()
  await expect(page.getByText(/Lichess Puzzle Database \(CC0-1\.0\)/)).toBeVisible()
  await page.getByRole('button', { name: 'Instalar pacote offline' }).first().click()
  await expect(page.getByText(/instalado/)).toBeVisible()

  // 7) Confirma responsividade mobile (390x844) na aba Táticas sem overflow horizontal
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(page.getByRole('navigation', { name: 'Navegação inferior mobile' })).toBeVisible()
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)
  expect(overflow).toBeLessThanOrEqual(4)
})
