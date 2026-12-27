/**
 * Last step of the build: gives the imports of the declarations their extension. The sources leave
 * it out, as Vite does; Node, and TypeScript when it follows Node (`moduleResolution: "nodenext"`),
 * would find no type behind them.
 */

import { existsSync, globSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

for (const file of globSync('dist/**/*.d.ts')) {
  const text = readFileSync(file, 'utf8')
  const whole = text.replace(/(from |import\()(['"])(\.[^'"]*)\2/g, (_, before, quote, path) => {
    const found = [path, `${path}/index`].find((one) =>
      existsSync(join(dirname(file), `${one}.d.ts`)),
    )
    if (found === undefined) throw new Error(`${file}: no declaration behind ${path}`)
    return `${before}${quote}${found}.js${quote}`
  })
  writeFileSync(file, whole)
}
