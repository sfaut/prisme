/**
 * Full export of a result, started by a document: the server runs the query
 * again, on the connection and the namespace of the document, and writes a
 * CSV file that the exports manager follows (`stores/exports.ts`). The view
 * of the result (`ResultView.vue`) gives the query and its columns, the
 * document gives where to run it.
 */

import { useI18n } from 'vue-i18n'

import { errorMessage } from '@/api/errorMessage'
import type { ExportRequest } from '@/api/generated/ExportRequest'
import { notify } from '@/components/ui/toasts'
import { useExportsStore } from '@/stores/exports'

/**
 * What the view of a result asks to export.
 */
export type FullExport = Pick<ExportRequest, 'sql' | 'columns' | 'name' | 'expected_rows'>

/**
 * Where the query runs: connection, namespace, and document whose console
 * receives it.
 */
export type ExportOrigin = Pick<ExportRequest, 'connection_id' | 'namespace' | 'editor_id'>

/**
 * Start of a full export, whose outcome shows in a message.
 *
 * @param origin Where the query runs, read when an export starts.
 */
export function useFullExport(origin: () => ExportOrigin) {
  const { t } = useI18n()
  const exports = useExportsStore()

  return async (requested: FullExport): Promise<void> => {
    try {
      await exports.begin({ ...origin(), ...requested })
      notify(t('result.notify.export_started', { name: requested.name }))
    } catch (failure) {
      notify(errorMessage(failure), 'error')
    }
  }
}
