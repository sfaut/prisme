import { defineConfig } from 'vite'

// The single file, `dist/abscisse.js`: a module that needs nothing else, D3 inside, for a page that
// loads it from a CDN. The licenses of what it holds go with it. Built after the other entries.
export default defineConfig({
  build: {
    target: 'es2023',
    emptyOutDir: false,
    license: { fileName: 'abscisse.licenses.md' },
    lib: { entry: 'src/single.ts', formats: ['es'], fileName: () => 'abscisse.js' },
    rolldownOptions: {
      // Vite keeps the spaces of a module: here nobody builds it again.
      output: {
        minify: true,
        postBanner:
          '/*! Abscisse | MIT, Sébastien Faut | Holds modules of D3 (ISC, BSD-3-Clause): abscisse.licenses.md */',
      },
    },
  },
})
