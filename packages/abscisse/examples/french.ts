/**
 * The texts of a chart in French, as an application gives them: `format` writes the values, and
 * `describe` the messages.
 */

import type { ChartInput } from 'abscisse'

const NUMBER = new Intl.NumberFormat('fr')
const SHARE = new Intl.NumberFormat('fr', { maximumFractionDigits: 1 })

/**
 * Days of the week, from Monday.
 */
const WEEKDAYS = ['lun.', 'mar.', 'mer.', 'jeu.', 'ven.', 'sam.', 'dim.']

/**
 * Forms of the dates, by the place and by the length of their name.
 */
const FORMS: Record<string, Intl.DateTimeFormatOptions> = {
  'tick 7': { month: 'short' },
  'tick 10': { day: 'numeric' },
  'tier 7': { month: 'long', year: 'numeric' },
  'tier 10': { day: 'numeric', month: 'long', year: 'numeric' },
  'label 7': { month: 'long', year: 'numeric' },
  'tooltip 7': { month: 'long', year: 'numeric' },
  'tooltip 10': { day: 'numeric', month: 'long', year: 'numeric' },
  'label 10': { day: 'numeric', month: 'long', year: 'numeric' },
}

export const format: NonNullable<ChartInput['format']> = (value, _field, place) => {
  if (place === 'share') return `${SHARE.format(value as number)} %`
  if (place === 'weekday') return WEEKDAYS[Number(value) - 1] ?? String(value)
  if (typeof value === 'number') return NUMBER.format(value)
  const quarter = /^(\d{4})-Q(\d)$/.exec(value)
  if (quarter !== null) return `T${quarter[2]}${place === 'tick' ? '' : ` ${quarter[1]}`}`
  const form = FORMS[`${place} ${value.length}`]
  if (form !== undefined && /^\d{4}-\d\d/.test(value)) {
    const date = new Date(`${value.padEnd(10, '-01')}T00:00Z`)
    return new Intl.DateTimeFormat('fr', { ...form, timeZone: 'UTC' }).format(date)
  }
  return place === 'tick' ? (value.split('T')[1]?.replace(/^\d\d$/, '$& h') ?? value) : value
}

/**
 * Messages, by code. Those left out stay in English.
 */
const MESSAGES: Record<string, string> = {
  'without-date': 'Lignes sans date laissées de côté : {count}',
  'slices-partial': 'Incomplet : {names}',
  'dates-together': 'Dates du {from} au {to}, toutes confondues',
  'log-left-out': 'Points laissés de côté, à 0 ou en dessous sur un axe logarithmique : {count}',
  'reference-outside': 'Ligne fixe au-delà des axes : {names}',
  total: 'Total',
  others: 'Autres ({count})',
  'share-of': 'Part de {name}',
  'share-of-total': 'Part du total',
  'summary-pie': 'Camembert de {measure} : {names}',
  'pie-negative':
    '« {name} » a une valeur négative, qu’aucune part ne peut montrer : choisir des barres',
  'many-levels': 'Difficile à lire : {count} niveaux',
  'without-number': 'Lignes sans nombre laissées de côté : {count}',
  'beyond-classes': 'Lignes laissées de côté, au-delà des bornes des classes : {count}',
  'summary-histogram': 'Histogramme de {names}, de {first} à {last}',
  received: 'Reçu',
  sent: 'Envoyé',
  'ranks-more': 'et {count} de plus',
  'gap-with-first': 'Écart avec le premier',
  'summary-podium': 'Classement de {measure} : {names}',
  'summary-ranks': 'Rangs de {measure}, de {first} à {last}, à la fin : {names}',
  'flow-loop': 'Les flux tournent en boucle, sans début : {names}',
  'summary-flows': 'Flux de {measure} : {names}',
  'summary-lines': 'Lignes de {names}, de {first} à {last}',
  'summary-bars': 'Barres de {names}, de {first} à {last}',
  'summary-gauge': 'Jauge de {names}, de {first} à {last}',
  'summary-units': 'Unités de {names}, de {first} à {last}',
  'summary-heatmap': 'Carte de chaleur de {names}, de {first} à {last}',
  'one-mark': '1 marque = {value}',
  'without-data': 'Sans donnée',
  'without-value': 'Laissées de côté, faute de valeur : {count}',
  'dial-bounds': 'Valeurs au-delà des bornes du cadran : {count}',
  'color-bounds': 'Valeurs au-delà des bornes des couleurs : {count}',
  rest: 'Reste',
  target: 'Objectif',
  crowded: 'Difficile à lire : {count} catégories',
  'out-of-bounds': 'Valeurs au-delà des bornes des axes : {count}',
  reduced: 'Réduit à ce que l’écran peut montrer, pics conservés : {count} points',
}

export const describe: NonNullable<ChartInput['describe']> = ({ code, values }) =>
  MESSAGES[code]?.replace(/\{(\w+)\}/g, (_, name: string) => {
    const value = values[name] ?? ''
    return typeof value === 'number' ? NUMBER.format(value) : value
  })
