<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import {
  AlertTriangle,
  Ban,
  Check,
  ChevronLeft,
  ChevronRight,
  Crown,
  Filter,
  MapPin,
  Megaphone,
  MoreHorizontal,
  RefreshCw,
  Search,
  Shield,
  ShieldCheck,
  ShieldOff,
  UserRound,
  Users,
  X,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import DataTable from '@/components/ui/DataTable.vue';
import type { TableColumn } from '@/components/ui/types';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Badge from '@/components/ui/Badge.vue';
import StatusPill from '@/components/ui/StatusPill.vue';
import Dropdown from '@/components/ui/Dropdown.vue';
import Drawer from '@/components/ui/Drawer.vue';
import Modal from '@/components/ui/Modal.vue';
import Input from '@/components/ui/Input.vue';
import Textarea from '@/components/ui/Textarea.vue';
import Select from '@/components/ui/Select.vue';
import Skeleton from '@/components/ui/Skeleton.vue';
import CopyButton from '@/components/ui/CopyButton.vue';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';
import { api, humanizeError, isAbortError } from '@/lib/api';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import {
  capitalize,
  formatDate,
  formatNumber,
  formatPlaytime,
  formatRelative,
  initials,
} from '@/lib/format';
import type { Player, PlayerAction, PlayerAccessLevel } from '@/types/api';

const route = useRoute();
const router = useRouter();
const servers = useServersStore();
const ui = useUiStore();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);

const players = ref<Player[]>([]);
const total = ref(0);
const page = ref(1);
const perPage = 25;
const search = ref('');
const onlineOnly = ref(false);
const sort = ref('name');
const loading = ref(true);
const refreshing = ref(false);
const error = ref('');
const pendingAction = ref<string | null>(null);

const drawerOpen = ref(false);
const selected = ref<Player | null>(null);
const drawerLoading = ref(false);
const failedAvatars = ref<Set<string>>(new Set());

const banOpen = ref(false);
const banTarget = ref<Player | null>(null);
const banReason = ref('');
const banMessage = ref('');

const broadcastOpen = ref(false);
const broadcastMessage = ref('');
const broadcasting = ref(false);

let searchTimer: number | undefined;
let controller: AbortController | null = null;

const pageCount = computed(() => Math.max(1, Math.ceil(total.value / perPage)));
const rangeStart = computed(() => (total.value === 0 ? 0 : (page.value - 1) * perPage + 1));
const rangeEnd = computed(() => Math.min(total.value, page.value * perPage));
const onlineCount = computed(() => players.value.filter((player) => player.online).length);

const pageNumbers = computed(() => {
  const count = pageCount.value;
  const current = page.value;
  const numbers: number[] = [];
  const start = Math.max(1, Math.min(current - 2, count - 4));
  for (let index = start; index <= Math.min(count, start + 4); index += 1) numbers.push(index);
  return numbers;
});

const columns: TableColumn[] = [
  { key: 'player', label: 'Survivor', width: '26%' },
  { key: 'status', label: 'Status', width: '10%' },
  { key: 'access', label: 'Access', width: '14%' },
  { key: 'whitelist', label: 'Whitelist', width: '10%' },
  { key: 'lastSeen', label: 'Last seen', width: '12%' },
  { key: 'playtime', label: 'Playtime', width: '10%', hideBelow: 'lg' },
  { key: 'actions', label: '', width: '6%', align: 'right' },
];

const accessTone: Record<PlayerAccessLevel, 'violet' | 'cyan' | 'red' | 'default'> = {
  admin: 'violet',
  moderator: 'cyan',
  banned: 'red',
  user: 'default',
};

const avatarTones = [
  'border-orange/30 bg-orange/[0.08] text-orange-hi',
  'border-cyan/30 bg-cyan/[0.08] text-cyan',
  'border-lime/30 bg-lime/[0.08] text-lime',
  'border-violet/30 bg-violet/[0.08] text-violet',
  'border-amber/30 bg-amber/[0.08] text-amber',
  'border-linehi bg-panel2 text-muted',
];

function markAvatarFailed(steamId: string) {
  failedAvatars.value = new Set([...failedAvatars.value, steamId]);
}

function avatarTone(name: string): string {
  const hash = Array.from(name).reduce((sum, char) => sum + char.charCodeAt(0), 0);
  return avatarTones[hash % avatarTones.length];
}

