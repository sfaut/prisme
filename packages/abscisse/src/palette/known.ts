/**
 * Known palettes, their colors kept as they are, and those of Abscisse. The source of each one is
 * in `docs/ideas/CHART-LIBRARY.md`, section "Beside the charts".
 */

import { type Shades, shadesOf } from './palette'

/**
 * A palette with a name.
 */
export interface KnownPalette {
  id: string

  /**
   * Name of the palette, or of its product, the same in every language; empty for those of
   * Abscisse, which the application names.
   */
  name: string
  colors: Shades[]
}

/**
 * Makes the palette of a list of colors, without their `#`.
 *
 * @param id Its name in the settings.
 * @param name Its name for the reader.
 * @param colors Colors, parted by spaces.
 */
function make(id: string, name: string, colors: string): KnownPalette {
  return { id, name, colors: colors.split(' ').map((color) => shadesOf(`#${color}`)) }
}

/**
 * Palettes of Abscisse: bright, sober, with strong contrasts. The first one is the default.
 */
export const ABSCISSE_PALETTES: readonly KnownPalette[] = [
  make('vive', '', '217bf4 059a46 ca40a1 888505 955be3 be6600 009298 de3a46'),
  make('sober', '', '4c7dc7 bc5b5b 088f94 858208 ae5d92 3c9254 896abc b36823'),
  make('contrast', '', '1f73e5 c96d01 029aa1 d03641 8b54d4 009342 ce4ca6 918e06'),
]

/**
 * Palettes of known tools.
 */
export const KNOWN_PALETTES: readonly KnownPalette[] = [
  {
    id: 'metabase',
    name: 'Metabase',
    // Its shades are its own.
    colors: [
      ['#649ee4', '#92bced', '#427fd3'],
      ['#8dbf48', '#aad079', '#6d9632'],
      ['#a789c6', '#c7b4db', '#885eb1'],
      ['#e58d8c', '#f1c4c4', '#db5654'],
      ['#f3d457', '#f7e497', '#efc406'],
      ['#e9a96d', '#f1cba8', '#e28631'],
      ['#a2d9d9', '#cceaea', '#7bc8c8'],
      ['#7472ae', '#9b9ac5', '#54528e'],
    ],
  },
  make(
    'powerbi',
    'Power BI',
    '118dff 12239e e66c37 6b007b e044a7 744ec2 d9b300 d64550 197278 1aab40',
  ),
  make(
    'tableau',
    'Tableau 10',
    '4e79a7 f28e2c e15759 76b7b2 59a14f edc949 af7aa1 ff9da7 9c755f bab0ab',
  ),
  make('excel', 'Excel 2023', '156082 e97132 196b24 0f9ed5 a02b93 4ea72e'),
  make('excel-2013', 'Excel 2013', '5b9bd5 ed7d31 a5a5a5 ffc000 4472c4 70ad47'),
  make('echarts', 'ECharts 6', '5070dd b6d634 505372 ff994d 0ca8df ffd10a fb628b 785db0 3fbe95'),
  make('d3', 'D3, Plotly', '1f77b4 ff7f0e 2ca02c d62728 9467bd 8c564b e377c2 7f7f7f bcbd22 17becf'),
  make(
    'observable',
    'Observable',
    '4269d0 efb118 ff725c 6cc5b0 3ca951 ff8ab7 a463f2 97bbf5 9c6b4e 9498a0',
  ),
  make('brewer', 'ColorBrewer Dark2', '1b9e77 d95f02 7570b3 e7298a 66a61e e6ab02 a6761d 666666'),
  make('okabe-ito', 'Okabe-Ito', 'e69f00 56b4e9 009e73 f0e442 0072b2 d55e00 cc79a7 999999'),
]
