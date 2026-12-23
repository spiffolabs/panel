<script setup lang="ts">
import { computed } from 'vue';
import { RouterLink, useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ChevronRight, LogOut, Menu, Search, Settings2 } from 'lucide-vue-next';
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
      return { label: t('topbar.liveStatus.live'), tone: 'text-lime', dot: 'bg-lime', pulse: true };
    case 'connecting':
      return { label: t('topbar.liveStatus.connecting'), tone: 'text-amber', dot: 'bg-amber', pulse: true };
    case 'reconnecting':
      return { label: t('topbar.liveStatus.reconnecting'), tone: 'text-amber', dot: 'bg-amber', pulse: true };
    case 'offline':
      return { label: t('topbar.liveStatus.offline'), tone: 'text-red-hi', dot: 'bg-red', pulse: false };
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
    class="sticky top-0 z-30 flex h-14 items-center gap-3 border-b border-line bg-bg/95 px-3 backdrop-blur supports-[backdrop-filter]:bg-bg/85 sm:px-6"
  >
    <button
      type="button"
      class="flex h-11 w-11 items-center justify-center rounded-md border border-line bg-panel text-muted transition-colors duration-150 hover:border-linehi hover:text-ink lg:hidden"
      :aria-label="t('nav.openNavigation')"
      aria-controls="primary-sidebar"
      :aria-expanded="ui.mobileNavOpen"
      data-mobile-nav-trigger
      @click="ui.openMobileNav()"
    >
      <Menu :size="18" />
    </button>

    <div class="min-w-0 flex-1">
      <nav :aria-label="t('topbar.breadcrumb')" class="hidden items-center gap-2 text-[14px] sm:flex">
        <RouterLink
          v-if="!onSystem && !notFound && servers.current"
          :to="`/servers/${servers.current.id}/dashboard`"
          class="truncate font-mono text-[14px] text-muted transition-colors hover:text-ink"
        >
          {{ servers.current.name }}
        </RouterLink>
        <span v-else class="font-mono text-[14px] text-muted">{{ t('app.panel') }}</span>
        <ChevronRight :size="14" class="shrink-0 text-faint" />
        <span class="truncate text-[14px] font-medium text-ink">{{ pageTitle }}</span>
      </nav>
      <div class="flex items-center gap-2 sm:hidden">
        <span class="truncate text-[15px] font-semibold text-ink">{{ pageTitle }}</span>
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
      <Tooltip :content="liveTitle" side="bottom">
        <div
          class="flex h-10 items-center gap-1.5 rounded px-1.5 sm:px-2"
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
          <span class="hidden font-mono text-[12px] font-medium tracking-[0.02em] md:inline" :class="live.tone">
            {{ live.label }}
          </span>
        </div>
      </Tooltip>

      <Tooltip :content="`${t('topbar.openCommandPalette')} · ${shortcutLabel}`" side="bottom">
        <button
          type="button"
          class="flex h-11 w-11 items-center justify-center rounded-md border border-line bg-panel text-muted transition-colors duration-150 hover:border-linehi hover:bg-panel2 hover:text-ink sm:h-10 sm:w-auto sm:gap-2 sm:px-3"
          :aria-label="t('topbar.openCommandPalette')"
          @click="ui.togglePalette(true)"
        >
          <Search :size="16" />
          <span class="hidden text-[14px] sm:inline">{{ t('topbar.jumpTo') }}</span>
        </button>
      </Tooltip>

      <div class="hidden sm:block"><LocaleSwitcher /></div>

      <div class="mx-0.5 hidden h-5 w-px bg-line sm:block" />

      <Dropdown width="13rem">
        <template #trigger="{ toggle, open }">
          <button
            type="button"
            class="flex h-11 items-center gap-2 rounded-md border border-transparent px-1 text-left transition-colors hover:border-line hover:bg-panel sm:h-10"
            :aria-expanded="open"
            :aria-label="t('topbar.accountMenu')"
            @click="toggle"
          >
            <span
              class="flex h-9 w-9 items-center justify-center rounded-md border border-blood/40 bg-blood/10 font-mono text-[12px] font-semibold text-blood-hi"
            >
              {{ userInitials }}
            </span>
            <span class="hidden max-w-[110px] truncate text-[14px] font-medium text-ink md:block">
              {{ auth.user?.username ?? t('topbar.admin') }}
            </span>
          </button>
        </template>
        <template #content>
          <div class="px-2 py-2">
            <p class="truncate text-[14px] font-medium text-ink">{{ auth.user?.username }}</p>
          </div>
          <div class="px-2 pb-2 sm:hidden">
            <LocaleSwitcher />
          </div>
          <div class="my-1 h-px bg-line" />
          <RouterLink
            to="/system"
            class="flex w-full items-center gap-2 rounded px-2 py-2.5 text-[14px] text-muted transition-colors duration-150 hover:bg-panel2 hover:text-ink"
          >
            <Settings2 :size="15" />
            {{ t('topbar.systemSettings') }}
          </RouterLink>
          <div class="my-1 h-px bg-line" />
          <button
            type="button"
            class="flex w-full items-center gap-2 rounded px-2 py-2.5 text-[14px] text-muted transition-colors duration-150 hover:bg-blood/10 hover:text-blood-hi"
            @click="logout"
          >
            <LogOut :size="15" />
            {{ t('topbar.signOut') }}
          </button>
        </template>
      </Dropdown>
    </div>
  </header>
</template>
