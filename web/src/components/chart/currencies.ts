/**
 * Currencies offered for the figures of a chart: those the browser knows, named in the language
 * shown, the most usual ones first.
 */

/**
 * Currencies offered first.
 */
const USUAL = ['EUR', 'USD', 'GBP', 'CHF', 'CAD', 'JPY']

/**
 * Currencies, each with its name, its code and its symbol.
 *
 * @param language Language shown.
 */
export function currencyChoices(language: string): { value: string; label: string }[] {
  const names = new Intl.DisplayNames(language, { type: 'currency' })
  const others = Intl.supportedValuesOf('currency')
    .filter((code) => !USUAL.includes(code))
    .map((code) => ({ value: code, label: labelOf(code, names, language) }))
    .toSorted((one, other) => one.label.localeCompare(other.label, language))
  const usual = USUAL.map((code) => ({ value: code, label: labelOf(code, names, language) }))
  return [...usual, ...others]
}

/**
 * Writes a currency: `Euro (EUR, €)`.
 *
 * @param code Code of the currency.
 * @param names Names of the currencies.
 * @param language Language shown.
 */
function labelOf(code: string, names: Intl.DisplayNames, language: string): string {
  const name = names.of(code) ?? code
  const symbol = new Intl.NumberFormat(language, {
    style: 'currency',
    currency: code,
    currencyDisplay: 'narrowSymbol',
  })
    .formatToParts(0)
    .find(({ type }) => type === 'currency')?.value
  const title = `${name.charAt(0).toLocaleUpperCase(language)}${name.slice(1)}`
  return symbol === undefined || symbol === code
    ? `${title} (${code})`
    : `${title} (${code}, ${symbol})`
}
