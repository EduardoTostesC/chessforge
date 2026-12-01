#!/usr/bin/env node
/**
 * Gera o SBOM CycloneDX 1.5 oficial do ChessForge combinando `cargo metadata --locked`
 * e `package-lock.json`, auditando todas as licenças (confirmando 0 dependências GPL/AGPL).
 */
import { execSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'

const outputPath = process.argv[2] || 'sbom/chessforge-sbom.cdx.json'
const pkg = JSON.parse(readFileSync('package.json', 'utf8'))
const npmLock = JSON.parse(readFileSync('package-lock.json', 'utf8'))

const cargoMetaRaw = execSync(
  'cargo metadata --manifest-path src-tauri/Cargo.toml --locked --format-version 1',
  { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 },
)
const cargoMeta = JSON.parse(cargoMetaRaw)

const components = []
const gplRuntime = []
const licenseSummary = new Map()

let rustCount = 0
for (const p of cargoMeta.packages) {
  if (p.name === 'chessforge') continue
  rustCount += 1
  const lic = p.license || 'NOASSERTION'
  licenseSummary.set(lic, (licenseSummary.get(lic) || 0) + 1)
  if (/\b(A?GPL)\b/i.test(lic)) {
    gplRuntime.push(`cargo:${p.name}@${p.version} [${lic}]`)
  }
  components.push({
    type: 'library',
    name: p.name,
    version: p.version,
    purl: `pkg:cargo/${p.name}@${p.version}`,
    licenses: [{ expression: lic }],
    scope: 'required',
  })
}

let npmCount = 0
for (const [key, val] of Object.entries(npmLock.packages || {})) {
  if (!key) continue
  npmCount += 1
  const parts = key.split('node_modules/')
  const name = parts[parts.length - 1]
  const version = val.version || '0.0.0'
  const lic = val.license || 'NOASSERTION'
  const isDev = Boolean(val.dev)
  if (!isDev) {
    licenseSummary.set(lic, (licenseSummary.get(lic) || 0) + 1)
    if (/\b(A?GPL)\b/i.test(lic)) {
      gplRuntime.push(`npm:${name}@${version} [${lic}]`)
    }
  }
  components.push({
    type: 'library',
    name,
    version,
    purl: `pkg:npm/${name}@${version}`,
    licenses: [{ expression: lic }],
    scope: isDev ? 'optional' : 'required',
  })
}

const sbom = {
  bomFormat: 'CycloneDX',
  specVersion: '1.5',
  version: 1,
  metadata: {
    timestamp: new Date().toISOString(),
    component: {
      type: 'application',
      name: 'ChessForge',
      version: pkg.version,
      description:
        'Estúdio local-first de análise, repertório, academia, treinamento adaptativo e preparação competitiva de xadrez (Windows x64 e Android)',
    },
  },
  components,
}

mkdirSync(dirname(outputPath), { recursive: true })
writeFileSync(outputPath, `${JSON.stringify(sbom, null, 2)}\n`, 'utf8')

console.log(
  `SBOM CycloneDX 1.5 gravado em ${outputPath}: ${rustCount} crates Rust + ${npmCount} pacotes npm = ${components.length} componentes.`,
)
console.log(`Ocorrências GPL/AGPL em dependências de runtime: ${gplRuntime.length}`)
if (gplRuntime.length > 0) {
  console.error('GPL/AGPL detectado:', gplRuntime.join(', '))
  process.exit(2)
}
const sortedLicenses = [...licenseSummary.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12)
console.log('Principais licenças de runtime:', sortedLicenses.map(([k, v]) => `${k}=${v}`).join(' | '))
