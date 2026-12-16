import { describe, expect, it } from 'vitest'

import { plain } from '../messages'

import { errorMessage } from '../errorMessage'

describe('errorMessage', () => {
  it('shows the message of an Error', () => {
    expect(errorMessage(new Error('connection refused'))).toEqual(plain('connection refused'))
  })

  it('shows any other value as it is', () => {
    expect(errorMessage('plain text')).toEqual(plain('plain text'))
    expect(errorMessage(42)).toEqual(plain('42'))
  })
})
