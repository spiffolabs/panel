<script setup lang="ts">
import { computed } from 'vue';
import { RouterLink, useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  ChevronRight,
  LogOut,
  Menu,
  Radio,
  Search,
  Settings2,
  UserRound,
} from 'lucide-vue-next';
import Dropdown from '@/components/ui/Dropdown.vue';
import LocaleSwitcher from '@/components/ui/LocaleSwitcher.vue';
import Tooltip from '@/components/ui/Tooltip.vue';
import { useAuthStore } from '@/stores/auth';
import { useServersStore } from '@/stores/servers';
import { useEventsStore } from '@/stores/events';
import { useUiStore } from '@/stores/ui';
import { formatClock, initials } from '@/lib/format';

const route = useRoute();
const router = useRouter();
const auth = useAuthStore();
const servers = useServersStore();
const events = useEventsStore();
const ui = useUiStore();
const { t } = useI18n();

const shortcutLabel = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘ K' : 'Ctrl K';
const pageTitle = computed(() =>
  route.meta.titleKey ? t(route.meta.titleKey as never) : t('app.panel'),
);
const onSystem = computed(() => route.name === 'system');
const notFound = computed(() => route.name === 'not-found');
const userInitials = computed(() => initials(auth.user?.username ?? 'admin'));

const live = computed(() => {
  switch (events.status) {
    case 'connected':
      return { label: t('topbar.liveStatus.live'), tone: 'text-lime', dot: 'bg-lime shadow-[0_0_7px_rgba(184,243,74,0.8)]', pulse: true };
    case 'connecting':
      return { label: t('topbar.liveStatus.connecting'), tone: 'text-amber', dot: 'bg-amber', pulse: true };
    case 'reconnecting':
      return { label: t('topbar.liveStatus.reconnecting'), tone: 'text-amber', dot: 'bg-amber', pulse: true };
    case 'offline':
      return { label: t('topbar.liveStatus.offline'), tone: 'text-red', dot: 'bg-red', pulse: false };
    default:
      return { label: t('topbar.liveStatus.idle'), tone: 'text-faint', dot: 'bg-faint', pulse: false };
  }
});

const liveTitle = computed(() => {
  if (events.status === 'connected') {
    return events.lastEventAt
      ? t('topbar.liveTitleConnectedLast', { time: formatClock(events.lastEventAt) })
      : t('topbar.liveTitleConnected');
  }
  if (events.status === 'reconnecting') return t('topbar.liveTitleReconnecting');
  return t('topbar.liveTitleDisconnected');
});

async function logout() {
  await auth.logout();
  await router.replace({ name: 'login' });
}
</script>

