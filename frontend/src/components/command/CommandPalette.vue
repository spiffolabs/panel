<script setup lang="ts">
import { computed, nextTick, ref, watch, type Component } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import {
  Archive,
  ArrowRight,
  Blocks,
  CornerDownLeft,
  LayoutDashboard,
  Megaphone,
  Plus,
  Play,
  RotateCw,
  Save,
  Search,
  Server,
  Settings2,
  SlidersHorizontal,
  Square,
  Terminal,
  Users,
  Wrench,
} from 'lucide-vue-next';
import { useUiStore } from '@/stores/ui';
import { useServersStore } from '@/stores/servers';
import { humanizeError } from '@/lib/api';
import type { ServerAction } from '@/types/api';

interface PaletteItem {
  id: string;
  label: string;
  description: string;
  icon: Component;
  group: 'Navigate' | 'Actions' | 'Servers';
  to?: string;
  run?: () => void | Promise<void>;
  hint?: string;
}

const ui = useUiStore();
const servers = useServersStore();
const router = useRouter();
const route = useRoute();

const query = ref('');
const activeIndex = ref(0);
const inputRef = ref<HTMLInputElement | null>(null);
const listRef = ref<HTMLElement | null>(null);

function serverPath(section: string): string {
  return servers.currentId ? `/servers/${servers.currentId}/${section}` : '/system';
}

function serverAction(action: ServerAction, label: string) {
  return () => performAction(action, label);
}

