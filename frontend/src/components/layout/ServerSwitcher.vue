<script setup lang="ts">
import { computed, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  Check,
  ChevronDown,
  CircleDot,
  Plus,
  Server as ServerIcon,
  Users,
} from 'lucide-vue-next';
import Dropdown from '@/components/ui/Dropdown.vue';
import CreateServerModal from '@/components/server/CreateServerModal.vue';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { humanizeError } from '@/lib/api';
import type { Server } from '@/types/api';

const servers = useServersStore();
const ui = useUiStore();
const router = useRouter();
const route = useRoute();
const { t } = useI18n();

const switching = ref<string | null>(null);
const createOpen = ref(false);

const current = computed(() => servers.current);
const section = computed(() => (route.meta.section as string | undefined) ?? 'dashboard');

const statusDot: Record<string, string> = {
  running: 'bg-lime',
  starting: 'bg-amber animate-pulse-dot',
  stopping: 'bg-amber animate-pulse-dot',
  restarting: 'bg-amber animate-pulse-dot',
  error: 'bg-red',
  stopped: 'bg-faint',
};

const statusLabelKeys: Record<string, string> = {
  running: 'serverSwitcher.status.running',
  starting: 'serverSwitcher.status.starting',
  stopping: 'serverSwitcher.status.stopping',
  restarting: 'serverSwitcher.status.restarting',
  error: 'serverSwitcher.status.error',
  stopped: 'serverSwitcher.status.stopped',
};

function statusLabel(status: string): string {
  const key = statusLabelKeys[status];
  return key ? t(key as never) : status;
}

async function switchTo(target: Server) {
  if (target.id === servers.currentId) return;
  switching.value = target.id;
  try {
    await servers.selectServer(target.id);
    if (servers.currentId !== target.id) return;
    const targetSection = route.name === 'system' || route.name === 'welcome' ? 'dashboard' : section.value;
    await router.push(`/servers/${target.id}/${targetSection}`);
  } catch (error) {
    ui.error(t('serverSwitcher.couldNotSwitch'), humanizeError(error));
  } finally {
    switching.value = null;
  }
}

function pathFor(target: Server): string {
  return `/servers/${target.id}/dashboard`;
}

function openCreate() {
  createOpen.value = true;
}

async function onServerCreated(server: Server) {
  await router.push(pathFor(server));
}
</script>

<template>
  <Dropdown align="start" width="17rem">
    <template #trigger="{ toggle, open }">
      <button
        type="button"
        class="group flex w-full items-center gap-2 rounded-md border border-line bg-panel px-2 py-1.5 text-left transition-colors hover:border-linehi hover:bg-panel2 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange"
        :aria-expanded="open"
        aria-haspopup="menu"
        @click="toggle"
      >
        <span class="flex h-7 w-7 shrink-0 items-center justify-center rounded border border-line bg-bg">
          <CircleDot
            v-if="current"
            :size="13"
            :class="current.status === 'running' ? 'text-lime' : current.status === 'error' ? 'text-red-hi' : 'text-faint'"
          />
          <ServerIcon v-else :size="13" class="text-faint" />
        </span>
        <span class="min-w-0 flex-1">
          <span class="block truncate text-[12px] font-medium leading-4 text-ink">
            {{ current?.name ?? t('serverSwitcher.noServer') }}
          </span>
          <span class="mt-0.5 flex items-center gap-1.5">
            <span
              v-if="current"
              class="h-1.5 w-1.5 shrink-0 rounded-full"
              :class="statusDot[current.status]"
            />
            <span class="font-mono text-[10px] uppercase tracking-[0.06em] text-faint">
              {{ current ? statusLabel(current.status) : t('serverSwitcher.createOneToBegin') }}
            </span>
          </span>
        </span>
        <ChevronDown :size="13" class="shrink-0 text-faint transition-transform group-hover:text-muted" />
      </button>
    </template>
    <template #content>
      <p class="px-2 pb-1.5 pt-1 font-mono text-[10px] uppercase tracking-[0.1em] text-faint">
        {{ t('serverSwitcher.serverCount', { count: servers.items.length }) }}
      </p>
      <button
        v-for="server in servers.items"
        :key="server.id"
        type="button"
        class="relative flex w-full items-center gap-2.5 rounded px-2 py-2 text-left transition-colors hover:bg-panel2"
        :class="server.id === servers.currentId ? 'bg-olive/15' : ''"
        :aria-current="server.id === servers.currentId ? 'true' : undefined"
        @click="switchTo(server)"
      >
        <span
          v-if="server.id === servers.currentId"
          class="absolute inset-y-2 left-0 w-[2px] rounded-full bg-orange"
          aria-hidden="true"
        />
        <span class="h-1.5 w-1.5 shrink-0 rounded-full" :class="statusDot[server.status]" />
        <span class="min-w-0 flex-1">
          <span class="block break-words text-[12px] font-medium leading-4 text-ink">{{ server.name }}</span>
          <span class="mt-0.5 flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-[0.06em] text-faint">
            <Users :size="10" />
            {{ t('serverSwitcher.online', { count: server.game.playersOnline }) }}
            <span aria-hidden="true">·</span>
            {{ server.game.mapName.split(',')[0] }}
          </span>
        </span>
        <span
          v-if="switching === server.id"
          class="h-1.5 w-1.5 shrink-0 animate-pulse rounded-full bg-orange"
        />
        <Check v-else-if="server.id === servers.currentId" :size="13" class="shrink-0 text-orange" />
      </button>
      <div class="my-1 h-px bg-line" />
      <button
        type="button"
        class="flex w-full items-center gap-2 rounded px-2 py-2 text-left text-[12px] text-muted transition-colors hover:bg-panel2 hover:text-ink"
        @click="openCreate"
      >
        <Plus :size="13" class="text-orange" />
        {{ t('serverSwitcher.newServer') }}
      </button>
    </template>
  </Dropdown>

  <CreateServerModal :open="createOpen" @close="createOpen = false" @created="onServerCreated" />
</template>