<template>
  <header
    class="sticky top-0 z-30 flex h-14 items-center gap-3 border-b border-line bg-elev/85 px-3 backdrop-blur-md sm:px-5"
  >
    <button
      type="button"
      class="flex h-10 w-10 items-center justify-center rounded border border-line bg-panel text-muted transition-colors hover:text-ink lg:hidden"
      :aria-label="t('nav.openNavigation')"
      aria-controls="primary-sidebar"
      :aria-expanded="ui.mobileNavOpen"
      data-mobile-nav-trigger
      @click="ui.openMobileNav()"
    >
      <Menu :size="16" />
    </button>

    <div class="min-w-0 flex-1">
      <nav :aria-label="t('topbar.breadcrumb')" class="hidden items-center gap-1.5 text-[11px] sm:flex">
        <RouterLink
          v-if="!onSystem && !notFound && servers.current"
          :to="`/servers/${servers.current.id}/dashboard`"
          class="font-mono text-[10px] uppercase tracking-wider text-faint transition-colors hover:text-muted"
        >
          {{ servers.current.name }}
        </RouterLink>
        <span v-else class="font-mono text-[10px] uppercase tracking-wider text-faint">{{ t('app.panel') }}</span>
        <ChevronRight :size="10" class="text-faint/60" />
        <span class="truncate text-[12px] font-medium text-ink">{{ pageTitle }}</span>
        <span
          v-if="servers.current && !onSystem && !notFound"
          class="ml-1 hidden items-center gap-1 rounded border border-line bg-panel px-1.5 py-0.5 font-mono text-[9px] text-faint md:inline-flex"
        >
          {{ servers.current.game.mapName.split(',')[0] }}
        </span>
      </nav>
      <div class="flex items-center gap-2 sm:hidden">
        <span class="truncate text-[13px] font-semibold text-ink">{{ pageTitle }}</span>
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
      <Tooltip :content="liveTitle" side="bottom">
        <div
          class="flex items-center gap-1.5 rounded border border-line bg-panel px-2 py-1"
          role="status"
          :aria-label="t('topbar.liveEventsAria', { label: live.label })"
        >
          <span class="relative flex h-1.5 w-1.5">
            <span
              v-if="live.pulse"
              class="absolute inset-0 animate-pulse-ring rounded-full"
              :class="live.dot"
            />
            <span class="relative h-1.5 w-1.5 rounded-full" :class="live.dot" />
          </span>
          <span class="font-mono text-[9px] uppercase tracking-[0.14em]" :class="live.tone">
            {{ live.label }}
          </span>
        </div>
      </Tooltip>

      <button
        type="button"
        class="hidden h-8 items-center gap-2 rounded border border-line bg-panel px-2.5 text-faint transition-colors hover:border-linehi hover:text-ink sm:flex"
        :aria-label="t('topbar.openCommandPalette')"
        @click="ui.togglePalette(true)"
      >
        <Search :size="12" />
        <span class="text-[11px]">{{ t('topbar.jumpTo') }}</span>
        <span class="ml-1 rounded border border-line bg-elev px-1 py-0.5 font-mono text-[9px]">
          {{ shortcutLabel }}
        </span>
      </button>
      <button
        type="button"
        class="flex h-10 w-10 items-center justify-center rounded border border-line bg-panel text-faint transition-colors hover:text-ink sm:hidden"
        :aria-label="t('topbar.searchAndCommands')"
        @click="ui.togglePalette(true)"
      >
        <Search :size="14" />
      </button>

      <LocaleSwitcher />

      <div class="mx-0.5 hidden h-5 w-px bg-line sm:block" />

      <Dropdown width="14rem">
        <template #trigger="{ toggle, open }">
          <button
            type="button"
            class="flex h-10 items-center gap-2 rounded border border-transparent pl-0.5 pr-1.5 text-left transition-colors hover:border-line hover:bg-panel"
            :aria-expanded="open"
            :aria-label="t('topbar.accountMenu')"
            @click="toggle"
          >
            <span
              class="flex h-7 w-7 items-center justify-center rounded border border-orange/25 bg-orange/[0.08] font-mono text-[10px] font-semibold text-orange-hi"
            >
              {{ userInitials }}
            </span>
            <span class="hidden min-w-0 md:block">
              <span class="block max-w-[90px] truncate text-[11px] font-medium leading-4 text-ink">
                {{ auth.user?.username ?? t('topbar.admin') }}
              </span>
              <span class="block font-mono text-[8px] uppercase tracking-widest text-faint">{{ t('topbar.admin') }}</span>
            </span>
          </button>
        </template>
        <template #content>
          <div class="px-2 py-2">
            <p class="truncate text-[12px] font-medium text-ink">{{ auth.user?.username }}</p>
            <p class="mt-0.5 flex items-center gap-1 font-mono text-[9px] uppercase tracking-wider text-faint">
              <UserRound :size="9" />
              {{ t('topbar.roleAccess', { role: auth.user?.role ?? t('topbar.admin') }) }}
            </p>
          </div>
          <div class="my-1 h-px bg-line" />
          <RouterLink
            to="/system"
            class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-[12px] text-muted transition-colors hover:bg-panel2 hover:text-ink"
          >
            <Settings2 :size="13" />
            {{ t('topbar.systemSettings') }}
          </RouterLink>
          <div class="my-1 h-px bg-line" />
          <button
            type="button"
            class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-[12px] text-muted transition-colors hover:bg-red/10 hover:text-red"
            @click="logout"
          >
            <LogOut :size="13" />
            {{ t('topbar.signOut') }}
          </button>
          <p class="px-2 pb-1 pt-2 font-mono text-[8px] uppercase tracking-wider text-faint">
            {{ shortcutLabel }} · {{ auth.timezone }}
          </p>
        </template>
      </Dropdown>
    </div>
  </header>
</template>