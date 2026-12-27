/**
 * Is an element on screen? What costs, a drawing that follows its data, waits for the reader to get
 * there: an element in a hidden tab, or away from the part of the page that shows, is not.
 */

import { onScopeDispose, type Ref, ref, type ShallowRef, watch } from 'vue'

/**
 * Follows whether an element is on screen.
 *
 * @param element Element, once mounted.
 */
export function useOnScreen(
  element: Readonly<ShallowRef<HTMLElement | null>>,
): Readonly<Ref<boolean>> {
  const onScreen = ref(false)
  const observer = new IntersectionObserver((entries) => {
    onScreen.value = entries.at(-1)!.isIntersecting
  })
  watch(
    element,
    (now) => {
      observer.disconnect()
      if (now) observer.observe(now)
    },
    { immediate: true, flush: 'post' },
  )
  onScopeDispose(() => observer.disconnect())
  return onScreen
}
