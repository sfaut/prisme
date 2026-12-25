import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'

import type { OpenDocument } from '@/api/generated/OpenDocument'

import { useDocumentsStore } from '../documents'
import { useEditorDisplaysStore } from '../editorDisplays'
import { useEditorsStore } from '../editors'
import { useUserDisplayStore } from '../userDisplay'

/**
 * Open documents of the server, in the order of the tabs.
 */
let open: OpenDocument[] = []

/**
 * Editor of the server.
 *
 * @param id Id of the editor.
 */
function editor(id: number): OpenDocument {
  return {
    kind: 'editor',
    id,
    name: `Editor ${id}`,
    connection_id: null,
    sql: '',
    display: null,
    saved: false,
  }
}

/**
 * Requests sent so far, as "METHOD path".
 */
function calls(): string[] {
  return vi.mocked(fetch).mock.calls.map(([path, init]) => `${init!.method} ${String(path)}`)
}

beforeEach(() => {
  setActivePinia(createPinia())
  open = [editor(1), editor(2), editor(3)]
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string, init: RequestInit) => {
      if (init.method === 'GET') {
        return new Response(JSON.stringify(open))
      }
      if (path === '/api/editors') {
        return new Response(JSON.stringify(editor(9)))
      }
      return new Response(null, { status: 204 })
    }),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('loading the documents', () => {
  it('shows the document shown last, or else the first one', async () => {
    const documents = useDocumentsStore()
    useUserDisplayStore().display.active_document = 2
    await documents.load()
    expect(documents.active?.name).toBe('Editor 2')

    useUserDisplayStore().display.active_document = 7
    await documents.load()
    expect(documents.activeId).toBe(1)
    expect(useUserDisplayStore().display.active_document).toBe(1)
  })

  it('creates an editor when no document is open', async () => {
    open = []
    const documents = useDocumentsStore()
    await documents.load()
    expect(documents.documents.map((entry) => entry.id)).toEqual([9])
    expect(documents.activeId).toBe(9)
  })
})

describe('closing a document', () => {
  it('saves the text and the display of an editor before closing it', async () => {
    const documents = useDocumentsStore()
    await documents.load()
    useEditorsStore().setSql(1, 'SELECT 1')
    useEditorDisplaysStore().displayOf(1).panels.navigator.size = 320
    await nextTick()

    await documents.close(1)

    const closing = calls().indexOf('DELETE /api/documents/1')
    for (const saved of ['PUT /api/editors/1', 'PUT /api/editors/1/display']) {
      expect(calls()).toContain(saved)
      expect(calls().indexOf(saved)).toBeLessThan(closing)
    }
  })

  it('activates its neighbour, and an empty editor takes the place of the last one', async () => {
    const documents = useDocumentsStore()
    await documents.load()
    documents.activate(2)
    await documents.close(2)
    expect(documents.activeId).toBe(3)
    await documents.close(3)
    expect(documents.activeId).toBe(1)
    await documents.close(1)
    expect(documents.documents.map((entry) => entry.id)).toEqual([9])
  })
})

describe('showing a document of the library', () => {
  it('activates an open one, and reopens a closed one after the others', async () => {
    const documents = useDocumentsStore()
    await documents.load()
    await documents.show(3)
    expect(documents.activeId).toBe(3)
    expect(calls()).toEqual(['GET /api/documents'])

    open = [...open, editor(4)]
    await documents.show(4)
    expect(calls()).toContain('POST /api/documents/4/reopen')
    expect(documents.documents.map((entry) => entry.id)).toEqual([1, 2, 3, 4])
    expect(documents.activeId).toBe(4)
  })
})
