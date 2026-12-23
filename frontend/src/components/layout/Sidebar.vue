<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch, type Component } from 'vue';
import { RouterLink, useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  Archive,
  Cpu,
  Gauge,
  HardDrive,
  LayoutDashboard,
  Puzzle,
  Server,
  Settings2,
  SlidersHorizontal,
  Terminal,
  Users,
  X,
} from 'lucide-vue-next';
import SpiffoWordmark from '@/components/brand/SpiffoWordmark.vue';
import ServerSwitcher from './ServerSwitcher.vue';
import { useServersStore } from '@/stores/servers';
import { useAuthStore } from '@/stores/auth';
import { useUiStore } from '@/stores/ui';
import { formatPercent, pct } from '@/lib/format';

const servers = useServersStore();
const auth = useAuthStore();
const ui = useUiStore();
const route = useRoute();
const { t } = useI18n();
const closeButton = ref<HTMLButtonElement | null>(null);
const isDesktop = ref(true);
let navWasOpen = false;
let mediaQuery: MediaQueryList | null = null;

function syncViewport(event?: MediaQueryListEvent) {
  isDesktop.value = event ? event.matches : Boolean(mediaQuery?.matches);
  if (isDesktop.value && ui.mobileNavOpen) ui.closeMobileNav();
}

const navInert = computed(() => !isDesktop.value && !ui.mobileNavOpen);

