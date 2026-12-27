/**
 * Reduction of a line that has far more points than the screen has pixels. In each column of
 * pixels, the first, the last, the lowest and the highest points are kept: the line drawn covers
 * the same pixels, and no peak is lost.
 */

/**
 * Points per pixel from which a line is reduced: each column keeps four of them.
 */
const DENSE = 4

/**
 * Whether a line has more points than the screen can show.
 *
 * @param count Number of points.
 * @param width Width of the drawing, in pixels.
 */
export function isDense(count: number, width: number): boolean {
  return count > Math.max(1, width) * DENSE
}

/**
 * Places of the points to keep, in order.
 *
 * @param x Position of each point, in order.
 * @param lines Heights of the lines that share the points kept, `null` where one is cut.
 */
export function reduce(
  x: readonly number[],
  lines: readonly (readonly (number | null)[])[],
): number[] {
  const kept: number[] = []
  let start = 0
  while (start < x.length) {
    const column = Math.floor(x[start] as number)
    let end = start + 1
    while (end < x.length && Math.floor(x[end] as number) === column) end += 1
    const own = new Set<number>()
    for (const line of lines) keepColumn(line, start, end, own)
    kept.push(...[...own].toSorted((a, b) => a - b))
    start = end
  }
  return kept
}

/**
 * Keeps the points of a column of pixels, and one of the gaps that cut it.
 *
 * @param line Heights of a line.
 * @param start First place of the column.
 * @param end Place after its last one.
 * @param kept Places kept, completed.
 */
function keepColumn(
  line: readonly (number | null)[],
  start: number,
  end: number,
  kept: Set<number>,
): void {
  let [first, last, lowest, highest, gap] = [-1, -1, -1, -1, -1]
  for (let place = start; place < end; place += 1) {
    const height = line[place] ?? null
    if (height === null) {
      if (gap < 0) gap = place
      continue
    }
    if (first < 0) first = lowest = highest = place
    last = place
    if (height < (line[lowest] as number)) lowest = place
    if (height > (line[highest] as number)) highest = place
  }
  for (const place of [first, last, lowest, highest, gap]) if (place >= 0) kept.add(place)
}
