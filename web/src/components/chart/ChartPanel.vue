<!--
  Settings of a chart, beside it (`docs/roadmaps/ABSCISSE.md`, decision 21): a
  column of icons, one per category, whose tooltip opens on the left, and the
  settings of one category at a time. The kind comes first, then the categories
  of the catalog (`settings/catalog.ts`), without those that say nothing of
  this kind.

  A setting shows the value of the preferences until it is changed here; a dot
  marks the categories changed.
-->
<script setup lang="ts">
import type { DrawnSeries } from 'abscisse'
import { RotateCcw } from '@lucide/vue'
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'
import { computed, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'

import type { ChartPalette } from '@/api/generated/ChartPalette'
import type { ChartValue } from '@/api/generated/ChartValue'
import type { ResultChart } from '@/api/generated/ResultChart'
import UiButton from '@/components/ui/UiButton.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import { vTooltip } from '@/components/ui/tooltip'

import ChartKindGrid from './ChartKindGrid.vue'
import ChartPanelData from './ChartPanelData.vue'
import ChartPanelReferences from './ChartPanelReferences.vue'
import ChartPanelRow from './ChartPanelRow.vue'
import ChartPanelSeries from './ChartPanelSeries.vue'
import ChartSettingControl from './ChartSettingControl.vue'
import type { DataChoices } from './data/choices'
import type { Field } from './data/fields'
import type { Grouping } from './data/grouping'
import { CATEGORIES, type Setting, SETTINGS } from './settings/catalog'
import { type ChartKind, KINDS } from './settings/kinds'
import { paletteGroups, shadesOfPalette } from './settings/palettes'
import { type ChartValues, valueNamed, valueOf, withValue } from './settings/values'

const props = defineProps<{
  /**
   * Kind of the chart.
   */
  kind: ChartKind
  /**
   * Columns of the result.
   */
  fields: Field[]
  /**
   * What the chart draws.
   */
  choices: DataChoices
  /**
   * Period proposed for the dates.
   */
  period: Grouping
  /**
   * Values of the preferences.
   */
  below: ChartValues
  /**
   * Palettes of the user.
   */
  palettes: readonly ChartPalette[]
  /**
   * Series drawn last.
   */
  series: readonly DrawnSeries[]
  /**
   * Are the values of X numbers?
   */
  numericX: boolean
}>()

/**
 * Chart whose settings are shown.
 */
const model = defineModel<ResultChart>({ required: true })

const { t } = useI18n()
const id = useId()

/**
 * Name of the first tab, the kind.
 */
const KIND = 'kind'

/**
 * Tab shown.
 */
const shown = ref('look')

const values = computed<ChartValues>(() => ({ ...props.below, ...model.value.values }))

/**
 * Names of the choices of the data, which the catalog does not have.
 */
const DATA_NAMES = ['x', 'along', 'grouping', 'every', 'y', 'compute', 'series', 'levels']

/**
 * Has the kind a figure along an axis, which a fixed line can mark?
 */
const marked = computed(() => ['line', 'bar', 'histogram'].includes(props.kind))

/**
 * Categories with the settings of use for this chart.
 */
const categories = computed(() => {
  const context = {
    value: (name: string) => valueNamed(name, values.value),
    kind: props.kind,
    numericX: props.numericX,
  }
  return CATEGORIES.map(({ id: name, icon, label, groups }) => {
    const settings = groups
      .flatMap((group) => group.settings)
      .filter(
        ({ preferences, kinds, when }) =>
          !preferences &&
          (kinds === undefined || kinds.includes(props.kind)) &&
          (when === undefined || when(context)),
      )
    const extra = {
      look: Object.keys(model.value.colors).length > 0 || 'seriesOrder' in model.value.values,
      data: DATA_NAMES.some((one) => one in model.value.values),
      marks: model.value.references.length > 0,
    }[name]
    return {
      id: name,
      icon,
      label: label(),
      settings,
      changed: extra === true || settings.some((setting) => setting.name in model.value.values),
    }
  }).filter(({ id: name, settings }) => settings.length > 0 || name === 'data')
})

/**
 * Icon of the kind, on its tab.
 */
const kindIcon = computed(() => KINDS.find(({ value }) => value === props.kind)!.icon)

/**
 * Category shown, or the first one when the kind has no use for it any more.
 */
const tab = computed({
  get: () =>
    shown.value === KIND || categories.value.some((category) => category.id === shown.value)
      ? shown.value
      : 'look',
  set: (name) => (shown.value = name),
})

const palette = computed(() =>
  shadesOfPalette(String(valueNamed('palette', values.value)), props.palettes),
)

/**
 * Palettes offered, by their names.
 */
const paletteItems = computed(() =>
  paletteGroups(props.palettes)
    .flatMap(({ palettes }) => palettes)
    .map(({ id: value, name }) => ({ value, label: name })),
)

/**
 * Is anything changed in this chart, its kind left aside?
 */
const changed = computed(() => categories.value.some((category) => category.changed))

/**
 * Changes a setting; `undefined` gives it back to the preferences.
 *
 * @param setting Setting.
 * @param value New value.
 */
function change(setting: Setting, value: ChartValue | undefined): void {
  model.value = {
    ...model.value,
    values: withValue(
      model.value.values,
      setting,
      value ?? valueOf(setting, props.below),
      props.below,
    ),
  }
}

/**
 * Gives every setting back, the kind of the chart left as it is.
 */
function reset(): void {
  const { kind } = model.value.values
  model.value = {
    ...model.value,
    values: kind === undefined ? {} : { kind },
    colors: {},
    references: [],
  }
}

/**
 * Longest order that a chart keeps.
 */
const LONGEST_ORDER = 200

/**
 * Puts the series in another order.
 *
 * @param names Their names.
 */
function reorder(names: string[]): void {
  model.value = {
    ...model.value,
    values: { ...model.value.values, seriesOrder: names.slice(0, LONGEST_ORDER) },
  }
}

/**
 * Gives the series their colors and their order back.
 */
function resetSeries(): void {
  const values = { ...model.value.values }
  delete values.seriesOrder
  model.value = { ...model.value, values, colors: {} }
}

/**
 * Can the series of a kind be put in another order? The places of a Sankey and of a ranking follow
 * their figures; the parts of a gauge and of units, their column.
 *
 * @param kind Kind.
 */
const isMovable = (kind: ChartKind) =>
  !['sankey', 'ranking', 'gauge', 'radial', 'unit', 'waffle'].includes(kind)

/**
 * Is the control of a setting too wide for the right of its name?
 *
 * @param setting Setting.
 */
function isStacked({ control }: Setting): boolean {
  return (
    ['several', 'text', 'currency', 'palette', 'image', 'zones'].includes(control.type) ||
    (control.type === 'choice' && control.choices.some(([, label]) => label().length > LONGEST))
  )
}

/**
 * Longest choice, in characters, that stands beside its name.
 */
const LONGEST = 13
</script>

<template>
  <tabs-root
    v-model="tab"
    orientation="vertical"
    class="flex min-h-0 w-94 shrink-0 border-s border-line"
    :aria-label="$t('chart.panel.title')"
  >
    <tabs-list
      class="flex shrink-0 flex-col gap-1 overflow-y-auto bg-surface-sunken p-1"
      :aria-label="$t('chart.panel.title')"
    >
      <tabs-trigger
        v-for="entry in [
          { id: KIND, icon: kindIcon, label: $t('chart.kinds'), changed: false },
          ...categories,
        ]"
        :key="entry.id"
        :value="entry.id"
        :aria-label="entry.label"
        class="relative grid size-8 shrink-0 cursor-pointer place-items-center rounded-control text-fg-secondary hover:text-fg-strong data-[state=active]:bg-primary/15 data-[state=active]:text-primary"
        v-tooltip:left="entry.label"
      >
        <component :is="entry.icon" class="size-4" aria-hidden="true" />
        <span
          v-if="entry.changed"
          class="absolute inset-e-1 top-1 size-1 rounded-full bg-primary"
          aria-hidden="true"
        />
      </tabs-trigger>
    </tabs-list>
    <div class="flex min-h-0 min-w-0 flex-1 flex-col">
      <tabs-content :value="KIND" class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
        <h3 class="font-semibold text-fg-strong">{{ $t('chart.kinds') }}</h3>
        <chart-kind-grid
          :model-value="kind"
          @update:model-value="change(SETTINGS.get('kind')!, $event)"
        />
      </tabs-content>
      <tabs-content
        v-for="category in categories"
        :key="category.id"
        :value="category.id"
        class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3"
      >
        <h3 class="font-semibold text-fg-strong">{{ category.label }}</h3>
        <div class="flex flex-col gap-2">
          <chart-panel-data
            v-if="category.id === 'data'"
            :model-value="model.values"
            :kind
            :fields
            :choices
            :period
            @update:model-value="model = { ...model, values: $event }"
          />
          <template v-for="setting in category.settings" :key="setting.name">
            <chart-panel-row
              :label="setting.label()"
              :for="`${id}-${setting.name}`"
              :changed="setting.name in model.values"
              :stacked="isStacked(setting)"
              :narrow="setting.control.type === 'switch'"
              @undo="change(setting, undefined)"
            >
              <div v-if="setting.control.type === 'palette'" class="flex w-full flex-col gap-2">
                <ui-select
                  :id="`${id}-${setting.name}`"
                  :model-value="String(valueOf(setting, values))"
                  :items="paletteItems"
                  :label="setting.label()"
                  class="w-full"
                  @update:model-value="change(setting, $event)"
                />
                <span class="flex gap-1" aria-hidden="true">
                  <span
                    v-for="([color], rank) in palette"
                    :key="rank"
                    class="h-3 flex-1 rounded-control"
                    :style="{ backgroundColor: color }"
                  />
                </span>
              </div>
              <chart-setting-control
                v-else
                :id="`${id}-${setting.name}`"
                :setting
                :palette
                fluid
                :model-value="valueOf(setting, values)"
                @update:model-value="change(setting, $event)"
              />
            </chart-panel-row>
            <chart-panel-row
              v-if="setting.name === 'palette' && series.length > 0"
              :label="$t('chart.panel.series')"
              :changed="Object.keys(model.colors).length > 0 || 'seriesOrder' in model.values"
              stacked
              @undo="resetSeries"
            >
              <chart-panel-series
                :series
                :palette
                :movable="isMovable(kind)"
                :colors="model.colors"
                @update:colors="model = { ...model, colors: $event }"
                @reorder="reorder"
              />
            </chart-panel-row>
          </template>
          <chart-panel-row
            v-if="category.id === 'marks' && marked"
            :label="$t('chart.reference.title')"
            :changed="model.references.length > 0"
            stacked
            @undo="model = { ...model, references: [] }"
          >
            <chart-panel-references
              :model-value="model.references"
              :palette
              @update:model-value="model = { ...model, references: $event }"
            />
          </chart-panel-row>
        </div>
      </tabs-content>
      <div v-if="changed" class="flex border-t border-line p-2">
        <ui-button
          :label="t('chart.panel.reset')"
          :icon="RotateCcw"
          variant="ghost"
          small
          @click="reset"
        />
      </div>
    </div>
  </tabs-root>
</template>
