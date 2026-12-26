/**
 * Renaming in place, common to the labels of the tabs
 * (`DocumentTabLabel.vue`) and to the title of a notebook
 * (`NotebookTitle.vue`): the name becomes a field, Enter confirms, Escape
 * cancels, and an empty name gives back the default one. A name refused as
 * it is typed is not confirmed: Enter keeps the field open, and leaving the
 * field gives up.
 */

import { computed, nextTick, ref, type ShallowRef } from 'vue'

/**
 * What a renaming needs to know of the thing renamed.
 */
export interface InlineRenameOptions {
  /**
   * Name shown.
   */
  shown: () => string
  /**
   * Default name, given back by an empty one.
   */
  defaultName: () => string
  /**
   * Why a name is refused, `null` for a name accepted.
   */
  refusal: (name: string) => string | null
  /**
   * Field of the name, once it shows.
   */
  input: Readonly<ShallowRef<HTMLInputElement | null>>
  /**
   * Renames; `null` gives back the default name.
   */
  rename: (name: string | null) => void
}

/**
 * Renaming in place of one name.
 *
 * @param options The thing renamed.
 */
export function useInlineRename(options: InlineRenameOptions) {
  /**
   * Is the name being edited?
   */
  const editing = ref(false)

  /**
   * Name typed.
   */
  const draft = ref('')

  /**
   * Why the name typed is refused, `null` when it is accepted.
   */
  const refused = computed(() => options.refusal(draft.value))

  /**
   * Makes the name editable, its text selected.
   */
  async function start(): Promise<void> {
    draft.value = options.shown()
    editing.value = true
    await nextTick()
    options.input.value?.select()
  }

  /**
   * Gives up the renaming.
   */
  function cancel(): void {
    editing.value = false
  }

  /**
   * Confirms the name typed, unless it is refused.
   */
  function confirm(): void {
    if (!editing.value || refused.value !== null) {
      return
    }
    editing.value = false
    const name = draft.value.trim()
    options.rename(name === '' || name === options.defaultName() ? null : name)
  }

  /**
   * Leaves the field: the name typed is confirmed, a refused one given up.
   */
  function leave(): void {
    confirm()
    cancel()
  }

  return { editing, draft, refused, start, cancel, confirm, leave }
}
