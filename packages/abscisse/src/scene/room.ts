/**
 * Room of the texts over the drawing: one that would cover another finds another place, or is left
 * out.
 */

/**
 * A rectangle of the drawing.
 */
export interface Box {
  left: number
  right: number
  top: number
  bottom: number
}

/**
 * The places already taken.
 */
export interface Room {
  /**
   * Takes the first of some places that covers nothing, and gives its number; -1 when none is
   * free.
   */
  take(places: readonly Box[]): number

  /**
   * Takes a place whatever it covers.
   */
  force(place: Box): void
}

/**
 * Makes a room where nothing stands yet.
 */
export function createRoom(): Room {
  const taken: Box[] = []
  const isFree = (box: Box) =>
    taken.every(
      (other) =>
        box.right <= other.left ||
        box.left >= other.right ||
        box.bottom <= other.top ||
        box.top >= other.bottom,
    )
  return {
    take(places) {
      const found = places.findIndex(isFree)
      if (found >= 0) taken.push(places[found] as Box)
      return found
    },
    force(place) {
      taken.push(place)
    },
  }
}
