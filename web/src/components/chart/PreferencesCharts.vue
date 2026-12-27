<!--
  Section "Graphiques" of the preferences: what each setting of the charts is
  worth as long as a chart does not change it, by category
  (`settings/catalog.ts`), beside a preview that follows every change. The
  making of a palette takes the place of the settings while it lasts, and the
  preview then shows all its colors.

  The model is that of the window, saved with its other settings: only the
  values that differ from the defaults are in it.
-->
<script setup lang="ts">
import { randomPalette, shadesOf } from 'abscisse/palette'
import { RotateCcw } from '@lucide/vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import type { ChartPreferences } from '@/api/generated/ChartPreferences'
import type { ChartValue } from '@/api/generated/ChartValue'
import UiButton from '@/components/ui/UiButton.vue'
import UiSettingList from '@/components/ui/UiSettingList.vue'
import UiSettingRow from '@/components/ui/UiSettingRow.vue'

import ChartKindChoice from './ChartKindChoice.vue'
import ChartPaletteEditor from './ChartPaletteEditor.vue'
import ChartPalettePicker from './ChartPalettePicker.vue'
import ChartSettingControl from './ChartSettingControl.vue'
import ChartView from './ChartView.vue'
import { sampleOf } from './sample'
import { CATEGORIES, type Setting } from './settings/catalog'
import type { ChartKind } from './settings/kinds'
import { draftFrom, type PaletteDraft, reopenDraft } from './settings/paletteDraft'
import { LONGEST_NAME, paletteGroups, shadesOfPalette } from './settings/palettes'
import { valueNamed, valueOf, withValue } from './settings/values'

/**
 * Settings of the charts and palettes of the user.
 */
const model = defineModel<ChartPreferences>({ required: true })

/**
 * Palette being made, `null` for none: the window is not saved meanwhile.
 */
const draft = defineModel<PaletteDraft | null>('draft', { required: true })

const { t } = useI18n()

/**
 * Color a palette made from nothing starts with.
 */
const FIRST_COLOR = '#217bf4'

/**
 * Identifier of the palette being made, in the preview.
 */
const DRAFT_ID = 'draft'

/**
 * Kind shown by the preview.
 */
const kind = ref<ChartKind>('line')

/**
 * Categories with their settings, those without any left out.
 */
const categories = CATEGORIES.map((category) => ({
  ...category,
  groups: category.groups
    .map((group) => ({ ...group, settings: group.settings.filter(({ own }) => !own) }))
    .filter(({ settings }) => settings.length > 0),
})).filter(({ groups }) => groups.length > 0)

/**
 * Colors of the palette in use, offered for a color.
 */
const palette = computed(() =>
  shadesOfPalette(String(valueNamed('palette', model.value.values)), model.value.palettes),
)

/**
 * What the preview draws, and with which settings: those of the form, or the
 * palette being made with every slice and every rank in sight.
 */
const preview = computed(() => {
  const sample = sampleOf(kind.value, draft.value?.colors.length)
  if (draft.value === null) {
    return { ...sample, ...model.value }
  }
  return {
    ...sample,
    values: { ...model.value.values, palette: DRAFT_ID, 'pie.others.maxSlices': 0 },
    palettes: [{ id: DRAFT_ID, name: '', colors: draft.value.colors }],
  }
})

/**
 * Changes a setting.
 *
 * @param setting Setting to change.
 * @param value New value.
 */
function change(setting: Setting, value: ChartValue): void {
  model.value = { ...model.value, values: withValue(model.value.values, setting, value) }
}

/**
 * Starts a palette from another.
 *
 * @param id Identifier of the palette it starts from.
 */
function copy(id: string): void {
  const source = paletteGroups(model.value.palettes)
    .flatMap(({ palettes }) => palettes)
    .find((candidate) => candidate.id === id)!
  const name = t('chart.palette.adapted', { name: source.name })
  draft.value = draftFrom(name.slice(0, LONGEST_NAME), source.colors)
}

