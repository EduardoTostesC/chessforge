import { expect, test } from '@playwright/test'

test('Backup Portátil (cf-backup-v1): exportação criptografada, prévia SHA-256, trava de confirmação e aplicação', async ({ page }) => {
  await page.addInitScript(() => {
    let lastApplyOptions: Record<string, unknown> | null = null

    const manifest = {
      formatVersion: 'cf-backup-v1',
      appVersion: '0.4.1',
      schemaVersion: 10,
      minCompatibleSchema: 6,
      sourcePlatform: 'windows',
      createdAtMs: 1764500000000,
      encrypted: true,
      kdf: 'argon2id-v19-m32768-t3-p1',
      cipher: 'xchacha20poly1305',
      saltB64: 'AAAAAAAAAAAAAAAAAAAAAA==',
      nonceB64: 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA',
      payloadSha256: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
      payloadBytes: 4280,
      recordCounts: {
        profiles: 1,
        accounts: 2,
        games: 18,
        gameSources: 18,
        tombstones: 1,
        analyses: 12,
        moveAnalyses: 640,
        intelligenceTags: 45,
        repertoires: 2,
        repertoireNodes: 34,
        repertoireEdges: 32,
        srsCards: 20,
        srsReviewLogs: 87,
        academyExercises: 25,
        academyAttempts: 19,
        coachPlans: 3,
        coachSessions: 7,
      },
      excludedFields: ['enginePath', 'credentials', 'authTokens', 'syncCooldowns', 'analysisQueueJobs'],
    }

    const mockSettings = {
      enginePath: 'C:\\Tools\\stockfish.exe',
      theme: 'dark',
      syncOnStartup: false,
      analysisThreads: 2,
      analysisHashMb: 64,
      backgroundAnalysisThreads: 1,
    }

    ;(window as unknown as Record<string, unknown>).isTauri = true
    ;(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => 1,
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        switch (cmd) {
          case 'get_platform_info':
            return {
              os: 'windows',
              isMobile: false,
              isAndroid: false,
              isWindows: true,
              supportsExternalEngineExe: true,
              supportsEmbeddedMobileEngine: false,
              embeddedEngineAvailable: false,
              embeddedEnginePath: null,
              backendName: 'desktop-persistent-uci',
            }
          case 'load_local':
            return { settings: mockSettings, workspace: null }
          case 'load_studio_overview':
            return {
              totalGames: 18,
              personalGames: 15,
              referenceGames: 3,
              analyzedGames: 12,
              linkedAccounts: 2,
              repertoires: 2,
              dueSrsCards: 4,
              recentGames: [],
            }
          case 'list_player_profiles':
            return []
          case 'get_analysis_queue':
            return { jobs: [], running: false, paused: false, cacheEntries: 0 }
          case 'plugin:dialog|save':
            return 'C:\\Users\\Mock\\chessforge-backup.cfbackup'
          case 'export_portable_backup_to_file':
            return {
              formatVersion: 'cf-backup-v1',
              schemaVersion: 10,
              encrypted: Boolean(args.passphrase),
              payloadSha256: manifest.payloadSha256,
              fileBytes: 5120,
              outputPath: String(args.outputPath ?? 'C:\\Users\\Mock\\chessforge-backup.cfbackup'),
              recordCounts: manifest.recordCounts,
              excludedFields: manifest.excludedFields,
            }
          case 'inspect_portable_backup_json': {
            const pass = typeof args.passphrase === 'string' ? args.passphrase.trim() : ''
            if (!pass) {
              return {
                manifest,
                checksumVerified: false,
                schemaCompatible: true,
                requiresPassphrase: true,
                requiresConfirmation: true,
                newGames: 0,
                duplicateGames: 0,
                newRepertoires: 0,
                overlappingRepertoires: 0,
                newExercises: 0,
                overlappingExercises: 0,
                existingLocalGames: 5,
                warnings: [
                  'Backup criptografado com Argon2id + XChaCha20-Poly1305. Informe a senha para validar e visualizar o conteúdo.',
                ],
              }
            }
            if (pass !== 'SenhaTeste2026!') {
              throw new Error('Senha incorreta ou backup corrompido/adulterado.')
            }
            return {
              manifest,
              checksumVerified: true,
              schemaCompatible: true,
              requiresPassphrase: false,
              requiresConfirmation: true,
              newGames: 13,
              duplicateGames: 5,
              newRepertoires: 1,
              overlappingRepertoires: 1,
              newExercises: 15,
              overlappingExercises: 10,
              existingLocalGames: 5,
              warnings: [
                'O caminho local da engine Stockfish e credenciais nunca são sobrescritos por backups portáveis.',
              ],
            }
          }
          case 'apply_portable_backup_json': {
            const opts = (args.options ?? {}) as Record<string, unknown>
            lastApplyOptions = opts
            if (!opts.confirmed) {
              throw new Error('Confirmação explícita obrigatória.')
            }
            return {
              mode: opts.mode,
              profilesAdded: 1,
              accountsAdded: 2,
              gamesAdded: 13,
              gamesSkippedDuplicate: 0,
              gamesMerged: 5,
              analysesApplied: 12,
              repertoiresApplied: 2,
              srsCardsApplied: 20,
              srsLogsAdded: 87,
              exercisesApplied: 25,
              attemptsAdded: 19,
              coachItemsApplied: 10,
              conflictsResolved: 4,
              preferencesApplied: Boolean(opts.applyPreferences),
              enginePathPreserved: true,
              safetySnapshotCreated: opts.mode === 'restore',
            }
          }
          case 'get_last_apply_options':
            return lastApplyOptions
          default:
            return null
        }
      },
    }
  })

  await page.goto('/')
  await page.getByRole('button', { name: 'Configurações', exact: true }).click()
  await page.getByRole('tab', { name: /Backup e transferência/ }).click()
  await expect(page.getByRole('heading', { name: /Backup Portátil e Intercâmbio/ })).toBeVisible()

  // 1) Exportação criptografada: valida senhas divergentes e depois exporta com sucesso
  await page.getByLabel(/Criptografar backup com senha/).check()
  await page.getByLabel('Senha de criptografia').fill('SenhaTeste2026!')
  await page.getByLabel('Confirmar senha').fill('OutraSenha!')
  await page.getByRole('button', { name: 'Exportar arquivo .cfbackup' }).click()
  await expect(page.getByRole('alert')).toContainText('confirmação da senha não confere')

  await page.getByLabel('Confirmar senha').fill('SenhaTeste2026!')
  await page.getByRole('button', { name: 'Exportar arquivo .cfbackup' }).click()
  await expect(page.getByTestId('backup-export-report')).toBeVisible()
  await expect(page.getByTestId('backup-export-report')).toContainText('Criptografado (XChaCha20)')
  await expect(page.getByTestId('backup-export-report')).toContainText('e3b0c44298fc')

  // 2) Carregamento de arquivo .cfbackup criptografado via file input (Android SAF / Browser)
  const fileInput = page.locator('input[type="file"][accept*=".cfbackup"]')
  await fileInput.setInputFiles({
    name: 'windows-backup.cfbackup',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ manifest: { formatVersion: 'cf-backup-v1', encrypted: true } })),
  })

  // Exige senha para descriptografar e inspecionar
  await expect(page.getByTestId('backup-passphrase-prompt')).toBeVisible()
  await page.getByLabel('Senha do backup criptografado').fill('SenhaErrada')
  await page.getByRole('button', { name: 'Descriptografar e inspecionar' }).click()
  await expect(page.getByRole('alert')).toContainText('Senha incorreta')

  await page.getByLabel('Senha do backup criptografado').fill('SenhaTeste2026!')
  await page.getByRole('button', { name: 'Descriptografar e inspecionar' }).click()

  // 3) Prévia verificada com SHA-256 e trava explícita de confirmação
  const previewBox = page.getByTestId('backup-preview-report')
  await expect(previewBox).toBeVisible()
  await expect(previewBox).toContainText('SHA-256 verificado')
  await expect(previewBox).toContainText('13 novas, 5 já locais')

  const applyMergeBtn = page.getByRole('button', { name: 'Confirmar e mesclar backup' })
  await expect(applyMergeBtn).toBeDisabled()

  // Marcar confirmação habilita, mas trocar para Restaurar completo re-bloqueia a confirmação por segurança!
  await page.getByLabel(/Confirmo explicitamente que revisei a prévia/).check()
  await expect(applyMergeBtn).toBeEnabled()

  await page.getByLabel(/Restaurar completo/).check()
  const applyRestoreBtn = page.getByRole('button', { name: 'Confirmar e restaurar backup' })
  await expect(applyRestoreBtn).toBeDisabled()

  // 4) Confirma explicitamente restauração e verifica relatório final + preservação da engine
  await page.getByLabel(/Confirmo explicitamente que revisei a prévia/).check()
  await expect(applyRestoreBtn).toBeEnabled()
  await applyRestoreBtn.click()

  const applyReport = page.getByTestId('backup-apply-report')
  await expect(applyReport).toBeVisible()
  await expect(applyReport).toContainText('Aplicado (restore)')
  await expect(applyReport).toContainText('Engine local preservada')
  await expect(applyReport).toContainText('Snapshot .pre-restore.bak criado')
})
