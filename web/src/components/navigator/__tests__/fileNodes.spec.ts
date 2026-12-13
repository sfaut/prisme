import { describe, expect, it } from 'vitest'

import type { ConnectionFiles } from '@/stores/folderFiles'

import { filesFolder, filesKeyTarget } from '../fileNodes'
import type { NavigatorNode } from '../navigatorNodes'

/**
 * Files of a connection whose allowed folder `D:\data` holds a subfolder,
 * a CSV file whose columns were read, an Excel file and a database.
 */
const FILES: ConnectionFiles = {
  root: {
    folders: ['D:\\data'],
    missing_extensions: [{ format: 'excel', extension: 'excel' }],
  },
  folders: {
    'D:\\data': [
      { kind: 'folder', name: 'archives', path: 'D:\\data\\archives' },
      {
        kind: 'file',
        name: 'budget.xlsx',
        path: 'D:\\data\\budget.xlsx',
        size: 2048,
        format: 'excel',
        reading: ["SELECT ALL * FROM 'D:\\data\\budget.xlsx'"],
      },
      {
        kind: 'file',
        name: 'shop.duckdb',
        path: 'D:\\data\\shop.duckdb',
        size: 12,
        format: 'database',
        reading: [],
      },
      {
        kind: 'file',
        name: 'ventes.csv',
        path: 'D:\\data\\ventes.csv',
        size: 1500000,
        format: 'csv',
        reading: ["SELECT ALL * FROM 'D:\\data\\ventes.csv'"],
      },
    ],
  },
  columns: {
    'D:\\data\\ventes.csv': [
      {
        name: 'id',
        column_type: 'BIGINT',
        nullable: true,
        key: '',
        auto_increment: false,
        comment: '',
      },
    ],
  },
}

/**
 * Child of a node by its label.
 *
 * @param node Parent node.
 * @param label Label of the child.
 */
function child(node: NavigatorNode, label: string): NavigatorNode {
  const found = node.children?.find((item) => item.label === label)
  if (found === undefined) {
    throw new Error(`no child ${label} in ${node.label}`)
  }
  return found
}

describe('fileNodes', () => {
  it('waits for the root of the files', () => {
    const folder = filesFolder(1, undefined)
    expect(folder.label).toBe('Fichiers')
    expect(folder.children?.map((node) => node.entry)).toEqual(['loading'])
  })

  it('marks the folder of a connection that lists no folder', () => {
    const folder = filesFolder(1, {
      root: { folders: null, missing_extensions: [] },
      folders: {},
      columns: {},
    })
    expect(folder.isLeaf).toBe(true)
    expect(folder.marker?.kind).toBe('forbidden')
  })

  it('lists the folders, then the files with their size, their columns once read', () => {
    const folder = filesFolder(1, FILES)
    expect(folder.label).toBe('Fichiers (1)')
    const data = child(folder, 'D:\\data')
    expect(data.children?.map((node) => node.label)).toEqual([
      'archives',
      'budget.xlsx',
      'shop.duckdb',
      'ventes.csv',
    ])
    // A subfolder not read yet.
    expect(child(data, 'archives').children?.map((node) => node.entry)).toEqual(['loading'])
    const csv = child(data, 'ventes.csv')
    expect(csv.note).toBe('1,5 Mo')
    expect(csv.file).toEqual({
      path: 'D:\\data\\ventes.csv',
      format: 'csv',
      missingExtension: null,
      reading: ["SELECT ALL * FROM 'D:\\data\\ventes.csv'"],
    })
    expect(csv.children?.map((node) => node.column?.details)).toEqual(['BIGINT NULL'])
    // Excel waits for its extension; a database is attached, a leaf.
    const excel = child(data, 'budget.xlsx')
    expect(excel.marker?.kind).toBe('missing')
    expect(excel.file?.missingExtension).toBe('excel')
    expect(excel.children?.map((node) => node.entry)).toEqual(['loading'])
    expect(child(data, 'shop.duckdb').isLeaf).toBe(true)
  })

  it('reads back the folder or the file of a key', () => {
    const data = child(filesFolder(7, FILES), 'D:\\data')
    expect(filesKeyTarget(data.key)).toEqual({ kind: 'dir', connectionId: 7, path: 'D:\\data' })
    const csv = child(data, 'ventes.csv')
    expect(filesKeyTarget(csv.key)).toEqual({
      kind: 'file',
      connectionId: 7,
      path: 'D:\\data\\ventes.csv',
    })
    expect(filesKeyTarget(csv.children![0]!.key)).toBeNull()
    expect(filesKeyTarget('table:7/shop.t')).toBeNull()
  })
})
