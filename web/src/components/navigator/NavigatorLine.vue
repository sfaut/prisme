<!--
  Contents of a line of the object navigator: the chevron of a level that can
  open, the icon of its level, its label (or the three columns of a column),
  the flavor badge of a source and its "⋮" menu, the button that acts on a
  database (makes it the current one), a table (shows its content) or an
  index (writes the operations on it) or a file of an allowed folder (reads
  it), as Ctrl+click does (emits `act`). On
  a source, and on the current database instead of its plug, the button
  closes the session of the active editor (emits `disconnect`), enabled once
  that session is ready on this source. A "Tables" folder of two tables or
  more has two buttons instead, which sort its tables by name or by row
  count (emits `sort-tables`), the one pressed showing the order. When the
  navigator shows the comments (`comments`), the comment of the object
  follows its label and its note, in the room left, cut by an ellipsis when
  too long. A sign may follow the label, its tooltip saying why: forbidden
  on the folder **Fichiers** of a connection that lists no folder, a missing
  package on a file whose extension is not loaded. Shared by
  the lines of the tree and by the lines pinned at the top of the tree while
  it scrolls (`NavigatorPanel.vue`), which only differ by their container.
-->
<script setup lang="ts">
import {
  ArrowDownWideNarrow,
  ArrowUp01,
  ArrowUpAZ,
  Ban,
  Blocks,
  BookA,
  CalendarClock,
  ChevronDown,
  ChevronRight,
  Columns3,
  Copy,
  Database,
  DatabaseZap,
  EllipsisVertical,
  Eye,
  FileBox,
  FileBraces,
  FileSpreadsheet,
  FileText,
  Folder,
  FolderOpen,
  Globe,
  HardDrive,
  KeyRound,
  Layers2,
  Link,
  ListOrdered,
  LoaderCircle,
  PackageX,
  Parentheses,
  PencilRuler,
  Puzzle,
  Rows3,
  ScanEye,
  ScrollText,
  SlidersHorizontal,
  Server,
  SquareFunction,
  Table,
  Table2,
  TableRowsSplit,
  Unplug,
  UserRound,
  Workflow,
  Zap,
} from '@lucide/vue'
import { type Component, computed } from 'vue'
import { useI18n } from 'vue-i18n'

import type { FileFormat } from '@/api/generated/FileFormat'
import { levelNames } from '@/api/namespaceLevels'
import type { SessionStatus } from '@/api/querySession/state'

import type { EntryKind, NavigatorNode } from './navigatorNodes'
import type { TableSort } from '@/stores/navigator'
import ConnectionFlavorBadge from '@/components/connections/ConnectionFlavorBadge.vue'
import ConnectionSchemeBadge from '@/components/connections/ConnectionSchemeBadge.vue'
import { ENGINE_TYPES } from '@/components/connections/sourceTypes'
import UiButton from '@/components/ui/UiButton.vue'
import UiDropdownMenu from '@/components/ui/UiDropdownMenu.vue'
import type { MenuItem } from '@/components/ui/menuItem'
import { type Tooltip, vTooltip } from '@/components/ui/tooltip'

const { t } = useI18n()

const props = defineProps<{
  /**
   * Node shown on the line.
   */
  node: NavigatorNode
  /**
   * Is the node open? Changes its chevron and the icon of a folder.
   */
  expanded: boolean
  /**
   * Choices of the "⋮" menu, `null` for a node without a menu.
   */
  menu: MenuItem[] | null
  /**
   * Stage of the active editor's session, when the node belongs to its
   * source; `null` otherwise.
   */
  session?: SessionStatus | null
  /**
   * Does the navigator show the comments of the objects?
   */
  comments?: boolean
}>()

const emit = defineEmits<{
  /**
   * The button of the line asks to act on its node, as Ctrl+click does.
   */
  act: []
  /**
   * The button of the line asks to close the session of the active editor.
   */
  disconnect: []
  /**
   * A button of a "Tables" folder asks to sort its tables.
   */
  'sort-tables': [sort: TableSort]
}>()

/**
 * Buttons of a "Tables" folder, one per order of its tables.
 */
const tableSorts = computed(() => [
  { sort: 'name' as const, icon: ArrowUpAZ, label: t('navigator.sort.name') },
  { sort: 'rows' as const, icon: ArrowDownWideNarrow, label: t('navigator.sort.rows') },
])

/**
 * Tooltip of the disconnect button, by stage of the active editor's session.
 *
 * @param session Stage of the session on the line's source, `null` without one.
 */
function disconnectTip(session: SessionStatus | null): Tooltip {
  if (session === 'ready') {
    return {
      title: t('navigator.disconnect.title'),
      description: t('navigator.disconnect.ready'),
    }
  }
  if (session === 'running') {
    return {
      title: t('navigator.disconnect.title'),
      description: t('navigator.disconnect.running'),
    }
  }
  return {
    title: t('navigator.disconnect.title'),
    description: t('navigator.disconnect.none'),
  }
}

