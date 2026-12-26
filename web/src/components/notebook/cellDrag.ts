/**
 * Moving a cell of a notebook by dragging it, by its spine in the page or by
 * its row in the list of the cells: the place between two cells that is the
 * nearest to the pointer is marked, and receives the cell.
 */
import { type Ref, ref } from 'vue'

import type { NotebookCell } from '@/api/generated/NotebookCell'
import { dropPosition } from '@/components/result/resultGrid'

/**
 * Drag of the cells of a notebook, in one of its places.
 */
export interface CellDrag {
  /**
   * Rank where the cell being dragged would go, `null` outside a drag.
   */
  dropAt: Ref<number | null>
  /**
   * Starts dragging the cell of a rank.
   */
  start: (event: DragEvent, index: number) => void
  /**
   * Follows a drag: the nearest place is the target. For `dragenter` too: a
   * browser refuses a drop on an element whose entry was not accepted.
   */
  over: (event: DragEvent) => void
  /**
   * Drops the cell being dragged on the target.
   */
  drop: () => void
  /**
   * End of a drag, dropped or not.
   */
  end: () => void
}

/**
 * Handles the drag of the cells of a notebook.
 *
 * @param cells Cells, from the first to the last.
 * @param elementOf Element of a cell where it is dragged.
 * @param move Moves a cell from its rank to the one where it is inserted.
 */
export function useCellDrag(
  cells: () => NotebookCell[],
  elementOf: (cell: NotebookCell) => HTMLElement | undefined,
  move: (from: number, to: number) => void,
): CellDrag {
  let dragged: number | null = null
  const dropAt = ref<number | null>(null)

  function start(event: DragEvent, index: number): void {
    dragged = index
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = 'move'
      event.dataTransfer.setData('text/plain', cells()[index]!.name)
    }
  }

  function over(event: DragEvent): void {
    if (dragged === null) {
      return
    }
    event.preventDefault()
    const middles = cells().map((cell) => {
      const box = elementOf(cell)!.getBoundingClientRect()
      return box.top + box.height / 2
    })
    dropAt.value = dropPosition(middles, event.clientY)
  }

  function drop(): void {
    if (dragged !== null && dropAt.value !== null) {
      move(dragged, dropAt.value)
    }
  }

  function end(): void {
    dragged = null
    dropAt.value = null
  }

  return { dropAt, start, over, drop, end }
}
