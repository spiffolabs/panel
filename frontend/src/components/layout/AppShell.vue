<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, watch } from 'vue';
import { RouterView, useRoute, useRouter } from 'vue-router';
import { AlertTriangle, RefreshCw } from 'lucide-vue-next';
import Sidebar from './Sidebar.vue';
import Topbar from './Topbar.vue';
import { useAuthStore } from '@/stores/auth';
import { useServersStore } from '@/stores/servers';
import { useEventsStore } from '@/stores/events';
import { useUiStore } from '@/stores/ui';
import { useLogsStore } from '@/stores/logs';
import { useDashboardStore } from '@/stores/dashboard';
import { useEventStream } from '@/composables/useEventStream';
import { eventsStreamUrl } from '@/lib/api';

const auth = useAuthStore();
const servers = useServersStore();
const events = useEventsStore();
const ui = useUiStore();
const logs = useLogsStore();
const dashboard = useDashboardStore();
const route = useRoute();
const router = useRouter();

let sequence = '';
let sequenceTimer: number | undefined;

const sse = useEventStream({
  url: () => eventsStreamUrl(),
  events: ['server.updated', 'backup.updated', 'alert', 'event'],
  handlers: {
    'server.updated': (payload) => events.handle('server.updated', payload),
    'backup.updated': (payload) => events.handle('backup.updated', payload),
    alert: (payload) => events.handle('alert', payload),
    event: (payload) => events.handle('event', payload),
  },
  onStatus: (status) => events.setStatus(status),
});

const connectionError = computed(() => servers.error);

watch(
  () => sse.lastEventAt.value,
  (value) => events.setLastEventAt(value),
);

watch(
  () => events.serverRevision,
  () => {
    if (servers.currentId) void servers.loadDetail(servers.currentId, true);
  },
);

watch(
  () => route.params.id,
  (id) => {
    if (typeof id === 'string') void syncServer(id);
  },
);

watch(
  () => route.fullPath,
  () => {
    ui.closeMobileNav();
    window.scrollTo({ top: 0, behavior: 'auto' });
  },
);

watch(
  () => ui.mobileNavOpen,
  (open) => {
    document.body.style.overflow = open ? 'hidden' : '';
  },
);

watch(
  () => auth.isAuthenticated,
  (authenticated) => {
    if (!authenticated) {
      sse.disconnect();
      events.clear();
      servers.stopPolling();
      logs.reset();
      dashboard.reset();
    }
  },
);

watch(
  [() => route.meta.title, () => auth.panelName, () => route.name],
  () => {
    if (route.name === 'not-found') {
      document.title = 'Blocked road · Spiffo Panel';
      return;
    }
    const title = (route.meta.title as string | undefined) ?? 'Panel';
    document.title = `${title} · ${auth.panelName || 'Spiffo Panel'}`;
  },
  { immediate: true },
);

async function syncServer(id: string) {
  try {
    await servers.syncFromRoute(id);
  } catch {
    /* handled by page-level banner */
  }
}

function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName.toLowerCase();
  return tag === 'input' || tag === 'textarea' || tag === 'select' || target.isContentEditable;
}

function onKeydown(event: KeyboardEvent) {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault();
    ui.togglePalette();
    return;
  }

  if (event.key === 'Escape') {
    ui.togglePalette(false);
    ui.closeMobileNav();
    return;
  }

  if (isTyping(event.target)) return;

  if (event.key === '/') {
    event.preventDefault();
    const search = document.querySelector<HTMLInputElement>('[data-search-input]');
    if (search) {
      search.focus();
      search.select();
    } else {
      ui.togglePalette(true);
    }
    return;
  }

  if (event.key === 'g') {
    sequence = 'g';
    window.clearTimeout(sequenceTimer);
    sequenceTimer = window.setTimeout(() => {
      sequence = '';
    }, 900);
    return;
  }

  if (sequence === 'g') {
    sequence = '';
    const id = servers.currentId;
    const destinations: Record<string, string> = {
      d: 'dashboard',
      c: 'console',
      p: 'players',
      m: 'mods',
      b: 'backups',
      s: 'settings',
      f: 'config',
    };
    if (event.key === 'i') {
      void router.push('/system');
      return;
    }
    const destination = destinations[event.key];
    if (id && destination) {
      void router.push(`/servers/${id}/${destination}`);
    }
  }
}

onMounted(async () => {
  document.addEventListener('keydown', onKeydown);
  sse.connect();
  servers.startPolling();
  void auth.loadPanelIdentity();
  if (typeof route.params.id === 'string') await syncServer(route.params.id);
  else {
    if (!servers.items.length) await servers.loadServers();
    if (servers.currentId && !servers.stats) await servers.loadDetail(servers.currentId, true);
  }
});

onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKeydown);
  document.body.style.overflow = '';
  window.clearTimeout(sequenceTimer);
  sse.disconnect();
  servers.stopPolling();
});
</script>

<template>
  <div class="min-h-screen">
    <Sidebar />

    <div class="min-h-screen lg:pl-[232px]">
      <Topbar />

      <div
        v-if="connectionError"
        class="border-b border-amber/20 bg-amber/[0.05] px-4 py-2 sm:px-6 lg:px-8"
      >
        <div class="mx-auto flex max-w-[1440px] items-center justify-between gap-3">
          <p class="flex min-w-0 items-center gap-2 text-[11px] text-amber">
            <AlertTriangle :size="13" class="shrink-0" />
            <span class="truncate">{{ connectionError }}</span>
          </p>
          <button
            type="button"
            class="flex shrink-0 items-center gap-1 font-mono text-[10px] uppercase tracking-wider text-amber hover:text-amber-hi"
            @click="servers.loadServers(true)"
          >
            <RefreshCw :size="11" />
            Retry
          </button>
        </div>
      </div>

      <main class="relative mx-auto w-full max-w-[1440px] px-4 pb-20 pt-5 sm:px-6 sm:pt-6 lg:px-8">
        <RouterView v-slot="{ Component, route: currentRoute }">
          <Transition name="page" mode="out-in">
            <component :is="Component" :key="currentRoute.path" />
          </Transition>
        </RouterView>
      </main>
    </div>
  </div>
</template>

<style scoped>
.page-enter-active {
  transition:
    opacity 180ms ease-out,
    transform 180ms cubic-bezier(0.16, 1, 0.3, 1);
}
.page-leave-active {
  transition: opacity 100ms ease-in;
}
.page-enter-from {
  opacity: 0;
  transform: translateY(5px);
}
.page-leave-to {
  opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
  .page-enter-active,
  .page-leave-active {
    transition: none;
  }
}
</style>