/**
 * Names of the level of a database node (`cette base`, `ce schéma`).
 */
const level = computed(() => levelNames(props.node.level ?? 'database'))

/**
 * Button of the line, shown on hover: on a source or the current database,
 * closes the session of the active editor; on another database, makes it the
 * current database; on a table or a view, shows its content; on an index,
 * writes the operations on it. `null` for the other nodes.
 */
const action = computed(() => {
  if (props.node.role === 'source' || (props.node.role === 'database' && props.node.current)) {
    const session = props.session ?? null
    return {
      icon: Unplug,
      label: t('navigator.disconnect.title'),
      tooltip: disconnectTip(session),
      disabled: session !== 'ready',
      event: 'disconnect' as const,
    }
  }
  if (props.node.role === 'database' && props.node.usable === true) {
    return {
      icon: DatabaseZap,
      label: t('navigator.use.title', { level: level.value.this }),
      tooltip: {
        title: t('navigator.use.title', { level: level.value.this }),
        description: t('navigator.use.description', { level: level.value.current }),
      },
    }
  }
  if (props.node.table !== undefined) {
    return {
      icon: Rows3,
      label: t('navigator.content.title'),
      tooltip: {
        title: t('navigator.content.title'),
        description: t('navigator.content.description'),
      },
    }
  }
  if (props.node.file !== undefined && props.node.file.format !== 'database') {
    return {
      icon: Rows3,
      label: t('navigator.content.title'),
      tooltip: {
        title: t('navigator.content.title'),
        description: t('navigator.content.description'),
      },
    }
  }
  if (props.node.index !== undefined) {
    return {
      icon: PencilRuler,
      label: t('navigator.index.label'),
      tooltip: {
        title: t('navigator.index.title'),
        description: t('navigator.index.description'),
      },
    }
  }
  return null
})

/**
 * Icon of the catalog nodes, according to their nature (folder apart: its
 * icon depends on its opening).
 */
const ENTRY_ICONS: Record<Exclude<EntryKind, 'folder'>, Component> = {
  table: Table,
  view: Eye,
  procedure: ScrollText,
  event: CalendarClock,
  function: SquareFunction,
  sequence: ArrowUp01,
  macro: Parentheses,
  'table-macro': Table2,
  type: Blocks,
  'partitioned-table': TableRowsSplit,
  'materialized-view': ScanEye,
  'foreign-table': Globe,
  dictionary: BookA,
  role: UserRound,
  tablespace: HardDrive,
  extension: Puzzle,
  'event-trigger': Workflow,
  column: Columns3,
  index: ListOrdered,
  projection: Copy,
  storage: SlidersHorizontal,
  'foreign-key': Link,
  trigger: Zap,
  file: FileText,
  loading: LoaderCircle,
}

/**
 * Icon of a file of an allowed folder, by its format.
 */
const FILE_ICONS: Record<FileFormat, Component> = {
  parquet: FileBox,
  csv: FileText,
  json: FileBraces,
  excel: FileSpreadsheet,
  database: Database,
}

/**
 * Icon and color of the sign after a label, by its kind.
 */
const MARKERS = {
  forbidden: { icon: Ban, color: 'text-error' },
  missing: { icon: PackageX, color: 'text-warning' },
} as const

/**
 * Icon of a node, before its label: each level has its own (source,
 * database, open or closed folder, table, view, column...), a spinning
 * circle while a source's catalog is being received. A column has a
 * single icon, which tells its key: a key for the primary key, a link for a
 * foreign key, the column icon otherwise.
 *
 * @param node Node of the tree.
 * @param expanded Is the node open?
 */
function nodeIcon(node: NavigatorNode, expanded: boolean): Component {
  switch (node.role) {
    case 'source':
      // The icon of its kind of source, that of the connections manager; a
      // spinning circle replaces it while its catalog is being received.
      if (node.receiving) {
        return LoaderCircle
      }
      return node.engine === undefined ? Server : ENGINE_TYPES[node.engine].icon
    case 'database':
      // A schema of a catalog (DuckDB): the catalog carries the database.
      return node.namespace.length > 1 ? Layers2 : Database
  }
  if (node.file !== undefined) {
    return FILE_ICONS[node.file.format]
  }
  if (node.column?.primaryKey) {
    return KeyRound
  }
  if (node.column?.foreignKey) {
    return Link
  }
  if (node.entry === undefined || node.entry === 'folder') {
    return expanded ? FolderOpen : Folder
  }
  return ENTRY_ICONS[node.entry]
}

/**
 * Name of a column's key icon and of a source's spinning circle, for screen
 * readers; none for the other icons, which repeat the label.
 *
 * @param node Node of the tree.
 */
function iconLabel(node: NavigatorNode): string | undefined {
  if (node.receiving) {
    return t('navigator.icon.loading')
  }
  if (node.column?.primaryKey) {
    return t('navigator.icon.primary_key')
  }
  return node.column?.foreignKey ? t('navigator.icon.foreign_key') : undefined
}
</script>

