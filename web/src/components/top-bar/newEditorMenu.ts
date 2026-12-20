/**
 * Choices of "Nouveau ▸ Éditeur": one per connection, which opens a new
 * editor on it, its session on the namespace of the connection; and, for an
 * engine whose session can open on another namespace (`switch_namespace`),
 * a submenu of its namespaces, each opening the editor on it, as `USE` would.
 *
 * The namespaces are read when the submenu of their connection opens
 * (`stores/namespaces.ts`): it shows "Chargement…" until the first list
 * comes, the failure of the connection, or the absence of any namespace.
 * The namespaces of one level (MySQL's databases) come as a list; those of
 * two levels (DuckDB's catalogs and schemas), in a group per catalog. Those
 * of the system come only if the connection shows them in its navigator.
 */

import { CircleAlert, Database, LoaderCircle } from '@lucide/vue'

import type { ConnectionSummary } from '@/api/generated/ConnectionSummary'
import type { Namespace } from '@/api/generated/Namespace'
import { innerLevel, levelNames } from '@/api/namespaceLevels'
import { i18n } from '@/i18n'
import { ENGINE_TYPES } from '@/components/connections/sourceTypes'
import type { MenuGroup, MenuItem } from '@/components/ui/menuItem'
import type { ConnectionNamespaces } from '@/stores/namespaces'
import { flatText } from '@/api/messages'

/**
 * What the choices need from the page.
 */
export interface NewEditorActions {
  /**
   * Namespaces of a connection read so far, `undefined` if never asked for.
   */
  namespacesOf: (connectionId: number) => ConnectionNamespaces | undefined
  /**
   * Reads the namespaces of a connection again.
   */
  loadNamespaces: (connectionId: number) => void
  /**
   * Opens a new editor on a connection, its session on `namespace` (empty: that of the
   * connection).
   */
  create: (connectionId: number, namespace: Namespace) => void
}

/**
 * Choices of the connections, each opening a new editor on it.
 *
 * @param connections Saved connections, in their order.
 * @param actions What the choices need from the page.
 */
export function newEditorItems(
  connections: ConnectionSummary[],
  actions: NewEditorActions,
): MenuItem[] {
  return connections.map((connection) => {
    const item: MenuItem = {
      label: connection.name,
      icon: ENGINE_TYPES[connection.engine].icon,
      onSelect: () => actions.create(connection.id, []),
    }
    if (!connection.capabilities.switch_namespace) {
      return item
    }
    return {
      ...item,
      onOpen: () => actions.loadNamespaces(connection.id),
      ...namespaceChoices(connection, actions),
    }
  })
}

/**
 * Submenu of the namespaces of a connection: its choices, or its groups for a source of two
 * levels, as far as they are read.
 *
 * @param connection Connection whose namespaces are chosen.
 * @param actions What the choices need from the page.
 */
function namespaceChoices(
  connection: ConnectionSummary,
  actions: NewEditorActions,
): { items: MenuItem[] } | { groups: MenuGroup[] } {
  const read = actions.namespacesOf(connection.id)
  if (read?.list == null) {
    if (read?.error) {
      return {
        items: [
          {
            label: i18n.global.t('top-bar.new_editor.failed'),
            description: flatText(read.error),
            icon: CircleAlert,
            tone: 'error',
            disabled: true,
          },
        ],
      }
    }
    return {
      items: [
        { label: i18n.global.t('top-bar.new_editor.loading'), icon: LoaderCircle, disabled: true },
      ],
    }
  }
  const shown = connection.show_system_schemas
    ? read.list
    : read.list.filter((info) => !info.system)
  const { capabilities } = connection
  if (shown.length === 0) {
    return {
      items: [{ label: levelNames(innerLevel(capabilities)).none, icon: Database, disabled: true }],
    }
  }
  const choice = (namespace: Namespace): MenuItem => ({
    label: namespace[namespace.length - 1] ?? '',
    icon: Database,
    onSelect: () => actions.create(connection.id, namespace),
  })
  if (capabilities.namespace_levels.length < 2) {
    return { items: shown.map((info) => choice(info.namespace)) }
  }
  // The schemas of each catalog, the catalogs in the order of the source.
  const catalogs = new Map<string, MenuItem[]>()
  for (const { namespace } of shown) {
    const name = namespace[0] ?? ''
    catalogs.set(name, [...(catalogs.get(name) ?? []), choice(namespace)])
  }
  return { groups: [...catalogs].map(([label, items]) => ({ label, items })) }
}
