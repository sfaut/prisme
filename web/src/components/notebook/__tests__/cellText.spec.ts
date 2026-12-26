import { describe, expect, it } from 'vitest'

import { cellNameRefusal } from '../cellName'
import { renderedHtml } from '../cellRendering'

describe('cellNameRefusal', () => {
  it('refuses the name of another cell, case ignored, and that of a result being received', () => {
    expect(cellNameRefusal('Clients', ['clients'])).toContain('« clients »')
    expect(cellNameRefusal('ventes (Partial) ', [])).toContain('(partial)')
    expect(cellNameRefusal('ventes', ['clients'])).toBeNull()
    expect(cellNameRefusal('ventes(partial)', [])).toBeNull()
  })
})

describe('renderedHtml', () => {
  it('writes Markdown, its HTML shown as text', () => {
    expect(renderedHtml('markdown', '# Ventes\n\n**1** <b>x</b>')).toBe(
      '<h1>Ventes</h1>\n<p><strong>1</strong> &lt;b&gt;x&lt;/b&gt;</p>\n',
    )
    expect(renderedHtml('markdown', '| a |\n|---|\n| 1 |')).toContain('<table>')
  })

  it('removes every script of the HTML, and keeps its styles', () => {
    const html = renderedHtml(
      'html',
      '<style>p{color:red}</style><p onclick="x()">a</p><script>x()</script>' +
        '<img src="a" onerror="x()"><a href="javascript:x()">b</a><form action="/x"><i>c</i></form>',
    )
    expect(html).toContain('<style>p{color:red}</style>')
    expect(html).not.toMatch(/script|onclick|onerror|<form/)
    expect(html).toContain('<i>c</i>')
  })

  it('opens the links in a tab of their own, those of the cell apart', () => {
    expect(renderedHtml('markdown', '[a](https://a.fr)')).toContain('target="_blank"')
    expect(renderedHtml('html', '<a href="#b">a</a>')).not.toContain('target')
  })
})
