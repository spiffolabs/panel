<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch, type Component } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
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
import { lockScroll, unlockScroll } from '@/lib/scrollLock';
import type { ServerAction } from '@/types/api';

interface PaletteItem {
  id: string;
  label: string;
  description: string;
  icon: Component;
  group: 'navigate' | 'actions' | 'servers';
  to?: string;
  run?: () => void | Promise<void>;
  hint?: string;
}

const ui = useUiStore();
const servers = useServersStore();
const router = useRouter();
const route = useRoute();

const { t } = useI18n();
const query = ref('');
const activeIndex = ref(0);
const inputRef = ref<HTMLInputElement | null>(null);
const listRef = ref<HTMLElement | null>(null);
const dialogRef = ref<HTMLElement | null>(null);
let previousFocus: HTMLElement | null = null;
let scrollLocked = false;

function serverPath(section: string): string {
  return servers.currentId ? `/servers/${servers.currentId}/${section}` : '/system';
}

function serverAction(action: ServerAction, label: string) {
  return () => performAction(action, label);
}

async function performAction(action: ServerAction, label: string) {
  const name = servers.current?.name ?? t('common.server');
  if (action === 'stop' || action === 'restart') {
    const confirmed = await ui.confirm({
      title: action === 'stop'
        ? t('palette.actions.confirmStopTitle', { name })
        : t('palette.actions.confirmRestartTitle', { name }),
      consequence:
        action === 'stop'
          ? t('palette.actions.stopConsequence')
          : t('palette.actions.restartConsequence'),
      confirmLabel: label,
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  try {
    const response = await servers.act(action);
    ui.success(t('palette.actions.requested', { label }), response.message);
  } catch (error) {
    ui.error(t('palette.actions.couldNot', { action: actionLabel(action) }), humanizeError(error));
  }
}

function actionLabel(action: ServerAction): string {
  return t(`stores.servers.actionNames.${action}` as never);
}

function statusLabel(status: string): string {
  const known = ['running', 'starting', 'stopping', 'restarting', 'error', 'stopped'];
  return known.includes(status) ? t(`serverSwitcher.status.${status}` as never) : status;
}

const groups = computed<Array<{ label: 'navigate' | 'actions' | 'servers'; groupLabel: string; items: PaletteItem[] }>>(() => {
  const current = servers.current;
  const running = current?.status === 'running';
  const stopped = current?.status === 'stopped' || current?.status === 'error';

  const navigate: PaletteItem[] = current
    ? [
        {
          id: 'nav-dashboard',
          label: t('palette.nav.dashboard.label'),
          description: t('palette.nav.dashboard.description'),
          icon: LayoutDashboard,
          group: 'navigate',
          to: serverPath('dashboard'),
          hint: 'G D',
        },
        {
          id: 'nav-console',
          label: t('palette.nav.console.label'),
          description: t('palette.nav.console.description'),
          icon: Terminal,
          group: 'navigate',
          to: serverPath('console'),
          hint: 'G C',
        },
        {
          id: 'nav-players',
          label: t('palette.nav.players.label'),
          description: t('palette.nav.players.description'),
          icon: Users,
          group: 'navigate',
          to: serverPath('players'),
          hint: 'G P',
        },
        {
          id: 'nav-mods',
          label: t('palette.nav.mods.label'),
          description: t('palette.nav.mods.description'),
          icon: Blocks,
          group: 'navigate',
          to: serverPath('mods'),
          hint: 'G M',
        },
        {
          id: 'nav-config',
          label: t('palette.nav.config.label'),
          description: t('palette.nav.config.description'),
          icon: SlidersHorizontal,
          group: 'navigate',
          to: serverPath('config'),
        },
        {
          id: 'nav-backups',
          label: t('palette.nav.backups.label'),
          description: t('palette.nav.backups.description'),
          icon: Archive,
          group: 'navigate',
          to: serverPath('backups'),
          hint: 'G B',
        },
        {
          id: 'nav-settings',
          label: t('palette.nav.settings.label'),
          description: t('palette.nav.settings.description'),
          icon: Settings2,
          group: 'navigate',
          to: serverPath('settings'),
          hint: 'G S',
        },
      ]
    : [];
  navigate.push({
    id: 'nav-system',
    label: t('palette.nav.system.label'),
    description: t('palette.nav.system.description'),
    icon: Server,
    group: 'navigate',
    to: '/system',
    hint: 'G I',
  });

  const actions: PaletteItem[] = current
    ? [
        ...(stopped
          ? [
              {
                id: 'act-start',
                label: t('palette.actions.start.label'),
                description: t('palette.actions.start.description', { name: current.name }),
                icon: Play,
                group: 'actions' as const,
                run: serverAction('start', t('palette.actions.actionStart')),
              },
            ]
          : []),
        ...(running
          ? [
              {
                id: 'act-stop',
                label: t('palette.actions.stop.label'),
                description: t('palette.actions.stop.description'),
                icon: Square,
                group: 'actions' as const,
                run: serverAction('stop', t('palette.actions.actionStop')),
              },
              {
                id: 'act-restart',
                label: t('palette.actions.restart.label'),
                description: t('palette.actions.restart.description'),
                icon: RotateCw,
                group: 'actions' as const,
                run: serverAction('restart', t('palette.actions.actionRestart')),
              },
              {
                id: 'act-save',
                label: t('palette.actions.save.label'),
                description: t('palette.actions.save.description'),
                icon: Save,
                group: 'actions' as const,
                run: serverAction('save', t('palette.actions.actionSave')),
              },
              {
                id: 'act-backup',
                label: t('palette.actions.backup.label'),
                description: t('palette.actions.backup.description'),
                icon: Archive,
                group: 'actions' as const,
                to: `${serverPath('backups')}?create=1`,
              },
              {
                id: 'act-broadcast',
                label: t('palette.actions.broadcast.label'),
                description: t('palette.actions.broadcast.description'),
                icon: Megaphone,
                group: 'actions' as const,
                to: `${serverPath('players')}?broadcast=1`,
              },
            ]
          : []),
        {
          id: 'act-mods',
          label: t('palette.actions.mods.label'),
          description: t('palette.actions.mods.description'),
          icon: Plus,
          group: 'actions',
          to: `${serverPath('mods')}?add=1`,
        },
        {
          id: 'act-config',
          label: t('palette.actions.config.label'),
          description: t('palette.actions.config.description'),
          icon: Wrench,
          group: 'actions',
          to: `${serverPath('config')}?tab=raw`,
        },
      ]
    : [];

  const serverItems: PaletteItem[] = servers.items.map((server) => ({
    id: `server-${server.id}`,
    label: server.name,
    description: t('palette.actions.serverDescription', {
      status: statusLabel(server.status),
      players: server.game.playersOnline,
      max: server.game.maxPlayers,
      map: server.game.mapName.split(',')[0],
    }),
    icon: Server,
    group: 'servers',
    run: async () => {
      if (server.id === servers.currentId) return;
      try {
        await servers.selectServer(server.id);
        if (servers.currentId !== server.id) return;
        const section = route.name === 'system' || route.name === 'welcome' ? 'dashboard' : ((route.meta.section as string) ?? 'dashboard');
        await router.push(`/servers/${server.id}/${section}`);
      } catch (error) {
        ui.error(t('serverSwitcher.couldNotSwitch'), humanizeError(error));
      }
    },
  }));

  return [
    { label: 'navigate' as const, groupLabel: t('palette.groups.navigate'), items: navigate },
    { label: 'actions' as const, groupLabel: t('palette.groups.actions'), items: actions },
    { label: 'servers' as const, groupLabel: t('palette.groups.servers'), items: serverItems },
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
          group.groupLabel.toLowerCase().includes(needle),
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
      previousFocus = document.activeElement as HTMLElement | null;
      query.value = '';
      activeIndex.value = 0;
      if (!scrollLocked) {
        lockScroll();
        scrollLocked = true;
      }
      await nextTick();
      inputRef.value?.focus();
    } else {
      if (scrollLocked) {
        unlockScroll();
        scrollLocked = false;
      }
      const previous = previousFocus;
      previousFocus = null;
      if (previous?.isConnected) previous.focus();
    }
  },
);

function close() {
  ui.togglePalette(false);
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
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
    return;
  }
  if (event.key === 'Tab' && dialogRef.value) {
    const focusable = Array.from(
      dialogRef.value.querySelectorAll<HTMLElement>(
        'button:not([disabled]), input:not([disabled]), [href], [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((element) => element.offsetParent !== null);
    if (!focusable.length) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && (document.activeElement === first || document.activeElement === inputRef.value)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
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
  if (group === 'actions') return 'text-orange';
  if (group === 'servers') return 'text-cyan';
  return 'text-muted';
}

onBeforeUnmount(() => {
  if (scrollLocked) {
    unlockScroll();
    scrollLocked = false;
  }
});
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition duration-[140ms] ease-standard"
      enter-from-class="opacity-0"
      leave-active-class="transition duration-100 ease-exit"
      leave-to-class="opacity-0"
    >
      <div
        v-if="ui.paletteOpen"
        class="fixed inset-0 z-[100] flex items-start justify-center overflow-y-auto p-4 pt-[10vh] sm:pt-[14vh]"
        @keydown="onKeydown"
      >
        <div class="fixed inset-0 bg-overlay" aria-hidden="true" @click="close" />
        <div
          ref="dialogRef"
          role="dialog"
          aria-modal="true"
          :aria-label="t('palette.dialogLabel')"
          class="relative w-full max-w-[680px] animate-slide-up overflow-hidden rounded-xl border border-linehi bg-panel shadow-lift"
        >
          <div class="flex items-center gap-3 border-b border-line px-5">
            <Search :size="20" class="shrink-0 text-blood-hi" />
            <input
              ref="inputRef"
              v-model="query"
              type="text"
              :placeholder="t('palette.placeholder')"
              class="h-14 w-full bg-transparent font-sans text-[16px] text-ink outline-none placeholder:text-faint"
              :aria-label="t('palette.searchLabel')"
              :aria-activedescendant="flatItems[activeIndex] ? `palette-option-${activeIndex}` : undefined"
              autocomplete="off"
              spellcheck="false"
            />
            <span class="kbd shrink-0">ESC</span>
          </div>

          <div ref="listRef" class="max-h-[56vh] overflow-y-auto p-2 scroll-thin" role="listbox" :aria-label="t('palette.listLabel')">
            <div v-if="!flatItems.length" class="px-4 py-12 text-center">
              <p class="text-[15px] font-semibold text-ink">{{ t('palette.noMatches') }}</p>
              <p class="mt-1.5 text-[13px] text-faint">{{ t('palette.noMatchesHint') }}</p>
            </div>

            <template v-for="group in indexedGroups" :key="group.label">
              <p class="px-3 pb-1.5 pt-3 font-mono text-[12px] font-semibold tracking-[0.04em] text-faint">
                {{ group.groupLabel }}
              </p>
              <button
                v-for="{ item, index } in group.items"
                :key="item.id"
                type="button"
                :id="`palette-option-${index}`"
                role="option"
                :aria-selected="index === activeIndex"
                :data-palette-index="index"
                class="flex w-full items-center gap-3 rounded-md px-3 py-2.5 text-left transition-colors"
                :class="
                  index === activeIndex
                    ? 'bg-blood/[0.12] text-ink'
                    : 'text-muted hover:bg-panel2/70 hover:text-ink'
                "
                @mouseenter="activeIndex = index"
                @click="execute(item)"
              >
                <span
                  class="flex h-9 w-9 shrink-0 items-center justify-center rounded-md border"
                  :class="
                    index === activeIndex
                      ? 'border-blood/50 bg-blood/10 text-blood-hi'
                      : 'border-line bg-elev'
                  "
                >
                  <component :is="item.icon" :size="16" :stroke-width="1.8" />
                </span>
                <span class="min-w-0 flex-1">
                  <span class="flex items-center gap-2">
                    <span class="truncate text-[15px] font-medium">{{ item.label }}</span>
                    <span
                      v-if="item.id === `server-${servers.currentId}`"
                      class="font-mono text-[12px] font-semibold tracking-[0.04em] text-blood-hi"
                    >
                      {{ t('palette.current') }}
                    </span>
                  </span>
                  <span class="mt-0.5 block truncate text-[13px] text-muted">{{ item.description }}</span>
                </span>
                <kbd v-if="item.hint" class="hidden shrink-0 font-mono text-[12px] text-faint sm:block">
                  {{ item.hint }}
                </kbd>
                <ArrowRight
                  v-else
                  :size="14"
                  class="shrink-0 transition-opacity"
                  :class="index === activeIndex ? 'text-blood-hi opacity-100' : 'opacity-0'"
                />
              </button>
            </template>
          </div>

          <div class="flex items-center justify-between border-t border-line bg-inset/50 px-5 py-3">
            <div class="flex flex-wrap items-center gap-4 font-mono text-[12px] tracking-[0.03em] text-faint">
              <span class="flex items-center gap-1"><span class="kbd">↑</span><span class="kbd">↓</span> {{ t('palette.navigate') }}</span>
              <span class="flex items-center gap-1.5"><CornerDownLeft :size="12" /> {{ t('palette.select') }}</span>
            </div>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>