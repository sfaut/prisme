/**
 * Notions shared by the connections manager and its parts: what its right
 * pane shows, a line of its list, and the creation in progress (wizard).
 */

import { i18n } from '@/i18n'
import type { Engine } from '@/api/generated/Engine'
import type { Scheme } from '@/api/generated/Scheme'

import type { ConnectionForm } from './connectionForm'
import type { SourceTypeKey } from './sourceTypes'

/**
 * What the right pane of the manager shows: a saved connection, by id, the
 * creation in progress (`new`), or nothing (`null`, no connection yet).
 */
export type ManagerSelection = number | 'new' | null

/**
 * A saved connection in the list of the manager.
 */
export interface ListEntry {
  /**
   * Id of the connection.
   */
  id: number
  /**
   * Name, as typed when changed.
   */
  name: string
  /**
   * Engine of the connection, which gives its family and its icon.
   */
  engine: Engine
  /**
   * Where it points: `host:port`, or the location of the main database.
   */
  place: string
  /**
   * Protocol of the main database and number of the databases attached to
   * it, for a source held in files; `null` for a server.
   */
  files: { scheme: Scheme; attached: number } | null
  /**
   * Changed and not saved?
   */
  changed: boolean
  /**
   * Has it ever connected?
   */
  connected: boolean
}

/**
 * Steps of a creation: the kind of source, its settings, then the result of
 * their test, before saving.
 */
export function creationSteps(): string[] {
  const t = i18n.global.t
  return [
    t('connections.steps.type'),
    t('connections.steps.settings'),
    t('connections.steps.check'),
  ]
}

/**
 * Number of a step of a creation, from 1.
 */
export type CreationStep = 1 | 2 | 3

/**
 * Creation in progress, kept until it is saved or abandoned, or the manager
 * closes.
 */
export interface Creation {
  /**
   * Current step.
   */
  step: CreationStep
  /**
   * Kind of source chosen.
   */
  type: SourceTypeKey
  /**
   * Input of the settings.
   */
  form: ConnectionForm
  /**
   * Id of the copied connection for a copy, whose password an empty field
   * takes; `null` otherwise.
   */
  copyOf: number | null
}
