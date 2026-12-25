import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent } from 'vue'

import type { ExportInfo } from '@/api/generated/ExportInfo'
import type { ExportRequest } from '@/api/generated/ExportRequest'

import { useFullExport } from '../fullExport'

const startExport = vi.fn<(requested: ExportRequest) => Promise<ExportInfo>>()

vi.mock('@/api/exports', () => ({
  startExport: (requested: ExportRequest) => startExport(requested),
  listExports: async () => ({
    exports: [],
    orphans: { count: 0, bytes: 0 },
  }),
}))

beforeEach(() => setActivePinia(createPinia()))

describe('useFullExport', () => {
  it('runs the query again where the document is when the export starts', async () => {
    startExport.mockRejectedValue(new Error('Serveur Prisme injoignable.'))
    let namespace = ['shop']
    let exportFull!: ReturnType<typeof useFullExport>
    mount(
      defineComponent({
        setup() {
          exportFull = useFullExport(() => ({ connection_id: 7, namespace, editor_id: 2 }))
          return () => null
        },
      }),
    )
    namespace = ['sales']
    // Refused: the message tells it, nothing is thrown.
    await exportFull({ sql: 'SELECT 1', columns: [0, 1], name: 'r.csv', expected_rows: 3 })
    expect(startExport).toHaveBeenCalledWith({
      connection_id: 7,
      namespace: ['sales'],
      editor_id: 2,
      sql: 'SELECT 1',
      columns: [0, 1],
      name: 'r.csv',
      expected_rows: 3,
    })
  })
})