async function loadPlayers(quiet = false) {
  controller?.abort();
  controller = new AbortController();
  const currentController = controller;
  if (quiet) refreshing.value = true;
  else loading.value = true;
  error.value = '';
  try {
    const result = await api.players(
      serverId.value,
      {
        search: search.value.trim() || undefined,
        online: onlineOnly.value || undefined,
        page: page.value,
        perPage,
        sort: sort.value as 'name' | 'lastSeen',
      },
      currentController.signal,
    );
    if (controller !== currentController) return;
    players.value = result.items;
    total.value = result.total;
    if (result.page !== page.value) page.value = result.page;
  } catch (err) {
    if (isAbortError(err)) return;
    error.value = humanizeError(err, 'Could not load players for this server.');
  } finally {
    if (controller === currentController) {
      loading.value = false;
      refreshing.value = false;
    }
  }
}

function changeSearch() {
  window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => {
    page.value = 1;
    void loadPlayers();
  }, 280);
}

watch(search, changeSearch);
watch([onlineOnly, sort], () => {
  page.value = 1;
  void loadPlayers();
});

function clearFilters() {
  search.value = '';
  onlineOnly.value = false;
  sort.value = 'name';
  page.value = 1;
  void loadPlayers();
}

function goPage(next: number) {
  if (next < 1 || next > pageCount.value || next === page.value) return;
  page.value = next;
  void loadPlayers();
}

function applyPlayer(updated: Player) {
  const index = players.value.findIndex((player) => player.steamId === updated.steamId);
  if (index >= 0) players.value[index] = updated;
  if (selected.value?.steamId === updated.steamId) selected.value = updated;
}

async function openPlayer(player: Player) {
  selected.value = player;
  drawerOpen.value = true;
  drawerLoading.value = true;
  try {
    selected.value = await api.player(serverId.value, player.steamId);
  } catch (err) {
    ui.warning('Showing cached dossier', humanizeError(err, 'Could not refresh player details.'));
  } finally {
    drawerLoading.value = false;
  }
}

async function act(
  player: Player,
  action: PlayerAction,
  extras: { reason?: string; message?: string } = {},
): Promise<boolean> {
  const key = `${player.steamId}:${action}`;
  pendingAction.value = key;
  try {
    const result = await api.playerAction(serverId.value, player.steamId, {
      action,
      ...extras,
    });
    applyPlayer(result.player);
    const titles: Record<PlayerAction, string> = {
      kick: 'Player kicked',
      ban: 'Player banned',
      unban: 'Player unbanned',
      whitelist_add: 'Whitelist updated',
      whitelist_remove: 'Whitelist updated',
      make_admin: 'Admin access granted',
      remove_admin: 'Admin access removed',
    };
    ui.success(titles[action], result.message);
    if (onlineOnly.value && (action === 'kick' || action === 'ban')) {
      window.setTimeout(() => void loadPlayers(true), 300);
    }
    return true;
  } catch (err) {
    ui.error('Player action failed', humanizeError(err));
    return false;
  } finally {
    pendingAction.value = null;
  }
}

async function confirmAct(
  player: Player,
  action: PlayerAction,
  title: string,
  consequence: string,
  confirmLabel: string,
) {
  const confirmed = await ui.confirm({ title, consequence, confirmLabel, tone: 'warning' });
  if (!confirmed) return;
  await act(player, action);
}

function kick(player: Player) {
  void confirmAct(
    player,
    'kick',
    `Kick ${player.name}?`,
    'They are disconnected immediately and may reconnect. The action is written to the audit log.',
    'Kick player',
  );
}

function toggleWhitelist(player: Player) {
  if (player.whitelisted) {
    void confirmAct(
      player,
      'whitelist_remove',
      `Remove ${player.name} from the whitelist?`,
      'While the server is closed, they will no longer be able to join. Existing sessions are not affected.',
      'Remove whitelist',
    );
  } else {
    void act(player, 'whitelist_add');
  }
}

function toggleAdmin(player: Player) {
  if (player.accessLevel === 'admin') {
    void confirmAct(
      player,
      'remove_admin',
      `Remove admin from ${player.name}?`,
      'They lose in-game admin commands immediately. The ban list and whitelist stay untouched.',
      'Remove admin',
    );
  } else {
    void confirmAct(
      player,
      'make_admin',
      `Make ${player.name} an admin?`,
      'This grants full in-game admin commands. Use sparingly and review the audit log afterwards.',
      'Grant admin',
    );
  }
}

function unban(player: Player) {
  void act(player, 'unban');
}

function openBan(player: Player) {
  banTarget.value = player;
  banReason.value = '';
  banMessage.value = '';
  banOpen.value = true;
}

