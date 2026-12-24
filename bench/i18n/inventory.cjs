// Inventory of the texts written in the interface (bench/i18n, docs/roadmaps/I18N.md, step 0):
// template text nodes, text attributes,
// and string literals of the scripts that look like prose. Usage: node bench/i18n/inventory.cjs web
const path = require('path')
const fs = require('fs')
const { createRequire } = require('module')

const web = path.resolve(process.argv[2])
const req = createRequire(path.join(web, 'package.json'))
const sfc = req('@vue/compiler-sfc')
const dom = req('@vue/compiler-dom')
const ts = req('typescript')

const TEXT_ATTRS = new Set([
  'title',
  'aria-label',
  'placeholder',
  'label',
  'alt',
  'aria-description',
  'description',
])
const hasLetters = (s) => /[A-Za-zÀ-ÿ]{2,}/.test(s)
const walk = (dir) =>
  fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(dir, e.name)
    if (e.isDirectory()) return e.name === '__tests__' || e.name === 'generated' ? [] : walk(p)
    return /\.(vue|ts)$/.test(e.name) && !/\.(spec|d)\.ts$/.test(e.name) ? [p] : []
  })

// A string literal that reads as prose: accents, or several words, or a capital then lower case with a space.
const prose = (s) => {
  const t = s.trim()
  if (!hasLetters(t)) return false
  if (/^[a-z0-9_.:\-/#@%]+$/i.test(t) && !/[À-ÿ]/.test(t)) return false // identifiers, classes, paths
  if (/^(M|L|C|H|V|Z|a-z)[0-9 .,-]+$/.test(t)) return false
  return /[À-ÿ’]/.test(t) || /\S+\s+\S+/.test(t)
}

const scriptTexts = (code, lang) => {
  const out = []
  const source = ts.createSourceFile(
    'x.ts',
    code,
    ts.ScriptTarget.Latest,
    true,
    lang === 'tsx' ? ts.ScriptKind.TSX : ts.ScriptKind.TS,
  )
  const visit = (n) => {
    if (ts.isImportDeclaration(n) || ts.isTypeNode(n)) return
    if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) {
      const p = n.parent
      const inImport = p && (ts.isImportDeclaration(p) || ts.isExportDeclaration(p))
      if (
        !inImport &&
        prose(n.text) &&
        !/\b(flex|grid|items-|gap-|px-|py-|bg-|text-|border|rounded|size-|h-|w-)\b/.test(n.text)
      )
        out.push(n.text)
    } else if (ts.isTemplateExpression(n)) {
      const head = n.head.text + n.templateSpans.map((s) => s.literal.text).join(' ')
      if (
        prose(head) &&
        !/\b(flex|grid|items-|gap-|px-|py-|bg-|text-|border|rounded|size-|h-|w-)\b/.test(head)
      )
        out.push(head)
    }
    ts.forEachChild(n, visit)
  }
  visit(source)
  return out
}

const rows = new Map()
const add = (area, kind, n = 1) => {
  const r = rows.get(area) ?? { template: 0, attrs: 0, script: 0, files: 0 }
  r[kind] += n
  rows.set(area, r)
}
const areaOf = (file) => {
  const rel = path.relative(path.join(web, 'src'), file).replace(/\\/g, '/')
  const parts = rel.split('/')
  if (parts[0] === 'components') return `components/${parts[1]}`
  return parts[0] === 'App.vue' || parts[0] === 'main.ts'
    ? 'root'
    : parts[0] === 'utils'
      ? 'utils'
      : parts
          .slice(0, 2)
          .join('/')
          .replace(/\.\w+$/, '')
}

for (const file of walk(path.join(web, 'src'))) {
  const area = areaOf(file)
  const code = fs.readFileSync(file, 'utf8')
  const r = rows.get(area) ?? { template: 0, attrs: 0, script: 0, files: 0 }
  r.files++
  rows.set(area, r)
  if (file.endsWith('.vue')) {
    const { descriptor } = sfc.parse(code)
    if (descriptor.template) {
      const ast = dom.parse(descriptor.template.content)
      const visit = (n) => {
        if (n.type === 2 && hasLetters(n.content.trim())) add(area, 'template')
        if (n.type === 1) {
          for (const p of n.props) {
            if (p.type === 6 && TEXT_ATTRS.has(p.name) && p.value && hasLetters(p.value.content))
              add(area, 'attrs')
            if (
              p.type === 7 &&
              p.arg?.content &&
              TEXT_ATTRS.has(p.arg.content) &&
              p.exp?.content &&
              /^['"`][^'"`]*[A-Za-zÀ-ÿ]{2,}/.test(p.exp.content)
            )
              add(area, 'attrs')
          }
        }
        if (n.children) for (const c of n.children) if (typeof c === 'object') visit(c)
      }
      visit(ast)
    }
    for (const block of [descriptor.script, descriptor.scriptSetup])
      if (block) add(area, 'script', scriptTexts(block.content, block.lang).length)
  } else {
    add(area, 'script', scriptTexts(code, 'ts').length)
  }
}

let total = { template: 0, attrs: 0, script: 0, files: 0 }
const lines = [...rows.entries()].sort((a, b) => a[0].localeCompare(b[0]))
console.log('area\tfiles\ttemplate\tattrs\tscript\ttotal')
for (const [area, r] of lines) {
  console.log(
    `${area}\t${r.files}\t${r.template}\t${r.attrs}\t${r.script}\t${r.template + r.attrs + r.script}`,
  )
  for (const k of Object.keys(total)) total[k] += r[k]
}
console.log(
  `TOTAL\t${total.files}\t${total.template}\t${total.attrs}\t${total.script}\t${total.template + total.attrs + total.script}`,
)
