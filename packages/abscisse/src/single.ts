/**
 * Entry of the single file, for a page without a build: the core, the palettes and
 * `<abscisse-chart>`, with D3 inside. jsDelivr and unpkg give it by default. The Vue component is
 * not there: an application written with Vue has a build.
 */

export * from './index'
export * from './palette'
export { AbscisseChartElement } from './element'
