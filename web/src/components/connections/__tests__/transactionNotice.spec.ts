import { describe, expect, it } from 'vitest'

import { openTransactionsNotice } from '../transactionNotice'

describe('openTransactionsNotice', () => {
  it('tells the transactions the saving rolls back, in the singular or the plural', () => {
    expect(openTransactionsNotice(1)).toBe(
      'Une transaction est ouverte dans un éditeur de cette connexion : enregistrer ferme sa session, ce qui l’annule (ROLLBACK).',
    )
    expect(openTransactionsNotice(2)).toBe(
      'Des transactions sont ouvertes dans 2 éditeurs de cette connexion : enregistrer ferme leurs sessions, ce qui les annule (ROLLBACK).',
    )
  })
})
