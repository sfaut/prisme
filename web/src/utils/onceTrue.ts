/**
 * Flag that becomes true with another one, then stays true.
 *
 * It tells that a window or a panel has been opened once: its file, set apart by
 * `defineAsyncComponent`, is loaded by its first opening, and the component then stays in the page,
 * as it keeps what the user left in it.
 */

import { type Ref, type WatchSource, readonly, ref, watch } from 'vue'

/**
 * Flag true from the first time its source is.
 *
 * @param source State followed.
 */
export function onceTrue(source: WatchSource<boolean>): Readonly<Ref<boolean>> {
  const flag = ref(false)
  watch(
    source,
    (now) => {
      if (now) {
        flag.value = true
      }
    },
    { immediate: true },
  )
  return readonly(flag)
}
