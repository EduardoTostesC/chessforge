import { expect, test } from '@playwright/test'

test('ChessForge Interactive Books: aba independente Livros, 11 categorias, 4 modos, exploração não destrutiva, trava de leitura e pacote cf-book-pack-v1', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/')

  // 1) Verifica que Livros e Biblioteca coexistem como abas independentes
  const nav = page.getByRole('navigation', { name: 'Navegação principal' })
  await expect(nav.getByRole('button', { name: 'Livros', exact: true })).toBeVisible()
  await expect(nav.getByRole('button', { name: 'Biblioteca', exact: true })).toBeVisible()

  await nav.getByRole('button', { name: 'Livros', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Livros', exact: true })).toBeVisible()
  await expect(page.getByText('Estante de Livros Interativos')).toBeVisible()

  // 2) Filtra por categoria e instala o pacote demonstrativo original cf-book-pack-v1
  await page.getByLabel('Filtrar por categoria').selectOption('Preparação competitiva')
  await expect(
    page.getByText('Caderno Competitivo: Cálculo, Relógio e Transições'),
  ).toBeVisible()
  await page.getByRole('button', { name: 'Instalar livro offline' }).click()
  await expect(page.getByText(/Livro instalado para estudo offline/)).toBeVisible()
  await page.getByLabel('Filtrar por categoria').selectOption('all')

  // 3) Abre "Fundamentos Vivos do Xadrez Clássico" e verifica o Modo 2 — Curso Interativo
  await page
    .locator('article.books-card', { hasText: 'Fundamentos Vivos do Xadrez Clássico' })
    .getByRole('button', { name: 'Abrir Livro Interativo' })
    .click()

  await expect(page.getByRole('tab', { name: 'Modo 1 — Leitura acompanhada' })).toBeVisible()
  await expect(page.getByRole('tab', { name: 'Modo 2 — Curso interativo' })).toBeVisible()
  await expect(page.getByRole('tab', { name: 'Modo 3 — Treinamento' })).toBeVisible()
  await expect(page.getByRole('tab', { name: /Modo 4 — Revisão/ })).toBeVisible()

  // Verifica separação explícita das camadas de comentários e atribuição
  await expect(
    page.getByText(/Camada 1 — Comentário original do autor \(autorizado\)/),
  ).toBeVisible()
  await expect(page.getByText(/Camada 2 — Referência à página original/)).toBeVisible()
  await expect(
    page.getByText(/Camada 3 — Explicação conceitual autoral do ChessForge/),
  ).toBeVisible()
  await expect(page.getByText(/Camada 4 — Análise computacional/)).toBeVisible()

  // Registra leitura e confirma que leitura isolada NÃO concede domínio
  await page.getByRole('button', { name: 'Registrar leitura / Salvar ponto' }).click()
  await expect(page.getByText(/Domínio prático permanece separado/)).toBeVisible()

  // Salva variante pessoal separada sem alterar a linha principal
  await page.getByLabel('Variante pessoal separada (SAN ou UCI)').fill('1. d4 d5 2. c4')
  await page.getByRole('button', { name: 'Salvar variante pessoal' }).click()
  await expect(
    page.getByText(/Variante pessoal salva separadamente sem alterar a linha principal/),
  ).toBeVisible()

  // 4) Testa o Modo 1 — Leitura acompanhada lado a lado no Windows
  await page.getByRole('tab', { name: 'Modo 1 — Leitura acompanhada' }).click()
  await expect(page.getByText('Leitura Acompanhada — Exemplar PDF Pessoal')).toBeVisible()
  await expect(page.locator('.books-companion-split')).toBeVisible()

  // 5) Testa o Modo 3 — Treinamento (ocultação de solução durante tentativa + resolução)
  await page.getByRole('tab', { name: 'Modo 3 — Treinamento' }).click()
  await page.getByLabel('Selecionar unidade de aprendizagem').selectOption({ index: 3 }) // Unidade 4: Ponte de Lucena
  await expect(
    page.getByText(/soluções e avaliações da engine estão ocultas até a conclusão/),
  ).toBeVisible()
  await page
    .getByLabel('Lance no tabuleiro (arraste/clique no diagrama ou digite SAN/UCI)')
    .fill('Rc4')
  await page.getByRole('button', { name: 'Submeter resposta' }).click()
  await expect(page.getByText(/Solução correta verificada!/)).toBeVisible()

  // 6) Testa o Modo 4 — Revisão integrada ao FSRS-5
  await page.getByRole('tab', { name: /Modo 4 — Revisão/ }).click()
  await expect(page.getByRole('button', { name: 'Submeter resposta' })).toBeVisible()
})

test('ChessForge Interactive Books mantém paridade e responsividade Android (390×844) com painéis alternáveis e modo offline sem overflow', async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/')

  // Abre a gaveta Mais -> Livros no Android
  await page
    .getByRole('navigation', { name: 'Navegação inferior mobile' })
    .getByRole('button', { name: 'Mais' })
    .click()
  await page
    .getByRole('dialog', { name: 'Mais módulos do ChessForge' })
    .getByRole('button', { name: /Livros/ })
    .click()

  await expect(page.getByText('Estante de Livros Interativos')).toBeVisible()

  // Ativa modo offline e abre um livro
  await page.evaluate(() => window.dispatchEvent(new Event('offline')))
  await page
    .locator('article.books-card', { hasText: 'Fundamentos Vivos do Xadrez Clássico' })
    .getByRole('button', { name: 'Abrir Livro Interativo' })
    .click()

  // No Android, o Modo 1 deve exibir painéis alternáveis sem overflow horizontal
  await page.getByRole('tab', { name: 'Modo 1 — Leitura acompanhada' }).click()
  await expect(page.getByRole('tab', { name: 'Página Original & Referências' })).toBeVisible()
  await expect(page.getByRole('tab', { name: 'Tabuleiro Interativo & Notas' })).toBeVisible()
  await page.getByRole('tab', { name: 'Tabuleiro Interativo & Notas' }).click()
  await expect(page.locator('.board')).toBeVisible()

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  )
  expect(overflow).toBeLessThanOrEqual(4)
})
