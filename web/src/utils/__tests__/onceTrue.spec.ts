import { describe, expect, it } from 'vitest'
import { nextTick, ref } from 'vue'

import { onceTrue } from '../onceTrue'

describe('onceTrue', () => {
  it('becomes true with its source, then stays true', async () => {
    const source = ref(false)
    const flag = onceTrue(source)
    expect(flag.value).toBe(false)

    source.value = true
    await nextTick()
    expect(flag.value).toBe(true)

    source.value = false
    await nextTick()
    expect(flag.value).toBe(true)
  })

  it('is true at once when its source already is', () => {
    expect(onceTrue(ref(true)).value).toBe(true)
  })
})
