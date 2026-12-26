/**
 * Engines of Prisme, read before any session (`GET /api/engines`): the
 * flavors each one serves and what it can do.
 */

import { request } from './http'
import type { Engine } from './generated/Engine'
import type { EngineInfo } from './generated/EngineInfo'
import type { ServerRules } from './generated/ServerRules'

/**
 * Engines read, kept for the page: they change only with the executable. A
 * failed reading is forgotten, to be tried again.
 */
let read: Promise<EngineInfo[]> | null = null

/**
 * Reads the engines of Prisme, with their flavors and capabilities, once
 * for the page.
 */
export async function fetchEngines(): Promise<EngineInfo[]> {
  read ??= request<EngineInfo[]>('GET', '/api/engines', undefined, { sync: false }).catch(
    (failure: unknown) => {
      read = null
      throw failure
    },
  )
  return read
}

/**
 * Tells whether an engine is in this build of Prisme.
 *
 * @param engine Engine.
 */
export async function isEngineBuilt(engine: Engine): Promise<boolean> {
  return (await fetchEngines()).some((info) => info.engine === engine && info.built)
}

/**
 * Rules of the settings of a server engine (default port, connection URLs),
 * `null` for an engine of files.
 *
 * @param engine Engine of the connection.
 */
export async function serverRules(engine: Engine): Promise<ServerRules | null> {
  const engines = await fetchEngines()
  return engines.find((info) => info.engine === engine)?.capabilities.server ?? null
}
