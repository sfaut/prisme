/**
 * Colors that no palette gives: the grays of what stands back, and those that tell a state
 * (`docs/roadmaps/ABSCISSE.md`, decision 18). Each reads on a light background as on a dark one.
 */

/**
 * Grays, from the lightest.
 */
export const GRAYS = ['#93939b', '#7c7c85', '#65656e'] as const

/**
 * Colors of a state: good, to watch, bad.
 */
export const STATE_COLORS = { good: '#059a42', watch: '#c88004', bad: '#df2225' } as const