<template>
  <component
    :is="expanded ? ChevronDown : ChevronRight"
    v-if="node.children?.length"
    class="size-4 shrink-0 text-fg-faint"
  />
  <span v-else class="size-4 shrink-0" />
  <component
    :is="nodeIcon(node, expanded)"
    class="size-5 shrink-0 text-fg-secondary"
    :aria-label="iconLabel(node)"
    :class="{ 'animate-spin': node.entry === 'loading' || node.receiving }"
  />

  <!-- Column: name (bold if indexed), type and nullability. -->
  <span v-if="node.column" class="tree-label flex min-w-0 flex-1 items-center">
    <span class="flex min-w-0 flex-1 items-center gap-4">
      <span
        class="flex-none font-bold text-trim"
        :style="{ minWidth: `${node.column.nameWidth}ch` }"
      >
        <span :class="{ 'font-normal': !node.column.indexed }">
          {{ node.column.name }}
        </span>
      </span>
      <span class="truncate text-sm text-fg-faint text-trim" v-tooltip="node.column.details">
        {{ node.column.details }}
      </span>
      <span
        v-if="comments && node.comment"
        class="min-w-0 flex-1 basis-0 truncate text-sm text-fg-faint italic text-trim"
      >
        {{ node.comment }}
      </span>
    </span>
  </span>
  <!--
    Other nodes: label, the protocol of a database held in files, then the
    note if any (UNIQUE, row count of a table, its digits of equal width), the
    comment when shown, in the room the label leaves, and for a source the
    badge of the server's flavor, right after the name, whose tooltip gives the name and version
    of the server. The whole takes the room left, which pushes the menu to
    the end of the line.
  -->
  <span v-else class="flex min-w-0 flex-1 items-center gap-3">
    <span
      class="tree-label flex min-w-0 items-center gap-4"
      :class="{
        'current-database': node.current,
        'chosen-source': node.chosen,
        'font-bold': node.current || node.chosen || node.unique,
      }"
    >
      <span class="truncate text-trim">{{ node.label }}</span>
      <connection-scheme-badge v-if="node.pill" :scheme="node.pill" />
      <span
        v-if="node.note"
        class="shrink-0 text-sm font-normal text-fg-faint tabular-nums text-trim"
      >
        {{ node.note }}
      </span>
      <component
        :is="MARKERS[node.marker.kind].icon"
        v-if="node.marker"
        v-tooltip="{ title: node.marker.title, description: node.marker.description }"
        class="size-4 shrink-0"
        :class="MARKERS[node.marker.kind].color"
        :aria-label="node.marker.title"
        role="img"
      />
    </span>
    <span
      v-if="comments && node.comment"
      class="min-w-0 flex-1 basis-0 truncate text-sm text-fg-faint italic text-trim"
    >
      {{ node.comment }}
    </span>
    <connection-flavor-badge
      v-if="node.badge"
      :flavor="node.badge"
      :version="node.badgeVersion ?? null"
    />
  </span>

  <!--
    "Tables" folder: its two orders, shown on hovering; the order by row
    count stays shown when chosen, as it explains the order of the list.
  -->
  <span
    v-if="node.tableSort"
    role="group"
    :aria-label="$t('navigator.sort.label')"
    class="flex shrink-0 items-center"
  >
    <ui-button
      v-for="choice in tableSorts"
      :key="choice.sort"
      :icon="choice.icon"
      variant="ghost"
      small
      :tone="node.tableSort === choice.sort ? 'primary' : 'neutral'"
      :aria-pressed="node.tableSort === choice.sort"
      :aria-label="choice.label"
      :class="{
        'invisible group-hover:visible group-focus-visible:visible':
          choice.sort === 'name' || node.tableSort !== 'rows',
      }"
      @click.stop="node.tableSort !== choice.sort && emit('sort-tables', choice.sort)"
      @keydown.stop
    />
  </span>

  <!--
    On hovering a database, a table or an index: acts on it, like Ctrl+click;
    on a source or the current database: closes the active editor's session.
  -->
  <ui-button
    v-if="action"
    v-tooltip="action.tooltip"
    :icon="action.icon"
    variant="ghost"
    small
    :aria-label="action.label"
    :disabled="'disabled' in action && action.disabled"
    class="invisible group-hover:visible group-focus-visible:visible"
    @click.stop="'event' in action ? emit('disconnect') : emit('act')"
    @keydown.stop
  />

  <ui-dropdown-menu v-if="menu" :items="menu">
    <ui-button
      :icon="EllipsisVertical"
      variant="ghost"
      small
      :aria-label="$t('navigator.actions')"
      class="node-menu invisible group-hover:visible group-focus-visible:visible data-[state=open]:visible"
      @click.stop
      @keydown.stop
    />
  </ui-dropdown-menu>
</template>