async function performAction(action: ServerAction, label: string) {
  if (action === 'stop' || action === 'restart') {
    const confirmed = await ui.confirm({
      title: `${label} ${servers.current?.name ?? 'server'}?`,
      consequence:
        action === 'stop'
          ? 'The world is saved, then the server shuts down. Everyone online is disconnected.'
          : 'The world is saved, the server restarts, and everyone reconnects. Expect a short outage.',
      confirmLabel: label,
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  try {
    const response = await servers.act(action);
    ui.success(`${label} requested`, response.message);
  } catch (error) {
    ui.error(`Could not ${action} the server`, humanizeError(error));
  }
}

const groups = computed<Array<{ label: 'Navigate' | 'Actions' | 'Servers'; items: PaletteItem[] }>>(() => {
  const current = servers.current;
  const running = current?.status === 'running';
  const stopped = current?.status === 'stopped' || current?.status === 'error';

  const navigate: PaletteItem[] = current
    ? [
        {
          id: 'nav-dashboard',
          label: 'Dashboard',
          description: 'Live overview, health and quick actions',
          icon: LayoutDashboard,
          group: 'Navigate',
          to: serverPath('dashboard'),
          hint: 'G D',
        },
        {
          id: 'nav-console',
          label: 'Console',
          description: 'Log stream, commands and history',
          icon: Terminal,
          group: 'Navigate',
          to: serverPath('console'),
          hint: 'G C',
        },
        {
          id: 'nav-players',
          label: 'Players',
          description: 'Kick, ban, whitelist and inspect survivors',
          icon: Users,
          group: 'Navigate',
          to: serverPath('players'),
          hint: 'G P',
        },
        {
          id: 'nav-mods',
          label: 'Mods',
          description: 'Workshop subscriptions and load order',
          icon: Blocks,
          group: 'Navigate',
          to: serverPath('mods'),
          hint: 'G M',
        },
        {
          id: 'nav-config',
          label: 'Configuration',
          description: 'INI, SandboxVars and raw editors',
          icon: SlidersHorizontal,
          group: 'Navigate',
          to: serverPath('config'),
        },
        {
          id: 'nav-backups',
          label: 'Backups',
          description: 'Archives, restore and retention',
          icon: Archive,
          group: 'Navigate',
          to: serverPath('backups'),
          hint: 'G B',
        },
        {
          id: 'nav-settings',
          label: 'Server settings',
          description: 'Identity, ports, limits and schedules',
          icon: Settings2,
          group: 'Navigate',
          to: serverPath('settings'),
          hint: 'G S',
        },
      ]
    : [];
  navigate.push({
    id: 'nav-system',
    label: 'System',
    description: 'Docker, Steam, storage, audit and panel settings',
    icon: Server,
    group: 'Navigate',
    to: '/system',
    hint: 'G I',
  });

  const actions: PaletteItem[] = current
    ? [
        ...(stopped
          ? [
              {
                id: 'act-start',
                label: 'Start server',
                description: `Boot ${current.name} and connect RCON`,
                icon: Play,
                group: 'Actions' as const,
                run: serverAction('start', 'Start'),
              },
            ]
          : []),
        ...(running
          ? [
              {
                id: 'act-stop',
                label: 'Stop server',
                description: 'Save the world and shut down',
                icon: Square,
                group: 'Actions' as const,
                run: serverAction('stop', 'Stop'),
              },
              {
                id: 'act-restart',
                label: 'Restart server',
                description: 'Save-first restart with automatic reconnect',
                icon: RotateCw,
                group: 'Actions' as const,
                run: serverAction('restart', 'Restart'),
              },
              {
                id: 'act-save',
                label: 'Save world',
                description: 'Flush the current world state over RCON',
                icon: Save,
                group: 'Actions' as const,
                run: serverAction('save', 'Save'),
              },
              {
                id: 'act-backup',
                label: 'Create backup',
                description: 'Open the backup composer',
                icon: Archive,
                group: 'Actions' as const,
                to: `${serverPath('backups')}?create=1`,
              },
              {
                id: 'act-broadcast',
                label: 'Send broadcast',
                description: 'Message every player in-game',
                icon: Megaphone,
                group: 'Actions' as const,
                to: `${serverPath('players')}?broadcast=1`,
              },
            ]
          : []),
        {
          id: 'act-mods',
          label: 'Add workshop mods',
          description: 'Paste workshop IDs or search Steam',
          icon: Plus,
          group: 'Actions',
          to: `${serverPath('mods')}?add=1`,
        },
        {
          id: 'act-config',
          label: 'Open raw editor',
          description: 'Edit servertest.ini or SandboxVars.lua',
          icon: Wrench,
          group: 'Actions',
          to: `${serverPath('config')}?tab=raw`,
        },
      ]
    : [];

  const serverItems: PaletteItem[] = servers.items.map((server) => ({
    id: `server-${server.id}`,
    label: server.name,
    description: `${server.status} · ${server.game.playersOnline}/${server.game.maxPlayers} online · ${server.game.mapName.split(',')[0]}`,
    icon: Server,
    group: 'Servers',
    run: async () => {
      if (server.id === servers.currentId) return;
      try {
        await servers.selectServer(server.id);
        if (servers.currentId !== server.id) return;
        const section = route.name === 'system' || route.name === 'welcome' ? 'dashboard' : ((route.meta.section as string) ?? 'dashboard');
        await router.push(`/servers/${server.id}/${section}`);
      } catch (error) {
        ui.error('Could not switch server', humanizeError(error));
      }
    },
  }));

  return [
    { label: 'Navigate' as const, items: navigate },
    { label: 'Actions' as const, items: actions },
    { label: 'Servers' as const, items: serverItems },
  ].filter((group) => group.items.length > 0);
});

const filteredGroups = computed(() => {
  const needle = query.value.trim().toLowerCase();
  if (!needle) return groups.value;
  return groups.value
    .map((group) => ({
      ...group,
      items: group.items.filter(
        (item) =>
          item.label.toLowerCase().includes(needle) ||
          item.description.toLowerCase().includes(needle) ||
          group.label.toLowerCase().includes(needle),
      ),
    }))
    .filter((group) => group.items.length > 0);
});

const flatItems = computed(() => filteredGroups.value.flatMap((group) => group.items));

const indexedGroups = computed(() => {
  let running = 0;
  return filteredGroups.value.map((group) => ({
    ...group,
    items: group.items.map((item) => ({ item, index: running++ })),
  }));
});

watch(query, () => {
  activeIndex.value = 0;
});

watch(activeIndex, async (index) => {
  await nextTick();
  const list = listRef.value;
  const active = list?.querySelector<HTMLElement>(`[data-palette-index="${index}"]`);
  active?.scrollIntoView({ block: 'nearest' });
});

watch(
  () => ui.paletteOpen,
  async (open) => {
    if (open) {
      query.value = '';
      activeIndex.value = 0;
      await nextTick();
      inputRef.value?.focus();
    }
  },
);

function close() {
  ui.togglePalette(false);
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault();
    close();
    return;
  }
  if (event.key === 'ArrowDown') {
    event.preventDefault();
    if (!flatItems.value.length) return;
    activeIndex.value = (activeIndex.value + 1) % flatItems.value.length;
    return;
  }
  if (event.key === 'ArrowUp') {
    event.preventDefault();
    if (!flatItems.value.length) return;
    activeIndex.value = (activeIndex.value - 1 + flatItems.value.length) % flatItems.value.length;
    return;
  }
  if (event.key === 'Enter') {
    event.preventDefault();
    const item = flatItems.value[activeIndex.value];
    if (item) void execute(item);
  }
}

async function execute(item: PaletteItem) {
  close();
  if (item.to) {
    await router.push(item.to);
    return;
  }
  if (item.run) await item.run();
}

function groupIconTone(group: string) {
  if (group === 'Actions') return 'text-orange';
  if (group === 'Servers') return 'text-cyan';
  return 'text-muted';
}
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="opacity-0"
      leave-active-class="transition duration-100 ease-in"
      leave-to-class="opacity-0"
    >
      <div
        v-if="ui.paletteOpen"
        class="fixed inset-0 z-[100] flex items-start justify-center overflow-y-auto p-4 pt-[10vh] sm:pt-[14vh]"
        @keydown="onKeydown"
      >
        <div class="fixed inset-0 bg-[#040705]/80 backdrop-blur-[3px]" aria-hidden="true" @click="close" />
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Command palette"
          class="relative w-full max-w-[640px] overflow-hidden rounded-lg border border-linehi bg-panel shadow-lift"
        >
          <div class="h-px bg-gradient-to-r from-transparent via-orange/70 to-transparent" />
          <div class="flex items-center gap-3 border-b border-line px-4">
            <Search :size="16" class="shrink-0 text-orange" />
            <input
              ref="inputRef"
              v-model="query"
              type="text"
              placeholder="Search pages, actions, servers…"
              class="h-12 w-full bg-transparent font-sans text-[14px] text-ink outline-none placeholder:text-faint"
              aria-label="Search commands"
              autocomplete="off"
              spellcheck="false"
            />
            <span class="kbd shrink-0">ESC</span>
          </div>

          <div ref="listRef" class="max-h-[54vh] overflow-y-auto p-1.5 scroll-thin" role="listbox" aria-label="Commands">
            <div v-if="!flatItems.length" class="px-4 py-10 text-center">
              <p class="text-[13px] font-medium text-ink">No matching commands</p>
              <p class="mt-1 text-[11px] text-faint">Try a page name, an action, or a server.</p>
            </div>

            <template v-for="group in indexedGroups" :key="group.label">
              <p class="px-2.5 pb-1 pt-2.5 font-mono text-[9px] uppercase tracking-[0.18em] text-faint">
                {{ group.label }}
              </p>
              <button
                v-for="{ item, index } in group.items"
                :key="item.id"
                type="button"
                role="option"
                :aria-selected="index === activeIndex"
                :data-palette-index="index"
                class="flex w-full items-center gap-3 rounded px-2.5 py-2 text-left transition-colors"
                :class="
                  index === activeIndex
                    ? 'bg-panel2 text-ink'
                    : 'text-muted hover:bg-panel2/60 hover:text-ink'
                "
                @mouseenter="activeIndex = index"
                @click="execute(item)"
              >
                <span
                  class="flex h-7 w-7 shrink-0 items-center justify-center rounded border"
                  :class="
                    index === activeIndex
                      ? 'border-orange/30 bg-orange/[0.08] text-orange'
                      : 'border-line bg-elev'
                  "
                >
                  <component :is="item.icon" :size="14" :stroke-width="1.8" />
                </span>
                <span class="min-w-0 flex-1">
                  <span class="flex items-center gap-2">
                    <span class="truncate text-[12.5px] font-medium">{{ item.label }}</span>
                    <span
                      v-if="item.id === `server-${servers.currentId}`"
                      class="font-mono text-[8px] uppercase tracking-widest text-orange"
                    >
                      current
                    </span>
                  </span>
                  <span class="mt-0.5 block truncate text-[10.5px] text-faint">{{ item.description }}</span>
                </span>
                <kbd v-if="item.hint" class="hidden shrink-0 font-mono text-[9px] text-faint sm:block">
                  {{ item.hint }}
                </kbd>
                <ArrowRight
                  v-else
                  :size="12"
                  class="shrink-0 transition-opacity"
                  :class="index === activeIndex ? 'text-orange opacity-100' : 'opacity-0'"
                />
              </button>
            </template>
          </div>

          <div class="flex items-center justify-between border-t border-line bg-elev/60 px-4 py-2">
            <div class="flex items-center gap-3 font-mono text-[9px] uppercase tracking-wider text-faint">
              <span class="flex items-center gap-1"><span class="kbd">↑</span><span class="kbd">↓</span> navigate</span>
              <span class="flex items-center gap-1"><CornerDownLeft :size="10" /> select</span>
            </div>
            <span class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Spiffo command</span>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>