/**
 * Opens a palette of the user again.
 *
 * @param id Its identifier.
 */
function edit(id: string): void {
  draft.value = reopenDraft(model.value.palettes.find((candidate) => candidate.id === id)!)
}

/**
 * Deletes a palette of the user; a chart that uses it takes the default one.
 *
 * @param id Its identifier.
 */
function remove(id: string): void {
  const { palette: used, ...values } = model.value.values
  model.value = {
    values: used === undefined || used === id ? values : model.value.values,
    palettes: model.value.palettes.filter((candidate) => candidate.id !== id),
  }
}

/**
 * Keeps the palette being made, and uses it when it is new.
 */
function keep(): void {
  const { id, name, colors } = draft.value!
  const kept = { id: id || `own-${Date.now().toString(36)}`, name: name.trim(), colors }
  const { palettes, values } = model.value
  model.value =
    id === ''
      ? { palettes: [...palettes, kept], values: { ...values, palette: kept.id } }
      : { palettes: palettes.map((other) => (other.id === id ? kept : other)), values }
  draft.value = null
}
</script>

<template>
  <!-- The preview stands at the right of the settings, or above them in a narrow window. -->
  <div class="@container flex min-h-0 min-w-0 flex-1">
    <div class="flex min-h-0 min-w-0 flex-1 flex-col-reverse @6xl:flex-row">
      <div class="flex min-h-0 min-w-0 flex-1 flex-col gap-6 overflow-y-auto px-8 py-6">
        <chart-palette-editor v-if="draft" v-model="draft" @keep="keep" @leave="draft = null" />
        <template v-else>
          <slot />
          <section
            v-for="category in categories"
            :key="category.id"
            class="flex flex-col gap-3"
            :aria-label="category.label()"
          >
            <h4 class="font-semibold text-fg-strong">{{ category.label() }}</h4>
            <ui-setting-list
              v-for="group in category.groups"
              :key="group.id"
              :title="group.label?.()"
            >
              <template v-for="setting in group.settings" :key="setting.name">
                <ui-setting-row
                  v-if="setting.control.type === 'palette'"
                  :label="setting.label()"
                  :description="setting.help?.()"
                  stacked
                >
                  <chart-palette-picker
                    :model-value="valueOf(setting, model.values) as string"
                    :own="model.palettes"
                    @update:model-value="change(setting, $event)"
                    @create="draft = draftFrom('', [shadesOf(FIRST_COLOR)])"
                    @random="draft = draftFrom('', randomPalette(Date.now()))"
                    @copy="copy"
                    @edit="edit"
                    @delete="remove"
                  />
                </ui-setting-row>
                <ui-setting-row
                  v-else
                  :label="setting.label()"
                  :description="setting.help?.()"
                  :for="`preferences-chart-${setting.name}`"
                >
                  <chart-setting-control
                    :id="`preferences-chart-${setting.name}`"
                    :setting
                    :palette
                    :model-value="valueOf(setting, model.values)"
                    @update:model-value="change(setting, $event)"
                  />
                </ui-setting-row>
              </template>
            </ui-setting-list>
          </section>
        </template>
      </div>
      <section
        class="flex shrink-0 flex-col gap-3 border-b border-line p-4 @6xl:w-136 @6xl:border-s @6xl:border-b-0"
        :aria-label="$t('chart.preview')"
      >
        <div class="flex min-h-8 items-center justify-between gap-3">
          <h4 class="font-semibold text-fg-strong">{{ $t('chart.preview') }}</h4>
          <ui-button
            v-if="!draft && Object.keys(model.values).length > 0"
            :label="$t('chart.reset')"
            :icon="RotateCcw"
            variant="ghost"
            small
            @click="model = { ...model, values: {} }"
          />
        </div>
        <chart-kind-choice v-model="kind" />
        <chart-view
          :kind
          v-bind="preview"
          :title="$t('chart.sample.title')"
          :subtitle="$t('chart.sample.subtitle')"
          class="h-60 @6xl:h-100"
        />
      </section>
    </div>
  </div>
</template>
