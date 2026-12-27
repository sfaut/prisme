import { defineConfig } from 'vitest/config'

// The three entries, as modules: the core, the Vue component, the HTML element. The dependencies
// stay outside: the application that uses the library bundles them once.
export default defineConfig({
  build: {
    target: 'es2023',
    lib: {
      entry: { index: 'src/index.ts', vue: 'src/vue.ts', element: 'src/element.ts' },
      formats: ['es'],
    },
    rolldownOptions: { external: [/^d3-/, 'vue'] },
  },
  test: { environment: 'jsdom', maxWorkers: 4 },
})
