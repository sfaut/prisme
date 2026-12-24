// Weight of `vue-i18n` in the bundle of the interface, and of one language loaded on demand
// (docs/roadmaps/I18N.md, step 0; docs/reference/PERFORMANCES.md, section 21).
//
// Builds, in a temporary folder, two entries with Vite: (a) a Vue application alone, (b) the same
// application with `vue-i18n`, its Vite plugin (messages precompiled, runtime only) and a language
// of KEYS messages inlined, the second one (German) loaded on demand. Prints the size of each chunk,
// raw and compressed, and the difference. Usage: node bench/i18n/run.mjs [KEYS]  (1,100 by default)

import { execFileSync } from 'node:child_process'
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'

const KEYS = Number(process.argv[2] ?? 1100)
const web = JSON.parse(readFileSync(new URL('../../web/package.json', import.meta.url), 'utf8'))
const dir = mkdtempSync(join(tmpdir(), 'prisme-i18n-'))
mkdirSync(join(dir, 'src', 'locales'), { recursive: true })
const write = (name, text) => writeFileSync(join(dir, name), text)

// Messages shaped like the interface's: two to nine words, a parameter on one in nine, a plural on one in forty.
const words =
  'Exécuter la requête sélectionnée dans la session ouverte avec le compte choisi pour cette base de données'.split(
    ' ',
  )
let yaml = ''
for (let i = 0; i < KEYS; i++) {
  const count = 2 + ((i * 7) % 8)
  let text = Array.from({ length: count }, (_, j) => words[(i + j * 3) % words.length]).join(' ')
  if (i % 9 === 0) text += ' {count}'
  if (i % 40 === 0) text = '{count} ligne | {count} lignes'
  yaml += `area${i % 14}_key${i}: "${text}"\n`
}
write('src/locales/fr.yaml', yaml)
write('src/locales/de.yaml', yaml.replaceAll('e', 'ë'))
write(
  'src/A.vue',
  '<template><p>{{ n }}</p></template><script setup>import { ref } from "vue"; const n = ref(1)</script>',
)
write(
  'src/B.vue',
  '<template><p>{{ t("area0_key0") }} {{ n(1234.5) }} {{ d(new Date()) }}</p></template><script setup>import { useI18n } from "vue-i18n"; const { t, n, d } = useI18n()</script>',
)
write(
  'src/a.js',
  'import { createApp } from "vue"; import A from "./A.vue"; createApp(A).mount("#app")',
)
write(
  'src/b.js',
  'import { createApp } from "vue"; import { createI18n } from "vue-i18n"; import B from "./B.vue"; import fr from "./locales/fr.yaml"; ' +
    'const lazy = { de: () => import("./locales/de.yaml") }; const i18n = createI18n({ legacy: false, locale: "fr", fallbackLocale: "fr", messages: { fr } }); ' +
    'window.load = async (l) => i18n.global.setLocaleMessage(l, (await lazy[l]()).default); createApp(B).use(i18n).mount("#app")',
)
for (const mode of ['a', 'b'])
  write(
    `index-${mode}.html`,
    `<!doctype html><div id="app"></div><script type="module" src="/src/${mode}.js"></script>`,
  )
write(
  'vite.config.js',
  `import { defineConfig } from 'vite'; import vue from '@vitejs/plugin-vue'; import i18n from '@intlify/unplugin-vue-i18n/vite'
export default defineConfig(({ mode }) => ({
  plugins: [vue(), ...(mode === 'b' ? [i18n({ include: 'src/locales/**', runtimeOnly: true, compositionOnly: true, fullInstall: false })] : [])],
  build: { outDir: 'dist-' + mode, rollupOptions: { input: 'index-' + mode + '.html' } },
}))`,
)
write('package.json', JSON.stringify({ name: 'probe', private: true, type: 'module' }))

const run = (args) =>
  execFileSync(process.platform === 'win32' ? 'npx.cmd' : 'npx', args, {
    cwd: dir,
    stdio: 'pipe',
    shell: process.platform === 'win32',
  })
const vue = web.dependencies.vue.replace('^', '')
execFileSync(
  process.platform === 'win32' ? 'npm.cmd' : 'npm',
  [
    'install',
    '--silent',
    `vue@${vue}`,
    'vue-i18n',
    'vite',
    '@vitejs/plugin-vue',
    '@intlify/unplugin-vue-i18n',
  ],
  { cwd: dir, stdio: 'pipe', shell: process.platform === 'win32' },
)
const versions = Object.fromEntries(
  ['vue', 'vue-i18n', 'vite', '@intlify/unplugin-vue-i18n'].map((name) => [
    name,
    JSON.parse(readFileSync(join(dir, 'node_modules', name, 'package.json'), 'utf8')).version,
  ]),
)
console.log('versions', JSON.stringify(versions), `keys=${KEYS}`)

const sizes = {}
for (const mode of ['a', 'b']) {
  run(['vite', 'build', '--mode', mode])
  const assets = join(dir, `dist-${mode}`, 'assets')
  for (const file of readdirSync(assets)) {
    const bytes = readFileSync(join(assets, file))
    const name = file.startsWith('de-')
      ? 'language loaded on demand (de)'
      : `${mode === 'a' ? 'application alone' : 'application with vue-i18n and the first language (fr)'}`
    sizes[name] = { raw: statSync(join(assets, file)).size, gzip: gzipSync(bytes).length }
  }
}
for (const [name, { raw, gzip }] of Object.entries(sizes))
  console.log(`${name}: ${(raw / 1000).toFixed(2)} kB, gzip ${(gzip / 1000).toFixed(2)} kB`)
const a = sizes['application alone']
const b = sizes['application with vue-i18n and the first language (fr)']
const l = sizes['language loaded on demand (de)']
console.log(
  `vue-i18n and the first language together: +${((b.raw - a.raw) / 1000).toFixed(2)} kB, gzip +${((b.gzip - a.gzip) / 1000).toFixed(2)} kB`,
)
console.log(
  `library alone (first language taken as large as the second): +${((b.raw - a.raw - l.raw) / 1000).toFixed(2)} kB, gzip +${((b.gzip - a.gzip - l.gzip) / 1000).toFixed(2)} kB`,
)
rmSync(dir, { recursive: true, force: true })
