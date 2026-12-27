/**
 * Colors of the library, for an application that gives none: eight distinct ones, their lighter
 * tones, then their darker ones, each at a distance of 17 or more (OKLab × 100) from its color
 * (`docs/roadmaps/ABSCISSE.md`, decision 17).
 */
export const DEFAULT_COLORS: readonly string[] = [
  '#217bf4',
  '#059a46',
  '#ca40a1',
  '#888505',
  '#955be3',
  '#be6600',
  '#009298',
  '#de3a46',
  '#85b6ff',
  '#86c693',
  '#e895ca',
  '#b8b87f',
  '#c0a3f5',
  '#dfa77d',
  '#85c0c3',
  '#f79491',
  '#004ba5',
  '#016129',
  '#8c016b',
  '#555302',
  '#6326a5',
  '#783f01',
  '#015b5f',
  '#98001f',
]

/**
 * Grays, read on a light background as on a dark one, for what stands back: the slices gathered.
 * They are never given to a series (decision 18).
 */
export const GRAYS = ['#93939b', '#7c7c85', '#65656e'] as const
