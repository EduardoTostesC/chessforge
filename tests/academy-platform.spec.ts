import { expect, test } from '@playwright/test'

test('Plataforma Educacional ChessForge: 13 módulos obrigatórios, leitura nunca dá domínio, pacotes opcionais e diagnóstico sem bloqueios', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/')

  // 1) Confirma todos os 13 módulos obrigatórios na navegação lateral
  const mandatoryModules = [
    'Visão geral',
    'Táticas',
    'Aberturas',
    'Meio-jogo',
    'Finais',
    'Biblioteca',
    'Campeonatos',
    'Análise',
    'Banco de partidas',
    'Treinador pessoal',
    'Revisões',
    'Integrações',
    'Configurações',
  ]
  const nav = page.getByRole('navigation', { name: 'Navegação principal' })
  for (const label of mandatoryModules) {
    await expect(nav.getByRole('button', { name: label, exact: true })).toBeVisible()
  }

  // 2) Abre Táticas -> Currículo de Táticas, filtra níveis sem bloqueio e abre uma lição
  await nav.getByRole('button', { name: 'Táticas', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Táticas', exact: true })).toBeVisible()
  await page.getByRole('tab', { name: 'Currículo de Táticas', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Básico', exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Competitivo', exact: true })).toBeVisible()

  await page.getByRole('button', { name: /Fundamentos Táticos/ }).first().click()
  await expect(page.getByText('Domínio real (4 pilares)')).toBeVisible()

  // 3) Registra leitura e verifica a regra pedagógica rigorosa: leitura isolada NUNCA concede domínio!
  await page.getByRole('button', { name: 'Registrar leitura concluída' }).click()
  await expect(page.getByText('Leitura concluída (sem domínio) (15%)')).toBeVisible()
  await expect(page.getByText('Critérios pendentes para domínio:')).toBeVisible()

  // 4) Abre Biblioteca -> Pacotes Curriculares & Diagnóstico, instala pacote opcional Especialista
  await nav.getByRole('button', { name: 'Biblioteca', exact: true }).click()
  await page.getByRole('tab', { name: 'Pacotes Curriculares & Diagnóstico', exact: true }).click()
  await expect(page.getByText(/Especialista: Zugzwang/)).toBeVisible()
  await page.getByRole('button', { name: /Instalar pacote/ }).click()
  await expect(page.getByText(/instalado/)).toBeVisible()

  // 5) Realiza Avaliação Diagnóstica Inicial e confirma nota de acesso livre
  await page.getByRole('tab', { name: /Avaliação diagnóstica inicial/ }).click()
  await page.getByLabel('Ce6+ (garfo em rei e dama)').check()
  await page.getByLabel('Preparar o avanço d2-d4 para conquistar o centro com tempo').check()
  await page.getByLabel('Bloquear a casa à frente do peão isolado e simplificar para um final favorável').check()
  await page.getByLabel('Leva a torre para a 1ª fileira para dar xeques incessantes pela retaguarda').check()
  await page.getByLabel('Tratar como amostra pequena com incerteza explícita e priorizar preparação sólida do próprio repertório').check()
  await page.getByRole('button', { name: /Concluir diagnóstico/ }).click()
  await expect(page.getByText(/Último diagnóstico:/)).toBeVisible()
  await expect(page.getByText(/permanecem livres para acesso voluntário/)).toBeVisible()

  // 6) Abre Finais e confirma acesso direto a Cursos, Laboratório e Syzygy
  await nav.getByRole('button', { name: 'Finais', exact: true }).click()
  await expect(page.getByRole('tab', { name: 'Currículo de Finais' })).toBeVisible()
  await expect(page.getByRole('tab', { name: 'Laboratório de Finais' })).toBeVisible()
  await expect(page.getByRole('tab', { name: 'Tablebases Syzygy Local' })).toBeVisible()

  // 7) Confirma Revisões com fila FSRS-5 da Academia
  await nav.getByRole('button', { name: 'Revisões', exact: true }).click()
  await page.getByRole('tab', { name: /Revisões Espaçadas FSRS-5/ }).click()
  await expect(page.getByText(/Revisões espaçadas FSRS-5 \(Lições curriculares\)/)).toBeVisible()
})