async function submitBan() {
  if (!banTarget.value) return;
  const success = await act(banTarget.value, 'ban', {
    reason: banReason.value.trim() || undefined,
    message: banMessage.value.trim() || undefined,
  });
  if (success) banOpen.value = false;
}

function openBroadcast() {
  broadcastMessage.value = '';
  broadcastOpen.value = true;
}

async function sendBroadcast() {
  const message = broadcastMessage.value.trim();
  if (!message || broadcasting.value) return;
  broadcasting.value = true;
  try {
    const result = await api.broadcast(serverId.value, message);
    ui.success('Broadcast sent', result.message);
    broadcastOpen.value = false;
    broadcastMessage.value = '';
  } catch (err) {
    ui.error('Broadcast failed', humanizeError(err));
  } finally {
    broadcasting.value = false;
  }
}

function onRouteQuery() {
  if (route.query.broadcast === '1') {
    openBroadcast();
    const query = { ...route.query };
    delete query.broadcast;
    void router.replace({ query });
  }
}

watch(() => route.query.broadcast, onRouteQuery);

onMounted(() => {
  void loadPlayers();
  onRouteQuery();
});

onBeforeUnmount(() => {
  window.clearTimeout(searchTimer);
  controller?.abort();
});
</script>

<template>
  <div>
    <PageHeader
      eyebrow="Survivor registry"
      title="Players"
      :description="`${formatNumber(total)} survivor${total === 1 ? '' : 's'} tracked · ${onlineCount} online on this page · whitelist and RCON actions are audited.`"
    >
      <template #actions>
        <Button variant="secondary" size="sm" :loading="refreshing" @click="loadPlayers(true)">
          <template #icon><RefreshCw :size="13" /></template>
          Refresh
        </Button>
        <Button variant="primary" size="sm" @click="openBroadcast">
          <template #icon><Megaphone :size="13" /></template>
          Broadcast
        </Button>
      </template>
    </PageHeader>

    <div class="mb-4 rounded-lg border border-line bg-panel p-3 shadow-card">
      <div class="flex flex-col gap-2.5 lg:flex-row lg:items-center">
        <div class="relative min-w-0 flex-1">
          <Search :size="14" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-faint" />
          <input
            v-model="search"
            type="text"
            data-search-input
            placeholder="Search by name, username or Steam ID…"
            aria-label="Search players"
            class="h-9 w-full rounded border border-line bg-elev pl-9 pr-9 text-[12px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-1 focus:ring-orange/30"
          />
          <button
            v-if="search"
            type="button"
            class="absolute right-2 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
            aria-label="Clear player search"
            @click="search = ''"
          >
            <X :size="12" />
          </button>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="flex h-9 items-center gap-2 rounded border px-3 font-mono text-[10px] uppercase tracking-wider transition-colors"
            :class="onlineOnly ? 'border-lime/35 bg-lime/[0.08] text-lime' : 'border-line bg-elev text-muted hover:text-ink'"
            :aria-pressed="onlineOnly"
            @click="onlineOnly = !onlineOnly"
          >
            <span class="h-1.5 w-1.5 rounded-full" :class="onlineOnly ? 'bg-lime' : 'bg-faint'" />
            Online only
            <span v-if="onlineOnly" class="text-lime/70">{{ onlineCount }}</span>
          </button>

          <div class="flex h-9 items-center gap-1.5 rounded border border-line bg-elev px-2">
            <Filter :size="11" class="text-faint" />
            <Select
              v-model="sort"
              :options="[
                { value: 'name', label: 'Sort: name' },
                { value: 'lastSeen', label: 'Sort: last seen' },
              ]"
              aria-label="Sort players"
              class="!h-8 !border-0 !bg-transparent !px-0 !py-0 !text-[11px] focus:!ring-0"
            />
          </div>

          <button
            v-if="search || onlineOnly || sort !== 'name'"
            type="button"
            class="font-mono text-[9px] uppercase tracking-wider text-faint underline decoration-dotted underline-offset-2 hover:text-muted"
            @click="clearFilters"
          >
            Reset
          </button>
        </div>
      </div>
    </div>

    <div
      v-if="error"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-red/30 bg-red/[0.06] px-4 py-3"
      role="alert"
    >
      <p class="flex items-center gap-2 text-[11.5px] text-red">
        <AlertTriangle :size="13" />
        {{ error }}
      </p>
      <Button variant="ghost" size="sm" @click="loadPlayers()">Try again</Button>
    </div>

    <div class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
      <!-- Desktop table -->
      <div class="hidden md:block">
        <DataTable
          :columns="columns"
          :rows="players"
          :row-key="(player) => player.steamId"
          :loading="loading"
          :skeleton-rows="8"
          :min-width="'880px'"
          aria-label="Players"
        >
          <template #cell-player="{ row }">
            <button
              type="button"
              class="flex min-w-0 items-center gap-2.5 text-left focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange"
              @click="openPlayer(row)"
            >
              <span class="relative flex h-8 w-8 shrink-0 items-center justify-center rounded border font-mono text-[10px] font-semibold">
                <img
                  v-if="row.steamAvatarUrl && !failedAvatars.has(row.steamId)"
                  :src="row.steamAvatarUrl"
                  :alt="row.name"
                  class="h-full w-full rounded object-cover"
                  @error="markAvatarFailed(row.steamId)"
                />
                <span v-else :class="avatarTone(row.name)" class="flex h-full w-full items-center justify-center rounded border">
                  {{ initials(row.name) }}
                </span>
                <span
                  v-if="row.online"
                  class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-panel bg-lime shadow-[0_0_6px_rgba(184,243,74,0.7)]"
                />
              </span>
              <span class="min-w-0">
                <span class="flex items-center gap-1.5">
                  <span class="truncate text-[12px] font-medium text-ink">{{ row.name }}</span>
                  <Crown v-if="row.accessLevel === 'admin'" :size="10" class="text-violet" />
                </span>
                <span class="mt-0.5 block truncate font-mono text-[9px] text-faint">
                  @{{ row.username ?? 'no username' }} · {{ row.steamId.slice(-6) }}
                </span>
              </span>
            </button>
          </template>
          <template #cell-status="{ row }">
            <div class="flex items-center gap-1.5">
              <span
                class="h-1.5 w-1.5 rounded-full"
                :class="row.online ? 'bg-lime shadow-[0_0_5px_rgba(184,243,74,0.7)]' : 'bg-faint'"
              />
              <span class="font-mono text-[10px] uppercase tracking-wide" :class="row.online ? 'text-lime' : 'text-faint'">
                {{ row.online ? 'online' : 'offline' }}
              </span>
            </div>
          </template>
          <template #cell-access="{ row }">
            <Badge :tone="accessTone[row.accessLevel]" dot>{{ capitalize(row.accessLevel) }}</Badge>
          </template>
          <template #cell-whitelist="{ row }">
            <span
              v-if="row.whitelisted"
              class="inline-flex items-center gap-1 font-mono text-[10px] uppercase tracking-wide text-lime/80"
            >
              <ShieldCheck :size="11" />
              Yes
            </span>
            <span v-else class="inline-flex items-center gap-1 font-mono text-[10px] uppercase tracking-wide text-faint">
              <ShieldOff :size="11" />
              No
            </span>
          </template>
          <template #cell-lastSeen="{ row }">
            <span class="font-mono text-[10px] text-muted" :title="row.lastSeen ?? 'Never'">
              {{ formatRelative(row.lastSeen) }}
            </span>
          </template>
          <template #cell-playtime="{ row }">
            <span class="font-mono text-[10px] text-muted">{{ formatPlaytime(row.playtimeSec) }}</span>
          </template>
          <template #cell-actions="{ row }">
            <div class="flex justify-end" @click.stop>
              <Dropdown width="14rem">
                <template #trigger="{ toggle, open }">
                  <IconButton
                    label="Player actions"
                    size="sm"
                    class="!h-10 !w-10"
                    :active="open"
                    :disabled="Boolean(pendingAction)"
                    @click.stop="toggle"
                  >
                    <MoreHorizontal />
                  </IconButton>
                </template>
                <template #content>
                  <button
                    type="button"
                    class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-panel2 hover:text-ink"
                    @click="openPlayer(row)"
                  >
                    <UserRound :size="13" />
                    View dossier
                  </button>
                  <div class="my-1 h-px bg-line" />
                  <button
                    type="button"
                    class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-amber/10 hover:text-amber"
                    @click="kick(row)"
                  >
                    <X :size="13" />
                    Kick
                  </button>
                  <button
                    v-if="!row.banned"
                    type="button"
                    class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-red/10 hover:text-red"
                    @click="openBan(row)"
                  >
                    <Ban :size="13" />
                    Ban with reason
                  </button>
                  <button
                    v-else
                    type="button"
                    class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-lime/10 hover:text-lime"
                    @click="unban(row)"
                  >
                    <Check :size="13" />
                    Unban
                  </button>
                  <button
                    type="button"
                    class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-panel2 hover:text-ink"
                    @click="toggleWhitelist(row)"
                  >
                    <Shield :size="13" />
                    {{ row.whitelisted ? 'Remove from whitelist' : 'Add to whitelist' }}
                  </button>
                  <button
                    type="button"
                    class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted transition-colors hover:bg-violet/10 hover:text-violet"
                    @click="toggleAdmin(row)"
                  >
                    <Crown :size="13" />
                    {{ row.accessLevel === 'admin' ? 'Remove admin' : 'Make admin' }}
                  </button>
                  <div class="my-1 h-px bg-line" />
                  <p class="px-2 py-1 font-mono text-[8px] uppercase tracking-wider text-faint">
                    {{ pendingAction ? 'Working…' : 'Actions are audited' }}
                  </p>
                </template>
              </Dropdown>
            </div>
          </template>
          <template #empty>
            <div class="flex flex-col items-center py-4">
              <Users :size="22" class="mb-3 text-faint" :stroke-width="1.4" />
              <p class="text-[13px] font-medium text-ink">No survivors match</p>
              <p class="mt-1 max-w-xs text-[11px] text-muted">
                Adjust the search or filters. If the server just started, the RCON player list may still be warming up.
              </p>
              <Button v-if="search || onlineOnly" variant="ghost" size="sm" class="mt-3" @click="clearFilters">
                Reset filters
              </Button>
            </div>
          </template>
        </DataTable>
      </div>

      <!-- Mobile cards -->
      <div class="md:hidden">
        <div v-if="loading" class="space-y-2 p-3">
          <Skeleton v-for="n in 6" :key="n" class="h-[68px]" />
        </div>
        <div v-else-if="!players.length" class="px-5 py-10 text-center">
          <Users :size="22" class="mx-auto mb-3 text-faint" :stroke-width="1.4" />
          <p class="text-[13px] font-medium text-ink">No survivors match</p>
          <p class="mt-1 text-[11px] text-muted">Adjust the search or filters.</p>
          <Button v-if="search || onlineOnly" variant="ghost" size="sm" class="mt-3" @click="clearFilters">
            Reset filters
          </Button>
        </div>
        <div v-else class="divide-y divide-line/60">
          <div v-for="player in players" :key="player.steamId" class="p-3">
            <div class="flex items-start gap-3">
              <button type="button" class="flex min-w-0 flex-1 items-start gap-2.5 text-left" @click="openPlayer(player)">
                <span class="relative flex h-9 w-9 shrink-0 items-center justify-center rounded border font-mono text-[11px] font-semibold">
                  <img v-if="player.steamAvatarUrl && !failedAvatars.has(player.steamId)" :src="player.steamAvatarUrl" :alt="player.name" class="h-full w-full rounded object-cover" @error="markAvatarFailed(player.steamId)" />
                  <span v-else :class="avatarTone(player.name)" class="flex h-full w-full items-center justify-center rounded border">
                    {{ initials(player.name) }}
                  </span>
                  <span v-if="player.online" class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-panel bg-lime" />
                </span>
                <span class="min-w-0 flex-1">
                  <span class="flex items-center gap-1.5">
                    <span class="truncate text-[12.5px] font-medium text-ink">{{ player.name }}</span>
                    <Crown v-if="player.accessLevel === 'admin'" :size="10" class="text-violet" />
                  </span>
                  <span class="mt-0.5 block truncate font-mono text-[9px] text-faint">
                    @{{ player.username ?? 'no username' }} · {{ formatPlaytime(player.playtimeSec) }}
                  </span>
                  <span class="mt-1.5 flex flex-wrap items-center gap-1.5">
                    <Badge :tone="accessTone[player.accessLevel]" dot>{{ capitalize(player.accessLevel) }}</Badge>
                    <Badge v-if="player.whitelisted" tone="lime">whitelisted</Badge>
                    <Badge v-if="player.banned" tone="red">banned</Badge>
                    <span class="font-mono text-[9px] text-faint">{{ formatRelative(player.lastSeen) }}</span>
                  </span>
                </span>
              </button>
              <Dropdown width="14rem">
                <template #trigger="{ toggle, open }">
                  <IconButton label="Player actions" size="sm" class="!h-10 !w-10" :active="open" :disabled="Boolean(pendingAction)" @click.stop="toggle">
                    <MoreHorizontal />
                  </IconButton>
                </template>
                <template #content>
                  <button type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted hover:bg-panel2 hover:text-ink" @click="openPlayer(player)">
                    <UserRound :size="13" /> View dossier
                  </button>
                  <button type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted hover:bg-amber/10 hover:text-amber" @click="kick(player)">
                    <X :size="13" /> Kick
                  </button>
                  <button v-if="!player.banned" type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted hover:bg-red/10 hover:text-red" @click="openBan(player)">
                    <Ban :size="13" /> Ban
                  </button>
                  <button v-else type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted hover:bg-lime/10 hover:text-lime" @click="unban(player)">
                    <Check :size="13" /> Unban
                  </button>
                  <button type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted hover:bg-panel2 hover:text-ink" @click="toggleWhitelist(player)">
                    <Shield :size="13" /> {{ player.whitelisted ? 'Unwhitelist' : 'Whitelist' }}
                  </button>
                  <button type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted hover:bg-violet/10 hover:text-violet" @click="toggleAdmin(player)">
                    <Crown :size="13" /> {{ player.accessLevel === 'admin' ? 'Remove admin' : 'Make admin' }}
                  </button>
                </template>
              </Dropdown>
            </div>
          </div>
        </div>
      </div>

      <!-- Pagination -->
      <div class="flex flex-wrap items-center justify-between gap-3 border-t border-line/70 bg-elev/40 px-4 py-3">
        <p class="font-mono text-[9px] uppercase tracking-wider text-faint">
          {{ rangeStart }}–{{ rangeEnd }} of {{ total }} · page {{ page }}/{{ pageCount }}
        </p>
        <div class="flex items-center gap-1">
          <IconButton label="Previous page" size="sm" :disabled="page <= 1 || loading" @click="goPage(page - 1)">
            <ChevronLeft />
          </IconButton>
          <button
            v-for="number in pageNumbers"
            :key="number"
            type="button"
            class="h-7 min-w-7 rounded border px-1 font-mono text-[10px] transition-colors"
            :class="number === page ? 'border-orange/40 bg-orange/10 text-orange' : 'border-line bg-panel text-faint hover:text-ink'"
            :aria-current="number === page ? 'page' : undefined"
            @click="goPage(number)"
          >
            {{ number }}
          </button>
          <IconButton label="Next page" size="sm" :disabled="page >= pageCount || loading" @click="goPage(page + 1)">
            <ChevronRight />
          </IconButton>
        </div>
      </div>
    </div>

    <!-- Player dossier -->
    <Drawer
      :open="drawerOpen"
      :title="selected?.name ?? 'Survivor'"
      eyebrow="Survivor dossier"
      :description="selected?.username ? `@${selected.username}` : selected?.steamId"
      width="md"
      @close="drawerOpen = false"
    >
      <div v-if="selected" class="space-y-5">
        <div class="flex items-center gap-4 rounded-md border border-line bg-panel p-4">
          <div class="relative flex h-16 w-16 shrink-0 items-center justify-center rounded-md border">
            <img v-if="selected.steamAvatarUrl && !failedAvatars.has(selected.steamId)" :src="selected.steamAvatarUrl" :alt="selected.name" class="h-full w-full rounded-md object-cover" @error="markAvatarFailed(selected.steamId)" />
            <span v-else :class="avatarTone(selected.name)" class="flex h-full w-full items-center justify-center rounded-md border font-mono text-[20px] font-semibold">
              {{ initials(selected.name) }}
            </span>
            <span v-if="selected.online" class="absolute -bottom-1 -right-1 h-3 w-3 rounded-full border-2 border-panel bg-lime shadow-glow-lime" />
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-1.5">
              <StatusPill :status="selected.online ? 'online' : 'offline'" compact />
              <Badge :tone="accessTone[selected.accessLevel]" dot>{{ capitalize(selected.accessLevel) }}</Badge>
              <Badge v-if="selected.whitelisted" tone="lime">whitelisted</Badge>
              <Badge v-if="selected.banned" tone="red">banned</Badge>
            </div>
            <p class="mt-2 flex items-center gap-1 font-mono text-[9px] text-faint">
              {{ selected.steamId }}
              <CopyButton :value="selected.steamId" label="Steam ID" />
            </p>
            <p class="mt-1 font-mono text-[9px] uppercase tracking-wider text-faint">
              {{ selected.profession ?? 'Unknown profession' }} · {{ formatPlaytime(selected.playtimeSec) }} survived
            </p>
          </div>
        </div>

        <div v-if="drawerLoading" class="flex items-center gap-2 font-mono text-[9px] uppercase tracking-wider text-faint">
          <span class="h-1 w-1 animate-pulse rounded-full bg-cyan" />
          Refreshing live dossier…
        </div>

        <div class="grid grid-cols-3 gap-2">
          <div class="rounded border border-line bg-panel/60 px-2.5 py-2">
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Playtime</p>
            <p class="mt-1 font-mono text-[12px] text-ink">{{ formatPlaytime(selected.playtimeSec) }}</p>
          </div>
          <div class="rounded border border-line bg-panel/60 px-2.5 py-2">
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Last seen</p>
            <p class="mt-1 font-mono text-[11px] text-ink">{{ formatRelative(selected.lastSeen) }}</p>
          </div>
          <div class="rounded border border-line bg-panel/60 px-2.5 py-2">
            <p class="font-mono text-[8px] uppercase tracking-wider text-faint">Joined</p>
            <p class="mt-1 font-mono text-[11px] text-ink">{{ selected.joinedAt ? formatDate(selected.joinedAt) : '—' }}</p>
          </div>
        </div>

        <section>
          <p class="eyebrow mb-2">Position</p>
          <div class="relative overflow-hidden rounded border border-line bg-[#0b110e] p-3">
            <div class="absolute inset-0 opacity-30 halftone" aria-hidden="true" />
            <div class="relative flex items-start justify-between gap-3">
              <div>
                <p class="flex items-center gap-1.5 text-[11px] text-ink">
                  <MapPin :size="11" class="text-orange" />
                  {{ server?.game.mapName ?? 'Map unknown' }}
                </p>
                <p class="mt-1 font-mono text-[12px] text-muted">
                  <template v-if="selected.position">
                    X {{ selected.position.x.toFixed(1) }} · Y {{ selected.position.y.toFixed(1) }} · Z {{ selected.position.z }}
                  </template>
                  <template v-else>Not available while offline</template>
                </p>
              </div>
              <CopyButton
                v-if="selected.position"
                :value="`${selected.position.x.toFixed(1)},${selected.position.y.toFixed(1)},${selected.position.z}`"
                label="position"
              />
            </div>
            <div class="relative mt-3 h-16 overflow-hidden rounded border border-line/70 bg-panel/50">
              <div class="absolute inset-0" style="background-image: linear-gradient(rgba(184,243,74,0.08) 1px, transparent 1px), linear-gradient(90deg, rgba(184,243,74,0.08) 1px, transparent 1px); background-size: 16px 16px" />
              <span class="absolute left-1/2 top-1/2 h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full border border-lime bg-lime/30 shadow-glow-lime" />
              <span class="absolute left-2 top-2 font-mono text-[8px] uppercase tracking-wider text-lime/50">cell grid</span>
            </div>
          </div>
        </section>

        <section>
          <p class="eyebrow mb-2">Traits</p>
          <div v-if="selected.traits.length" class="flex flex-wrap gap-1.5">
            <span v-for="trait in selected.traits" :key="trait" class="rounded border border-line bg-panel2 px-2 py-1 font-mono text-[10px] text-muted">
              {{ trait }}
            </span>
          </div>
          <p v-else class="text-[11px] text-faint">No traits reported by RCON.</p>
        </section>

        <section class="rounded-md border border-line bg-panel/50 p-3">
          <p class="eyebrow mb-2.5">Identity & network</p>
          <dl class="space-y-2">
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Steam ID</dt>
              <dd class="flex items-center gap-1 font-mono text-[10px] text-ink">
                {{ selected.steamId }}
                <CopyButton :value="selected.steamId" label="Steam ID" />
              </dd>
            </div>
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Username</dt>
              <dd class="font-mono text-[10px] text-ink">{{ selected.username ?? '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Last IP</dt>
              <dd class="flex items-center gap-1 font-mono text-[10px] text-ink">
                {{ selected.ip ?? '—' }}
                <CopyButton v-if="selected.ip" :value="selected.ip" label="IP" />
              </dd>
            </div>
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[9px] uppercase tracking-wider text-faint">Whitelist</dt>
              <dd class="font-mono text-[10px]" :class="selected.whitelisted ? 'text-lime' : 'text-faint'">
                {{ selected.whitelisted ? 'approved' : 'not listed' }}
              </dd>
            </div>
          </dl>
        </section>

        <div class="flex items-start gap-2 rounded border border-violet/15 bg-violet/[0.04] px-3 py-2.5">
          <SpiffoMark :size="24" class="shrink-0" />
          <p class="text-[10.5px] leading-relaxed text-muted">
            Player state merges RCON, whitelist and ban files. Dossier data can lag a few seconds behind the world.
          </p>
        </div>
      </div>

      <template #footer>
        <div v-if="selected" class="flex flex-wrap items-center gap-2">
          <Button variant="secondary" size="sm" @click="toggleWhitelist(selected)">
            <template #icon><Shield :size="12" /></template>
            {{ selected.whitelisted ? 'Unwhitelist' : 'Whitelist' }}
          </Button>
          <Button variant="ghost" size="sm" @click="toggleAdmin(selected)">
            <template #icon><Crown :size="12" /></template>
            {{ selected.accessLevel === 'admin' ? 'Remove admin' : 'Make admin' }}
          </Button>
          <div class="ml-auto flex items-center gap-2">
            <Button variant="danger-outline" size="sm" @click="kick(selected)">
              <template #icon><X :size="12" /></template>
              Kick
            </Button>
            <Button v-if="!selected.banned" variant="danger" size="sm" @click="openBan(selected)">
              <template #icon><Ban :size="12" /></template>
              Ban
            </Button>
            <Button v-else variant="secondary" size="sm" @click="unban(selected)">
              <template #icon><Check :size="12" /></template>
              Unban
            </Button>
          </div>
        </div>
      </template>
    </Drawer>

    <!-- Ban modal -->
    <Modal
      :open="banOpen"
      title="Ban survivor"
      :description="`This writes to the server ban list and disconnects ${banTarget?.name ?? 'the player'} immediately.`"
      size="sm"
      @close="banOpen = false"
    >
      <div class="space-y-4">
        <div class="rounded border border-red/25 bg-red/[0.05] px-3 py-2.5">
          <p class="flex items-start gap-2 text-[11px] leading-relaxed text-red">
            <AlertTriangle :size="13" class="mt-0.5 shrink-0" />
            Bans require an admin unban later. The reason and optional message are recorded in the audit log.
          </p>
        </div>
        <Input v-model="banReason" label="Reason" placeholder="e.g. wall glitching at the mall" data-autofocus />
        <Textarea
          v-model="banMessage"
          label="Message shown to the player"
          placeholder="Optional. Keep it short and factual."
          :rows="3"
        />
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="Boolean(pendingAction)" @click="banOpen = false">Cancel</Button>
        <Button
          variant="danger"
          :loading="pendingAction === `${banTarget?.steamId}:ban`"
          @click="submitBan"
        >
          Ban player
        </Button>
      </template>
    </Modal>

    <!-- Broadcast composer -->
    <Modal
      :open="broadcastOpen"
      title="Broadcast to the server"
      description="Delivered over RCON. Every online survivor sees it in chat."
      size="md"
      @close="broadcastOpen = false"
    >
      <div class="space-y-4">
        <div class="flex items-center gap-2 rounded border border-line bg-elev px-3 py-2">
          <Megaphone :size="14" class="text-orange" />
          <span class="font-mono text-[10px] uppercase tracking-wider text-faint">channel</span>
          <span class="font-mono text-[10px] text-ink">global / admin</span>
          <span class="ml-auto font-mono text-[10px] text-faint">{{ server?.game.playersOnline ?? 0 }} listening</span>
        </div>
        <Textarea
          v-model="broadcastMessage"
          label="Message"
          placeholder="Server restarts in 10 minutes. Find a bed and log out safe."
          :rows="4"
          :maxlength="240"
          data-autofocus
          hint="Max 240 characters. Keep it legible in the chat feed."
        />
        <div class="rounded border border-line bg-[#0b110e] px-3 py-2.5">
          <p class="mb-1.5 font-mono text-[8px] uppercase tracking-wider text-faint">Preview</p>
          <p class="break-words font-mono text-[11px] leading-relaxed text-lime">
            <span class="text-faint">[broadcast]</span>
            {{ broadcastMessage.trim() || 'Your message will appear here.' }}
          </p>
        </div>
        <div class="flex items-center justify-between font-mono text-[9px] uppercase tracking-wider text-faint">
          <span>{{ broadcastMessage.trim().length }}/240</span>
          <span>Appears as source: panel</span>
        </div>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="broadcasting" @click="broadcastOpen = false">Cancel</Button>
        <Button
          variant="primary"
          :loading="broadcasting"
          :disabled="!broadcastMessage.trim()"
          @click="sendBroadcast"
        >
          <template #icon><Megaphone :size="13" /></template>
          Send broadcast
        </Button>
      </template>
    </Modal>
  </div>
</template>