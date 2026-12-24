/**
 * Reading a theme length (`main.css`) in pixels.
 *
 * The theme writes its lengths as steps of `--spacing`, in `rem`,
 * relative to the page's text size. A few APIs want a number of pixels
 * though: the positioning of Reka UI's menus (gap with their button), virtual
 * scrolling (height of a row: that of Reka UI's tree, and that of the result
 * grid, whose scroll position is in pixels). They read the variable here,
 * once: the theme stays the only source of these lengths. These variables are registered as lengths (`@property` in
 * `main.css`), so that the browser gives them in pixels. The list of these
 * APIs, to drop a reading once one accepts relative lengths, is in
 * `docs/guides/DEVELOPER.md`, section "Lengths in pixels".
 */

/**
 * Font size of the root in pixels, the length of a `rem`: 16, the default of
 * the browsers, when it cannot be read (tests without a stylesheet).
 */
export function rootFontPixels(): number {
  return Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16
}

/**
 * Value in pixels of a CSS variable of the theme, computed in `px` (registered
 * length) or written in `rem`, or in `em`: read on the root, an `em` is one of
 * its font, a `rem`.
 *
 * @param name Name of the variable (`--row-height`).
 * @param fallback Value returned if the variable is missing or unreadable
 *     (tests without a stylesheet, for example).
 */
export function cssPixels(name: string, fallback: number): number {
  const style = getComputedStyle(document.documentElement)
  const value = style.getPropertyValue(name).trim()
  const number = Number.parseFloat(value)
  if (Number.isNaN(number)) {
    return fallback
  }
  if (value.endsWith('em')) {
    return number * rootFontPixels()
  }
  return value.endsWith('px') ? number : fallback
}
