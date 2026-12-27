import { fileURLToPath } from 'node:url'

import { defineConfig } from 'vite'

/**
 * Address of a source file, for the names under which an application imports the library.
 *
 * @param path Path from this folder.
 */
const source = (path: string) => fileURLToPath(new URL(path, import.meta.url))

// The examples, served from the sources: `npm run examples`.
export default defineConfig({
  root: source('./examples'),
  base: './',
  resolve: {
    alias: [
      { find: 'abscisse/element', replacement: source('./src/element.ts') },
      { find: 'abscisse', replacement: source('./src/index.ts') },
    ],
  },
  build: { outDir: source('./dist/examples'), emptyOutDir: true },
})
