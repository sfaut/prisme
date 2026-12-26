/**
 * Rendering of the text cells (`docs/roadmaps/NOTEBOOK.md`, decision 16): the
 * HTML of a cell, from its Markdown or from its own HTML, without any
 * script. Markdown shows the HTML written in it as text; HTML loses its
 * scripts, its event handlers and its forms (`dompurify`). A link opens in a
 * tab of its own: the page of Prisme never leaves its notebook.
 */

import DOMPurify from 'dompurify'
import MarkdownIt from 'markdown-it'

import type { CellKind } from '@/api/generated/CellKind'

const markdown = new MarkdownIt({ html: false, linkify: true })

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
 * HTML of a text cell, ready to be shown.
 *
 * @param kind What the text is: Markdown or HTML.
 * @param text Text of the cell.
 */
export function renderedHtml(kind: CellKind, text: string): string {
  const html = kind === 'markdown' ? markdown.render(text) : text
  // `FORCE_BODY` keeps a style written first, which the parser would move to
  // the head of the document, then lose.
  return purifier.sanitize(html, { FORCE_BODY: true, FORBID_TAGS: ['form'] })
}
