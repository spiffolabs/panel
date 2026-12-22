<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch, type Component } from 'vue';
import { RouterLink, useRoute } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  Archive,
  ChevronRight,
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
      // Defer until after the keyboard/mouse activation that opened the nav completes.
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

const navGroups = computed<Array<{ label: string; items: NavItem[] }>>(() => [
  {
    label: t('nav.groupOperate'),
    items: [
      { section: 'dashboard', label: t('nav.dashboard'), icon: LayoutDashboard },
      { section: 'console', label: t('nav.console'), icon: Terminal },
      { section: 'players', label: t('nav.players'), icon: Users },
      { section: 'mods', label: t('nav.mods'), icon: Puzzle },
      { section: 'config', label: t('nav.config'), icon: SlidersHorizontal },
      { section: 'backups', label: t('nav.backups'), icon: Archive },
    ],
  },
  {
    label: t('nav.groupServer'),
    items: [{ section: 'settings', label: t('nav.settings'), icon: Settings2 }],
  },
  {
    label: t('nav.groupPanel'),
    items: [{ section: 'system', label: t('nav.system'), icon: Cpu, global: true }],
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
      enter-active-class="transition-opacity duration-200"
      enter-from-class="opacity-0"
      leave-active-class="transition-opacity duration-150"
      leave-to-class="opacity-0"
    >
      <div
        v-if="ui.mobileNavOpen"
        class="fixed inset-0 z-[45] bg-black/70 backdrop-blur-[2px] lg:hidden"
        aria-hidden="true"
        @click="closeNav"
      />
    </Transition>

    <aside
      id="primary-sidebar"
      class="fixed inset-y-0 left-0 z-50 flex w-[232px] flex-col border-r border-line bg-elev/95 backdrop-blur transition-transform duration-200 ease-snap lg:translate-x-0"
      :class="ui.mobileNavOpen ? 'translate-x-0' : '-translate-x-full'"
      :inert="navInert ? true : undefined"
      :aria-hidden="navInert ? 'true' : undefined"
      :aria-label="t('nav.primaryNavigation')"
      @keydown="onNavKeydown"
    >
      <div class="pointer-events-none absolute inset-x-0 top-0 h-40 bg-gradient-to-b from-orange/[0.035] to-transparent" />

      <div class="relative flex h-14 shrink-0 items-center justify-between border-b border-line/80 px-4">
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
          class="flex h-10 w-10 items-center justify-center rounded text-faint hover:bg-panel2 hover:text-ink lg:hidden"
          :aria-label="t('nav.closeNavigation')"
          @click="closeNav"
        >
          <X :size="16" />
        </button>
      </div>

      <div class="relative border-b border-line/70 px-3 py-3">
        <ServerSwitcher />
      </div>

      <nav class="relative flex-1 overflow-y-auto px-2.5 py-4 scroll-thin">
        <div v-for="group in navGroups" :key="group.label" class="mb-5 last:mb-0">
          <p class="mb-1.5 px-2 font-mono text-[9px] uppercase tracking-[0.18em] text-faint">
            {{ group.label }}
          </p>
          <div class="space-y-0.5">
            <RouterLink
              v-for="item in group.items"
              :key="item.label"
              :to="sectionPath(item.section, item.global)"
              class="group relative flex h-10 items-center gap-2.5 rounded px-2.5 text-[12px] font-medium transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-orange"
              :class="
                activeSection === item.section
                  ? 'bg-panel2 text-ink'
                  : 'text-muted hover:bg-panel/70 hover:text-ink'
              "
              :aria-current="activeSection === item.section ? 'page' : undefined"
              @click="closeNav"
            >
              <span
                class="absolute inset-y-1.5 left-0 w-[2px] rounded-full bg-orange transition-opacity"
                :class="activeSection === item.section ? 'opacity-100' : 'opacity-0'"
              />
              <component
                :is="item.icon"
                :size="15"
                :stroke-width="1.8"
                class="shrink-0 transition-colors"
                :class="activeSection === item.section ? 'text-orange' : 'text-faint group-hover:text-muted'"
              />
              <span class="flex-1">
                {{ item.label }}
              </span>
              <ChevronRight
                :size="11"
                class="text-faint opacity-0 transition-opacity group-hover:opacity-100"
                :class="activeSection === item.section ? 'opacity-50' : ''"
              />
            </RouterLink>
          </div>
        </div>
      </nav>

      <div class="relative border-t border-line/70 p-3">
        <div class="rounded-md border border-line bg-panel/80 p-2.5">
          <div class="mb-2 flex items-center justify-between">
            <span class="flex items-center gap-1.5">
              <Gauge :size="11" class="text-cyan" />
              <span class="font-mono text-[9px] uppercase tracking-[0.14em] text-muted">{{ t('nav.liveResources') }}</span>
            </span>
            <span class="flex items-center gap-1">
              <span class="relative flex h-1 w-1">
                <span class="absolute inset-0 animate-pulse-ring rounded-full bg-cyan" />
                <span class="relative h-1 w-1 rounded-full bg-cyan" />
              </span>
              <span class="font-mono text-[8px] tracking-widest text-cyan/80">{{ t('nav.live') }}</span>
            </span>
          </div>

          <div class="space-y-2">
            <div>
              <div class="mb-1 flex items-center justify-between font-mono text-[9px]">
                <span class="text-faint">CPU</span>
                <span class="text-muted">{{ formatPercent(cpuPercent) }}</span>
              </div>
              <div class="h-1 overflow-hidden rounded-full bg-[#0a100d]">
                <div
                  class="h-full rounded-full bg-orange transition-all duration-700"
                  :style="{ width: `${Math.max(2, cpuPercent)}%` }"
                />
              </div>
            </div>
            <div>
              <div class="mb-1 flex items-center justify-between font-mono text-[9px]">
                <span class="text-faint">RAM</span>
                <span class="text-muted">
                  {{ stats ? (stats.memoryUsedMb / 1024).toFixed(1) : '—' }}/{{
                    stats ? (stats.memoryLimitMb / 1024).toFixed(0) : '—'
                  }} GB
                </span>
              </div>
              <div class="h-1 overflow-hidden rounded-full bg-[#0a100d]">
                <div
                  class="h-full rounded-full bg-cyan transition-all duration-700"
                  :style="{ width: `${Math.max(2, memoryPercent)}%` }"
                />
              </div>
            </div>
            <div class="flex items-center justify-between border-t border-line/60 pt-1.5 font-mono text-[9px]">
              <span class="flex items-center gap-1 text-faint">
                <HardDrive :size="9" />
                {{ t('nav.disk') }} {{ formatPercent(diskPercent) }}
              </span>
              <span class="text-faint">
                <span class="text-lime">{{ servers.current?.game.playersOnline ?? 0 }}</span> {{ t('nav.playersShort', { count: servers.current?.game.playersOnline ?? 0 }).replace(/^Игроков: /, '') }}
              </span>
            </div>
          </div>
        </div>

        <div class="mt-2.5 flex items-center justify-between px-0.5 font-mono text-[9px] text-faint">
          <span>v{{ version }} · {{ runtime }}</span>
          <span class="flex items-center gap-1">
            <Server :size="9" />
            {{ servers.items.length }}
          </span>
        </div>
      </div>
    </aside>
  </div>
</template>