/**
 * Update of Prisme: the version published after the executable, its download
 * and installation, the return to the previous version, the history of the
 * versions and the settings of the user (`docs/roadmaps/UPDATE.md`).
 *
 * The reads of the state are not counted in the synchronisation state of the
 * top bar (`sync: false`): the page asks for them every few seconds, and they
 * touch no data of the user.
 */

import { request } from './http'
import type { UpdateInfo } from './generated/UpdateInfo'
import type { UpdateSettings } from './generated/UpdateSettings'
import type { VersionEntry } from './generated/VersionEntry'

/**
 * Reads the state of the updates, as the server knows it: the last check, the
 * version available, the installation.
 */
export function getUpdate(): Promise<UpdateInfo> {
  return request('GET', '/api/update', undefined, { sync: false })
}

/**
 * Checks for a newer version now.
 */
export function checkUpdate(): Promise<UpdateInfo> {
  return request('POST', '/api/update/check', undefined, { sync: false })
}

/**
 * Starts the download of the newer version.
 */
export function downloadUpdate(): Promise<UpdateInfo> {
  return request('POST', '/api/update/download', undefined, { sync: false })
}

/**
 * Installs the version downloaded; Prisme then restarts.
 *
 * @param force Install although statements, transactions or exports are running.
 */
export function installUpdate(force: boolean): Promise<UpdateInfo> {
  return request('POST', '/api/update/install', { force }, { sync: false })
}

/**
 * Goes back to the version before the last installation; Prisme then restarts.
 */
export function revertUpdate(): Promise<UpdateInfo> {
  return request('POST', '/api/update/revert', undefined, { sync: false })
}

/**
 * Reads the history of the versions: the newer ones published, then the
 * changelog of the executable.
 */
export function getVersions(): Promise<VersionEntry[]> {
  return request('GET', '/api/update/versions', undefined, { sync: false })
}

/**
 * Reads the settings of the update of the user.
 */
export function getUpdateSettings(): Promise<UpdateSettings> {
  return request('GET', '/api/update/settings')
}

/**
 * Saves the settings of the update of the user and returns them.
 *
 * @param settings New settings.
 */
export function putUpdateSettings(settings: UpdateSettings): Promise<UpdateSettings> {
  return request('PUT', '/api/update/settings', settings)
}
