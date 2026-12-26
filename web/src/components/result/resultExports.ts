/**
 * Exports of a result, offered by its menu: the selection of the grid, or the
 * whole displayed result, as CSV (`csv.ts`), as a CTE (`cte.ts`) or as an `IN`
 * clause (`inClause.ts`), and the full result, which the server writes. The
 * files and the clipboard are handled here; what touches the document that
 * holds the result (writing in its text, running the query again) is asked of
 * it (`ExportActions`): an editor, or a cell of a notebook.
 */

import {
  ClipboardCopy,
  Database,
  DatabaseZap,
  FileCode,
  FileSpreadsheet,
  TextCursorInput,
} from '@lucide/vue'
import { type Ref, computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { fetchDialectSyntax } from '@/api/dialectSyntax'
import { errorMessage } from '@/api/errorMessage'
import { CTE_FLAVORS, FLAVORS } from '@/api/flavors'
import type { Flavor } from '@/api/generated/Flavor'
import type { SourceInfo } from '@/api/generated/SourceInfo'
import { formatRowCount, resultLabel } from '@/api/querySession/labels'
import type { shownResult } from '@/api/querySession/selectors'
import type { QueryTab } from '@/api/querySession/state'
import { versionAtLeast } from '@/components/navigator/indexOperations'
import type { MenuGroup, MenuItem } from '@/components/ui/menuItem'
import { notify } from '@/components/ui/toasts'
import type { Tooltip } from '@/components/ui/tooltip'
import { downloadName, saveBlob } from '@/utils/download'

import { SQL_TYPE, cteStatement, cteText } from './cte'
import { csvBlob, duplicateNames } from './csv'
import type { FullExport } from './fullExport'
import { inClause } from './inClause'
import type ResultGrid from './ResultGrid.vue'
import { frameIsFull } from './resultGrid'

/**
 * What the exports read of the server of a result.
 */
export type ResultServer = Pick<
  SourceInfo,
  'flavor' | 'version' | 'ansi_quotes' | 'no_backslash_escapes'
>

/**
 * Result to export.
 */
export interface ExportSource {
  /**
   * Tab of the query.
   */
  tab: QueryTab
  /**
   * Server of the document, `null` until its session is ready: its flavor,
   * its version and its modes write the CTE.
   */
  server: ResultServer | null
  /**
   * Width of an indentation level, in spaces.
   */
  indentSize: number
}

/**
 * What the exports ask of the document that holds the result: an editor.
 */
export interface ExportActions {
  /**
   * Writes a CTE in the text, in the dialect of the server.
   */
  insertCte: (query: string) => void
  /**
   * Writes an `IN` clause at the cursor of the text.
   */
  insertIn: (clause: string) => void
  /**
   * Starts the export of the full result.
   */
  exportFull: (requested: FullExport) => void
}

/**
 * Exports of a result, and the menu that offers them.
 *
 * @param source Result, with the server and the indentation of its document.
 * @param shown Displayed result (`shownResult`).
 * @param grid Grid that shows it, `null` without one.
 * @param actions
 *     What the document does; `null` for a cell of a notebook, whose menu
 *     offers neither to write in the text of an editor, nor the full result:
 *     the grid of a cell holds every row.
 * @returns The choices of the export menu, grouped by destination.
 */
export function useResultExports(
  source: Readonly<ExportSource>,
  shown: Readonly<Ref<ReturnType<typeof shownResult>>>,
  grid: Readonly<Ref<InstanceType<typeof ResultGrid> | null>>,
  actions: ExportActions | null,
) {
  const { t } = useI18n()

  /**
   * Name of the downloaded files, before their date: that of the tab.
   */
  const fileLabel = computed(() => source.tab.name ?? resultLabel(source.tab.number))

  /**
   * What each dialect of the CTE reads, in the tooltip of its choice.
   */
  const CTE_HINTS: Record<Flavor, () => Tooltip> = {
    mysql: () => ({
      title: t('result.cte.mysql.title'),
      description: t('result.cte.mysql.description'),
    }),
    mariadb: () => valuesHint('MariaDB'),
    postgresql: () => valuesHint('PostgreSQL'),
    clickhouse: () => valuesHint('ClickHouse'),
    sqlite: () => valuesHint('SQLite'),
    duckdb: () => valuesHint('DuckDB'),
  }

  /**
   * Tooltip of a dialect that reads `VALUES (…)`.
   *
   * @param engine Name of the engine that reads it.
   */
  function valuesHint(engine: string): Tooltip {
    return {
      title: t('result.cte.values.title'),
      description: t('result.cte.read_by', { engine }),
    }
  }

  /**
   * Does the interface write the CTE of the dialect of the editor's server,
   * and the `IN` clause, whose literals are those of the CTE?
   */
  const writesOwnCte = computed(
    () => source.server !== null && FLAVORS[source.server.flavor].cte !== null,
  )

  /**
   * Does the server of the editor read the CTE of its own dialect? MySQL reads
   * `VALUES ROW (…)` from 8.0.19.
   */
  const readsCte = computed(() => {
    const syntax = source.server === null ? null : FLAVORS[source.server.flavor].cte
    if (source.server === null || syntax === null) {
      return false
    }
    return syntax.readSince === null || versionAtLeast(source.server.version, syntax.readSince)
  })

  /**
   * Choices of the export menu, drawn by the document right of the result tabs,
   * grouped by destination. In a file: the CSV first, whose label says what it
   * holds, so that a forgotten selection shows; it waits for the end of the
   * query. Then the CTE, for each dialect (that of the editor's server first),
   * and the full result. In the clipboard: the CTE, for each dialect. In the
   * editor: the CTE, in the dialect of its server. The dialects are those whose
   * CTE the interface writes (`CTE_FLAVORS`). The CTE needs a row and the
   * session. In the clipboard and in the editor, the selection as an `IN`
   * clause too, in the dialect of the editor's server, inactive without a
   * selection or with a malformed one.
   */
  const exportGroups = computed<MenuGroup[]>(() => {
    const size = grid.value?.selectedSize ?? null
    const kept = grid.value?.keptCount ?? 0
    const label =
      size === null
        ? t('result.menu.csv_shown', { rows: formatRowCount(kept, null) })
        : t('result.menu.csv_selection', {
            rows: formatRowCount(size.rows, null),
            columns: t('result.menu.columns', { count: size.columns }, size.columns),
          })
    const cteFileLabel =
      size === null ? t('result.menu.cte_file_shown') : t('result.menu.cte_file_selection')
    const cteLabel = size === null ? t('result.menu.cte_shown') : t('result.menu.cte_selection')
    const cteOff = !source.tab.done || source.server === null || (size?.rows ?? kept) === 0
    const own = source.server?.flavor
    const flavors: Flavor[] =
      own === undefined || !CTE_FLAVORS.includes(own)
        ? CTE_FLAVORS
        : [own, ...CTE_FLAVORS.filter((flavor) => flavor !== own)]
    const dialects = (action: (flavor: Flavor) => Promise<void>): MenuItem[] =>
      flavors.map((flavor) => ({
        label: FLAVORS[flavor].name,
        icon: Database,
        hint: CTE_HINTS[flavor](),
        onSelect: () => void action(flavor),
      }))
    const server = source.server
    const inReason: Tooltip | null =
      size === null
        ? { title: t('result.menu.in_select_columns') }
        : grid.value?.selectedFull
          ? null
          : {
              title: t('result.menu.in_malformed'),
              description: t('result.menu.in_malformed_description'),
            }
    const inOff = inReason !== null || !writesOwnCte.value
    const groups: MenuGroup[] = [
      {
        label: t('result.menu.file'),
        items: [
          {
            label,
            icon: FileSpreadsheet,
            disabled: !source.tab.done,
            onSelect: () => void downloadCsv(),
          },
          {
            label: cteFileLabel,
            icon: FileCode,
            disabled: cteOff,
            items: dialects(downloadCte),
          },
          ...(actions === null
            ? []
            : [
                {
                  label: t('result.menu.full_csv'),
                  icon: DatabaseZap,
                  hint: {
                    title: t('result.menu.full_csv_title'),
                    description: t('result.menu.full_csv_description'),
                  },
                  onSelect: exportFull,
                },
              ]),
        ],
      },
      {
        label: t('result.menu.clipboard'),
        items: [
          {
            label: cteLabel,
            icon: ClipboardCopy,
            disabled: cteOff,
            items: dialects(copyCte),
          },
          {
            label: t('result.menu.in_clause'),
            icon: ClipboardCopy,
            disabled: inOff,
            hint: inReason ?? {
              title: t('result.menu.in_copy_title'),
              description: t('result.menu.in_copy_description'),
            },
            onSelect: () => void copyIn(),
          },
        ],
      },
    ]
    if (actions !== null) {
      groups.push({
        label: t('panel.panel.editor'),
        items: [
          {
            label: cteLabel,
            icon: TextCursorInput,
            disabled: cteOff || !readsCte.value,
            hint:
              server !== null && !writesOwnCte.value
                ? { title: t('result.cte.soon', { engine: FLAVORS[server.flavor].name }) }
                : server !== null && !readsCte.value
                  ? {
                      title: t('result.cte.unavailable', { version: server.version }),
                      description: t('result.cte.unavailable_description'),
                    }
                  : {
                      title: t('result.cte.insert.title'),
                      description: t('result.cte.insert.description'),
                    },
            onSelect: () => void insertCte(),
          },
          {
            label: t('result.menu.in_clause'),
            icon: TextCursorInput,
            disabled: inOff,
            hint: inReason ?? {
              title: t('result.menu.in_insert_title'),
              description: t('result.menu.in_insert_description'),
            },
            onSelect: () => void insertIn(),
          },
        ],
      })
    }
    return groups
  })

  /**
   * Names shared by several displayed columns, refused by a download: they
   * could not be told apart in the file.
   *
   * @param fields Index of each downloaded column in the result.
   */
  function sharedNames(fields: number[]): string[] {
    const columns = shown.value?.columns ?? []
    return duplicateNames(fields.map((field) => columns[field] ?? ''))
  }

  /**
   * Downloads the selection, or the displayed result, as CSV. Columns sharing a
   * name refuse the download: they could not be told apart in the file.
   */
  async function downloadCsv(): Promise<void> {
    const result = shown.value
    if (result === null || grid.value === null) {
      return
    }
    const frame = await grid.value.exportFrame()
    const duplicates = sharedNames(frame.fields)
    if (duplicates.length > 0) {
      notify(t('result.notify.download_refused', { names: duplicates.join(', ') }), 'error')
      return
    }
    const blob = await csvBlob(frame, result.rows, result.columns, result.columnTypes)
    saveBlob(blob, downloadName(fileLabel.value, 'csv'))
    notify(t('result.notify.csv_downloaded', { rows: formatRowCount(frame.rows.length, null) }))
  }

  /**
   * Writes the selection, or the displayed result, as a CTE (`cte.ts`), in the
   * modes of the editor's session. Columns sharing a name, or a discontinuous
   * selection, refuse it: the names of a CTE must differ, and an unselected
   * cell has no value to write.
   *
   * @param flavor Dialect written.
   * @returns
   *     The CTE, without its separator, and its number of rows; `null` if
   *     refused.
   */
  async function cteOf(flavor: Flavor): Promise<{ query: string; rows: number } | null> {
    const result = shown.value
    const server = source.server
    if (result === null || grid.value === null || server === null) {
      return null
    }
    const frame = await grid.value.exportFrame()
    const duplicates = sharedNames(frame.fields)
    if (duplicates.length > 0) {
      notify(t('result.notify.cte_duplicates', { names: duplicates.join(', ') }), 'error')
      return null
    }
    if (!frameIsFull(frame)) {
      notify(t('result.notify.cte_discontinuous'), 'error')
      return null
    }
    const own = flavor === server.flavor
    const keywords = await fetchDialectSyntax(flavor, own ? server.version : null)
    // The dialect of the editor follows the modes of its session; another one
    // is read as by default (double quotes and backslashes of its lexical
    // rules), its server being unknown.
    const { lexical } = keywords
    const query = await cteText(frame, result.rows, result.columns, result.columnTypes, {
      flavor,
      source: server.flavor,
      ansiQuotes: own ? server.ansi_quotes : !lexical.double_quoted_strings,
      backslashEscapes: own ? !server.no_backslash_escapes : lexical.backslash_escapes,
      reserved: new Set(keywords.reserved),
      unicodeNames: lexical.unicode_names,
      indentSize: source.indentSize,
    })
    return { query, rows: frame.rows.length }
  }

  /**
   * Downloads the CTE of the selection, or of the displayed result, as a
   * `.sql` file.
   *
   * @param flavor Dialect written.
   */
  async function downloadCte(flavor: Flavor): Promise<void> {
    try {
      const cte = await cteOf(flavor)
      if (cte === null) {
        return
      }
      const blob = new Blob([`${cteStatement(cte.query, ';')}\n`], { type: SQL_TYPE })
      saveBlob(blob, downloadName(fileLabel.value, 'sql'))
      notify(
        t('result.notify.cte_downloaded', {
          engine: FLAVORS[flavor].name,
          rows: formatRowCount(cte.rows, null),
        }),
      )
    } catch (failure) {
      notify(errorMessage(failure), 'error')
    }
  }

  /**
   * Copies the CTE of the selection, or of the displayed result, to the
   * clipboard.
   *
   * @param flavor Dialect written.
   */
  async function copyCte(flavor: Flavor): Promise<void> {
    try {
      const cte = await cteOf(flavor)
      if (cte === null) {
        return
      }
      await navigator.clipboard.writeText(`${cteStatement(cte.query, ';')}\n`)
      notify(
        t('result.notify.cte_copied', {
          engine: FLAVORS[flavor].name,
          rows: formatRowCount(cte.rows, null),
        }),
      )
    } catch (failure) {
      notify(errorMessage(failure), 'error')
    }
  }

  /**
   * Hands the CTE of the selection, or of the displayed result, to the
   * document, which writes it in its text, in the dialect of its server.
   */
  async function insertCte(): Promise<void> {
    if (source.server === null) {
      return
    }
    try {
      const cte = await cteOf(source.server.flavor)
      if (cte !== null) {
        actions?.insertCte(cte.query)
      }
    } catch (failure) {
      notify(errorMessage(failure), 'error')
    }
  }

  /**
   * Writes the selection as an `IN` clause (`inClause.ts`), in the dialect and
   * the modes of the editor's session. A selection of NULL values alone
   * refuses it: an `IN` needs a value.
   *
   * @returns The clause; `null` if refused.
   */
  async function inOf(): Promise<string | null> {
    const result = shown.value
    const server = source.server
    if (result === null || grid.value === null || server === null || !grid.value.selectedFull) {
      return null
    }
    const frame = await grid.value.exportFrame()
    const clause = await inClause(frame, result.rows, result.columnTypes, {
      flavor: server.flavor,
      source: server.flavor,
      backslashEscapes: !server.no_backslash_escapes,
      indentSize: source.indentSize,
    })
    if (clause === null) {
      notify(t('result.notify.in_null_only'), 'error')
    }
    return clause
  }

  /**
   * Copies the selection as an `IN` clause to the clipboard.
   */
  async function copyIn(): Promise<void> {
    try {
      const clause = await inOf()
      if (clause !== null) {
        await navigator.clipboard.writeText(clause)
        notify(t('result.notify.in_copied'))
      }
    } catch (failure) {
      notify(errorMessage(failure), 'error')
    }
  }

  /**
   * Hands the selection as an `IN` clause to the document, which writes it at
   * the cursor of its text.
   */
  async function insertIn(): Promise<void> {
    try {
      const clause = await inOf()
      if (clause !== null) {
        actions?.insertIn(clause)
      }
    } catch (failure) {
      notify(errorMessage(failure), 'error')
    }
  }

  /**
   * Exports the full result, its columns in the displayed order. The total is
   * known in advance when the displayed result is complete: ended without
   * error, and not cut by the limit of Prisme.
   */
  function exportFull(): void {
    const result = shown.value
    if (result === null || grid.value === null) {
      return
    }
    const columns = [...grid.value.order]
    const duplicates = sharedNames(columns)
    if (duplicates.length > 0) {
      notify(t('result.notify.export_duplicates', { names: duplicates.join(', ') }), 'error')
      return
    }
    const complete = source.tab.done && source.tab.error === null && !result.truncated
    const name = downloadName(fileLabel.value, 'csv')
    actions?.exportFull({
      sql: source.tab.sql,
      columns,
      name,
      expected_rows: complete ? result.rowCount : undefined,
    })
  }

  return { exportGroups }
}