function onNavKeydown(event: KeyboardEvent) {
  if (event.key !== 'Tab' || isDesktop.value) return;
  const focusable = Array.from(
    document.querySelectorAll<HTMLElement>('#primary-sidebar a[href], #primary-sidebar button:not([disabled])'),
  ).filter((element) => element.offsetParent !== null);
  if (!focusable.length) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

watch(
  () => ui.mobileNavOpen,
  async (open) => {
    if (open) {
      navWasOpen = true;
      await nextTick();
      window.setTimeout(() => {
        if (ui.mobileNavOpen && !isDesktop.value) closeButton.value?.focus();
      }, 0);
    } else if (navWasOpen) {
      navWasOpen = false;
      await nextTick();
      window.setTimeout(() => {
        if (!ui.mobileNavOpen && !isDesktop.value) {
          document.querySelector<HTMLElement>('[data-mobile-nav-trigger]')?.focus();
        }
      }, 0);
    }
  },
);

onMounted(() => {
  mediaQuery = window.matchMedia('(min-width: 1024px)');
  syncViewport();
  mediaQuery.addEventListener('change', syncViewport);
});

onBeforeUnmount(() => {
  mediaQuery?.removeEventListener('change', syncViewport);
});

interface NavItem {
  section: string;
  label: string;
  icon: Component;
  global?: boolean;
}

interface NavGroup {
  key: string;
  label: string;
  items: NavItem[];
}

const navGroups = computed<NavGroup[]>(() => [
  {
    key: 'operations',
    label: t('nav.groups.operations'),
    items: [
      { section: 'dashboard', label: t('nav.dashboard'), icon: LayoutDashboard },
      { section: 'console', label: t('nav.console'), icon: Terminal },
      { section: 'players', label: t('nav.players'), icon: Users },
    ],
  },
  {
    key: 'world',
    label: t('nav.groups.world'),
    items: [
      { section: 'mods', label: t('nav.mods'), icon: Puzzle },
      { section: 'config', label: t('nav.config'), icon: SlidersHorizontal },
      { section: 'backups', label: t('nav.backups'), icon: Archive },
    ],
  },
  {
    key: 'system',
    label: t('nav.groups.system'),
    items: [
      { section: 'settings', label: t('nav.settings'), icon: Settings2 },
      { section: 'system', label: t('nav.system'), icon: Cpu, global: true },
    ],
  },
]);

const activeSection = computed(() => {
  if (route.name === 'system') return 'system';
  return (route.meta.section as string | undefined) ?? '';
});

const stats = computed(() => servers.stats);
const runtime = computed(() => auth.health?.runtime ?? servers.current?.runtime ?? '—');
const version = computed(() => auth.health?.version ?? '0.1.0');
const cpuPercent = computed(() => stats.value?.cpuPercent ?? 0);
const memoryPercent = computed(() =>
  stats.value ? pct(stats.value.memoryUsedMb, stats.value.memoryLimitMb) : 0,
);
const diskPercent = computed(() =>
  stats.value ? pct(stats.value.diskUsedGb, stats.value.diskLimitGb) : 0,
);

function meterColor(percent: number, base = 'bg-olive-hi') {
  if (percent >= 90) return 'bg-red-hi';
  if (percent >= 75) return 'bg-amber';
  return base;
}

function sectionPath(section: string, global = false): string {
  if (global) return '/system';
  if (!servers.currentId) return '/welcome';
  return `/servers/${servers.currentId}/${section}`;
}

function closeNav() {
  ui.closeMobileNav();
}
</script>

<template>
  <div>
    <Transition
      enter-active-class="transition-opacity duration-[160ms] ease-standard"
      enter-from-class="opacity-0"
      leave-active-class="transition-opacity duration-[120ms] ease-exit"
      leave-to-class="opacity-0"
    >
      <div
        v-if="ui.mobileNavOpen"
        class="fixed inset-0 z-[45] bg-overlay lg:hidden"
        aria-hidden="true"
        @click="closeNav"
      />
    </Transition>

    <aside
      id="primary-sidebar"
      class="fixed inset-y-0 left-0 z-50 flex w-[min(320px,88vw)] flex-col border-r border-line bg-panel transition-transform duration-[220ms] ease-snap lg:w-[240px] lg:translate-x-0"
      :class="ui.mobileNavOpen ? 'translate-x-0' : '-translate-x-full'"
      :inert="navInert ? true : undefined"
      :aria-hidden="navInert ? 'true' : undefined"
      :aria-label="t('nav.primaryNavigation')"
      @keydown="onNavKeydown"
    >
      <div class="flex h-16 shrink-0 items-center justify-between border-b border-line/80 px-4">
        <RouterLink
          :to="sectionPath('dashboard')"
          class="rounded focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-orange"
          :aria-label="t('nav.home')"
          @click="closeNav"
        >
          <SpiffoWordmark size="sm" :name="auth.panelName" />
        </RouterLink>
        <button
          ref="closeButton"
          type="button"
          class="flex h-11 w-11 items-center justify-center rounded-md text-muted transition-colors duration-150 hover:bg-panel2 hover:text-ink lg:hidden"
          :aria-label="t('nav.closeNavigation')"
          @click="closeNav"
        >
          <X :size="18" />
        </button>
      </div>

      <div class="border-b border-line/80 px-3 py-3">
        <ServerSwitcher />
      </div>

      <nav class="flex-1 overflow-y-auto px-3 py-2.5 scroll-thin">
        <div v-for="group in navGroups" :key="group.key" class="mb-3 last:mb-0">
          <p class="mb-1 flex items-center gap-2 px-3 font-mono text-[12px] font-semibold tracking-[0.04em] text-faint">
            <span class="h-1 w-1 rounded-full bg-blood shadow-[0_0_0_3px_rgba(129,45,50,0.16)]" aria-hidden="true" />
            {{ group.label }}
          </p>
          <div class="space-y-1">
            <RouterLink
              v-for="item in group.items"
              :key="item.section"
              :to="sectionPath(item.section, item.global)"
              class="group relative flex h-11 items-center gap-3 rounded-md px-3 text-[14px] font-medium transition-[background-color,color] duration-150 ease-standard focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-orange"
              :class="
                activeSection === item.section
                  ? 'bg-blood/[0.12] text-ink'
                  : 'text-muted hover:bg-panel2 hover:text-ink'
              "
              :aria-current="activeSection === item.section ? 'page' : undefined"
              @click="closeNav"
            >
              <span
                class="absolute inset-y-1.5 left-0 w-[3px] origin-center rounded-full bg-blood transition-transform duration-150 ease-snap"
                :class="activeSection === item.section ? 'scale-y-100' : 'scale-y-0'"
                aria-hidden="true"
              />
              <component
                :is="item.icon"
                :size="18"
                :stroke-width="1.8"
                class="shrink-0 transition-colors duration-150"
                :class="activeSection === item.section ? 'text-blood-hi' : 'text-muted group-hover:text-ink'"
              />
              <span class="flex-1">{{ item.label }}</span>
            </RouterLink>
          </div>
        </div>
      </nav>

      <div class="border-t border-line/80 p-3">
        <div class="rounded-md border border-line bg-inset/80 p-3" role="group" :aria-label="t('nav.liveResources')">
          <div class="mb-3 flex items-center justify-between">
            <span class="flex items-center gap-2">
              <Gauge :size="14" class="text-blood-hi" />
              <span class="text-[12px] font-semibold tracking-[0.01em] text-muted">{{ t('nav.liveResources') }}</span>
            </span>
            <span class="h-2 w-2 rounded-full bg-lime" aria-hidden="true" />
          </div>

          <div class="space-y-2.5">
            <div :title="`CPU ${formatPercent(cpuPercent)}`">
              <div class="mb-1.5 flex items-center justify-between font-mono text-[12px] tabular-nums">
                <span class="text-faint">CPU</span>
                <span class="text-ink">{{ formatPercent(cpuPercent) }}</span>
              </div>
              <div class="h-1.5 overflow-hidden rounded-full bg-panel2">
                <div
                  class="h-full rounded-full transition-all duration-700 ease-standard"
                  :class="meterColor(cpuPercent)"
                  :style="{ width: `${Math.max(2, cpuPercent)}%` }"
                />
              </div>
            </div>
            <div :title="`RAM ${stats ? (stats.memoryUsedMb / 1024).toFixed(1) : '—'}/${stats ? (stats.memoryLimitMb / 1024).toFixed(0) : '—'} ${t('units.gb')}`">
              <div class="mb-1.5 flex items-center justify-between font-mono text-[12px] tabular-nums">
                <span class="text-faint">RAM</span>
                <span class="text-ink">
                  {{ stats ? (stats.memoryUsedMb / 1024).toFixed(1) : '—' }}/{{ stats ? (stats.memoryLimitMb / 1024).toFixed(0) : '—' }} {{ t('units.gb') }}
                </span>
              </div>
              <div class="h-1.5 overflow-hidden rounded-full bg-panel2">
                <div
                  class="h-full rounded-full transition-all duration-700 ease-standard"
                  :class="meterColor(memoryPercent, 'bg-cyan')"
                  :style="{ width: `${Math.max(2, memoryPercent)}%` }"
                />
              </div>
            </div>
            <div class="flex items-center justify-between border-t border-line/70 pt-2 font-mono text-[12px] tabular-nums">
              <span class="flex items-center gap-1.5 text-faint" :title="t('nav.disk')">
                <HardDrive :size="12" />
                {{ t('nav.disk') }} {{ formatPercent(diskPercent) }}
              </span>
              <span class="text-muted">
                {{ t('nav.playersShort', { count: servers.current?.game.playersOnline ?? 0 }) }}
              </span>
            </div>
          </div>
        </div>

        <div class="mt-2.5 flex items-center justify-between px-1 font-mono text-[12px] text-muted">
          <span>v{{ version }} · {{ runtime }}</span>
          <span class="flex items-center gap-1.5">
            <Server :size="12" />
            {{ servers.items.length }}
          </span>
        </div>
      </div>
    </aside>
  </div>
</template>
