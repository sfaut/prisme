/**
 * Rendering of the text cells (`docs/roadmaps/NOTEBOOK.md`, decision 16): the
 * HTML of a cell, from its Markdown or from its own HTML, without any
 * script, event handler nor form (`dompurify`). Markdown (`markdown.ts`) loses
 * the styles written in it too, as on GitHub: its look is that of the page. A
 * link opens in a tab of its own: the page of Prisme never leaves its notebook.
 */

import DOMPurify, { type Config } from 'dompurify'

import type { CellKind } from '@/api/generated/CellKind'

import { markdownHtml } from './markdown'

/**
 * Cleaning of the HTML of the cells, apart from any other use of the
 * library: its hook belongs to it alone.
 */
const purifier = DOMPurify(window)

purifier.addHook('afterSanitizeAttributes', (node) => {
  if (node.nodeName === 'A' && !node.getAttribute('href')?.startsWith('#')) {
    node.setAttribute('target', '_blank')
    node.setAttribute('rel', 'noopener noreferrer')
  }
})

/**
 * What each kind of text loses, besides its scripts.
 */
const CLEANING: Record<'markdown' | 'html', Config> = {
  // The anchors keep any name (`links`): in the shadow tree of the cell, none
  // hides a property of the page.
  markdown: { FORBID_TAGS: ['form', 'style'], FORBID_ATTR: ['style'], SANITIZE_DOM: false },
  // `FORCE_BODY` keeps a style written first, which the parser would move to
  // the head of the document, then lose.
  html: { FORBID_TAGS: ['form'], FORCE_BODY: true },
}

/**
 * HTML of a text cell, ready to be shown.
 *
 * @param kind What the text is: Markdown or HTML.
 * @param text Text of the cell.
 */
export function renderedHtml(kind: CellKind, text: string): string {
  return kind === 'markdown'
    ? purifier.sanitize(markdownHtml(text), CLEANING.markdown)
    : purifier.sanitize(text, CLEANING.html)
}
