<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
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
const { t } = useI18n();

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
let drawerGeneration = 0;

const pageCount = computed(() => Math.max(1, Math.ceil(total.value / perPage)));
const rangeStart = computed(() => (total.value === 0 ? 0 : (page.value - 1) * perPage + 1));
const rangeEnd = computed(() => Math.min(total.value, page.value * perPage));
const onlineCount = computed(() => players.value.filter((player) => player.online).length);
const rconReady = computed(() => servers.health.find((check) => check.key === 'rcon')?.status === 'pass');

const pageNumbers = computed(() => {
  const count = pageCount.value;
  const current = page.value;
  const numbers: number[] = [];
  const start = Math.max(1, Math.min(current - 2, count - 4));
  for (let index = start; index <= Math.min(count, start + 4); index += 1) numbers.push(index);
  return numbers;
});

const columns = computed<TableColumn[]>(() => [
  { key: 'player', label: t('players.columns.survivor'), width: '26%' },
  { key: 'status', label: t('players.columns.status'), width: '10%' },
  { key: 'access', label: t('players.columns.access'), width: '14%' },
  { key: 'whitelist', label: t('players.columns.whitelist'), width: '10%' },
  { key: 'lastSeen', label: t('players.columns.lastSeen'), width: '12%' },
  { key: 'playtime', label: t('players.columns.playtime'), width: '10%', hideBelow: 'lg' },
  { key: 'actions', label: '', width: '6%', align: 'right' },
]);

function accessLabel(level: PlayerAccessLevel): string {
  return t(`players.access.${level}` as never);
}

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
    total.value = result.total;
    const lastPage = Math.max(1, Math.ceil(result.total / perPage));
    if (page.value > lastPage) {
      page.value = lastPage;
      void loadPlayers(quiet);
      return;
    }
    players.value = result.items;
    if (result.page !== page.value) page.value = result.page;
  } catch (err) {
    if (isAbortError(err) || controller !== currentController) return;
    error.value = humanizeError(err, t('players.loadError'));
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
  const request = ++drawerGeneration;
  selected.value = player;
  drawerOpen.value = true;
  drawerLoading.value = true;
  try {
    const detail = await api.player(serverId.value, player.steamId);
    if (request !== drawerGeneration || selected.value?.steamId !== player.steamId) return;
    selected.value = detail;
  } catch (err) {
    if (request !== drawerGeneration) return;
    ui.warning(t('players.cachedDossierTitle'), humanizeError(err, t('players.cachedDossierMessage')));
  } finally {
    if (request === drawerGeneration) drawerLoading.value = false;
  }
}

function closeDrawer() {
  drawerGeneration += 1;
  drawerOpen.value = false;
  drawerLoading.value = false;
}

async function act(
  player: Player,
  action: PlayerAction,
  extras: { reason?: string; message?: string } = {},
): Promise<boolean> {
  if (pendingAction.value) return false;
  const key = `${player.steamId}:${action}`;
  pendingAction.value = key;
  try {
    const result = await api.playerAction(serverId.value, player.steamId, {
      action,
      ...extras,
    });
    applyPlayer(result.player);
    ui.success(t(`players.actionTitles.${action}` as never), result.message);
    if (onlineOnly.value && (action === 'kick' || action === 'ban')) {
      window.setTimeout(() => void loadPlayers(true), 300);
    }
    return true;
  } catch (err) {
    ui.error(t('players.actionFailed'), humanizeError(err));
    return false;
  } finally {
    if (pendingAction.value === key) pendingAction.value = null;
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
    t('players.kickTitle', { name: player.name }),
    t('players.kickConsequence'),
    t('players.kickConfirm'),
  );
}

function toggleWhitelist(player: Player) {
  if (player.whitelisted) {
    void confirmAct(
      player,
      'whitelist_remove',
      t('players.removeWhitelistTitle', { name: player.name }),
      t('players.removeWhitelistConsequence'),
      t('players.removeWhitelistConfirm'),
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
      t('players.removeAdminTitle', { name: player.name }),
      t('players.removeAdminConsequence'),
      t('players.removeAdminConfirm'),
    );
  } else {
    void confirmAct(
      player,
      'make_admin',
      t('players.makeAdminTitle', { name: player.name }),
      t('players.makeAdminConsequence'),
      t('players.makeAdminConfirm'),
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
    ui.success(t('players.broadcastSent'), result.message);
    broadcastOpen.value = false;
    broadcastMessage.value = '';
  } catch (err) {
    ui.error(t('players.broadcastFailed'), humanizeError(err));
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
  drawerGeneration += 1;
  window.clearTimeout(searchTimer);
  controller?.abort();
});
</script>

<template>
  <div>
    <PageHeader :title="t('players.title')">
      <template #actions>
        <Button variant="secondary" size="sm" :loading="refreshing" @click="loadPlayers(true)">
          <template #icon><RefreshCw :size="15" /></template>
          {{ t('players.refresh') }}
        </Button>
        <Button variant="primary" size="sm" @click="openBroadcast">
          <template #icon><Megaphone :size="15" /></template>
          {{ t('players.broadcast') }}
        </Button>
      </template>
    </PageHeader>

    <div class="mb-5 grid grid-cols-2 gap-3 lg:grid-cols-4">
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px] bg-blood" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.summaryTracked') }}</p>
        <p class="mt-2 font-mono text-[24px] font-semibold leading-none text-ink">{{ formatNumber(total) }}</p>
      </div>
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px] bg-cyan" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.summaryOnline') }}</p>
        <p class="mt-2 font-mono text-[24px] font-semibold leading-none text-cyan">{{ server?.game.playersOnline ?? 0 }}</p>
      </div>
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px] bg-olive" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.summarySlots') }}</p>
        <p class="mt-2 font-mono text-[24px] font-semibold leading-none text-ink">{{ server?.game.maxPlayers ?? 0 }}</p>
      </div>
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px]" :class="rconReady ? 'bg-lime' : 'bg-blood'" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.summaryRcon') }}</p>
        <p class="mt-2 flex items-center gap-2 text-[15px] font-semibold" :class="rconReady ? 'text-lime' : 'text-blood-hi'">
          <span class="h-2 w-2 rounded-full" :class="rconReady ? 'bg-lime' : 'bg-blood-hi'" />
          {{ rconReady ? t('players.rconReady') : t('players.rconOffline') }}
        </p>
      </div>
    </div>

    <div class="mb-5 rounded-lg border border-line bg-panel p-4 shadow-card">
      <div class="flex flex-col gap-3 lg:flex-row lg:items-center">
        <div class="relative min-w-0 flex-1">
          <Search :size="16" class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-faint" />
          <input
            v-model="search"
            type="text"
            data-search-input
            :placeholder="t('players.searchPlaceholder')"
            :aria-label="t('players.searchLabel')"
            class="h-11 w-full rounded-md border border-line bg-elev pl-10 pr-10 text-[15px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-2 focus:ring-orange/25"
          />
          <button
            v-if="search"
            type="button"
            class="absolute right-2 top-1/2 flex h-8 w-8 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
            :aria-label="t('players.clearSearch')"
            @click="search = ''"
          >
            <X :size="15" />
          </button>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="flex h-11 items-center gap-2 rounded-md border px-3.5 font-mono text-[12px] tracking-[0.02em] transition-colors"
            :class="onlineOnly ? 'border-blood/55 bg-blood/[0.14] text-ink' : 'border-line bg-elev text-muted hover:text-ink'"
            :aria-pressed="onlineOnly"
            @click="onlineOnly = !onlineOnly"
          >
            <span class="h-1.5 w-1.5 rounded-full" :class="onlineOnly ? 'bg-lime' : 'bg-faint'" />
            {{ t('players.onlineOnly') }}
            <span v-if="onlineOnly" class="text-lime">{{ onlineCount }}</span>
          </button>

          <div class="flex h-11 items-center gap-2 rounded-md border border-line bg-elev px-3">
            <Filter :size="15" class="text-faint" />
            <Select
              v-model="sort"
:options="[
                { value: 'name', label: t('players.sortName') },
                { value: 'lastSeen', label: t('players.sortLastSeen') },
              ]"
              :aria-label="t('players.sortLabel')"
              class="!h-9 !border-0 !bg-transparent !px-0 !py-0 !text-[13px] focus:!ring-0"
            />
          </div>

          <button
            v-if="search || onlineOnly || sort !== 'name'"
            type="button"
            class="font-mono text-[13px] tracking-[0.02em] text-faint underline decoration-dotted underline-offset-2 hover:text-muted"
            @click="clearFilters"
          >
            {{ t('players.reset') }}
          </button>
        </div>
      </div>
    </div>

    <div
      v-if="error"
      class="incident-band relative mb-5 flex animate-incident-in flex-wrap items-center justify-between gap-3 py-3 pl-5 pr-4"
      role="alert"
    >
      <span class="control-rail control-rail-blood" aria-hidden="true" />
      <p class="flex items-center gap-2.5 text-[14px] text-blood-hi">
        <AlertTriangle :size="16" />
        {{ error }}
      </p>
      <Button variant="ghost" size="sm" @click="loadPlayers()">{{ t('common.tryAgain') }}</Button>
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
          :aria-label="t('players.tableLabel')"
        >
          <template #cell-player="{ row }">
            <button
              type="button"
              class="flex min-w-0 items-center gap-3 text-left focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange"
              @click="openPlayer(row)"
            >
              <span class="relative flex h-10 w-10 shrink-0 items-center justify-center rounded-md border font-mono text-[13px] font-semibold">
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
                  class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-panel bg-lime"
                />
              </span>
              <span class="min-w-0">
                <span class="flex items-center gap-1.5">
                  <span class="truncate text-[15px] font-medium text-ink">{{ row.name }}</span>
                  <Crown v-if="row.accessLevel === 'admin'" :size="13" class="text-violet" />
                </span>
                <span class="mt-0.5 block truncate font-mono text-[12px] text-faint">
                  @{{ row.username ?? t('players.noUsername') }} · {{ row.steamId.slice(-6) }}
                </span>
              </span>
            </button>
          </template>
          <template #cell-status="{ row }">
            <div class="flex items-center gap-1.5">
              <span
                class="h-1.5 w-1.5 rounded-full"
                :class="row.online ? 'bg-lime' : 'bg-faint'"
              />
              <span class="font-mono text-[13px] tracking-wide" :class="row.online ? 'text-lime' : 'text-faint'">
                {{ row.online ? t('players.online') : t('players.offline') }}
              </span>
            </div>
          </template>
          <template #cell-access="{ row }">
            <Badge :tone="accessTone[row.accessLevel]" dot>{{ accessLabel(row.accessLevel) }}</Badge>
          </template>
          <template #cell-whitelist="{ row }">
            <span
              v-if="row.whitelisted"
              class="inline-flex items-center gap-1.5 font-mono text-[13px] tracking-wide text-lime"
            >
              <ShieldCheck :size="14" />
              {{ t('players.yes') }}
            </span>
            <span v-else class="inline-flex items-center gap-1.5 font-mono text-[13px] tracking-wide text-faint">
              <ShieldOff :size="14" />
              {{ t('players.no') }}
            </span>
          </template>
          <template #cell-lastSeen="{ row }">
            <span class="font-mono text-[13px] text-muted" :title="row.lastSeen ?? t('common.never')">
              {{ formatRelative(row.lastSeen) }}
            </span>
          </template>
          <template #cell-playtime="{ row }">
            <span class="font-mono text-[13px] text-muted">{{ formatPlaytime(row.playtimeSec) }}</span>
          </template>
          <template #cell-actions="{ row }">
            <div class="flex justify-end" @click.stop>
              <Dropdown width="14rem">
                <template #trigger="{ toggle, open }">
                  <IconButton
                    :label="t('players.playerActions')"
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
                    class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted transition-colors hover:bg-panel2 hover:text-ink"
                    @click="openPlayer(row)"
                  >
                    <UserRound :size="15" />
                    {{ t('players.viewDossier') }}
                  </button>
                  <div class="my-1 h-px bg-line" />
                  <button
                    type="button"
                    class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted transition-colors hover:bg-amber/10 hover:text-amber"
                    @click="kick(row)"
                  >
                    <X :size="15" />
                    {{ t('players.kick') }}
                  </button>
                  <button
                    v-if="!row.banned"
                    type="button"
                    class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted transition-colors hover:bg-blood/15 hover:text-blood-hi"
                    @click="openBan(row)"
                  >
                    <Ban :size="15" />
                    {{ t('players.banWithReason') }}
                  </button>
                  <button
                    v-else
                    type="button"
                    class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted transition-colors hover:bg-lime/10 hover:text-lime"
                    @click="unban(row)"
                  >
                    <Check :size="15" />
                    {{ t('players.unban') }}
                  </button>
                  <button
                    type="button"
                    class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[13px] text-muted transition-colors hover:bg-panel2 hover:text-ink"
                    @click="toggleWhitelist(row)"
                  >
                    <Shield :size="15" />
                    {{ row.whitelisted ? t('players.removeWhitelist') : t('players.addWhitelist') }}
                  </button>
                  <button
                    type="button"
                    class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted transition-colors hover:bg-violet/10 hover:text-violet"
                    @click="toggleAdmin(row)"
                  >
                    <Crown :size="15" />
                    {{ row.accessLevel === 'admin' ? t('players.removeAdmin') : t('players.makeAdmin') }}
                  </button>
                  <div class="my-1 h-px bg-line" />
                  <p class="px-3 py-1.5 font-mono text-[12px] tracking-[0.02em] text-faint">
                    {{ pendingAction ? t('players.working') : t('players.actionsAudited') }}
                  </p>
                </template>
              </Dropdown>
            </div>
          </template>
          <template #empty>
            <div class="flex flex-col items-center py-4">
              <span class="mb-4 flex h-12 w-12 items-center justify-center rounded-lg border border-line bg-panel text-blood-hi"><Users :size="24" :stroke-width="1.5" /></span>
              <p class="text-[16px] font-semibold text-ink">{{ t('players.noSurvivorsTitle') }}</p>
              <p class="mt-2 max-w-md text-[14px] leading-relaxed text-muted">
                {{ t('players.noSurvivorsDescription') }}
              </p>
              <Button v-if="search || onlineOnly" variant="ghost" size="sm" class="mt-3" @click="clearFilters">
                {{ t('players.resetFilters') }}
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
          <p class="text-[14px] font-medium text-ink">{{ t('players.noSurvivorsTitle') }}</p>
          <p class="mt-1 text-[12px] text-muted">{{ t('players.noSurvivorsShort') }}</p>
          <Button v-if="search || onlineOnly" variant="ghost" size="sm" class="mt-3" @click="clearFilters">
            {{ t('players.resetFilters') }}
          </Button>
        </div>
        <div v-else class="divide-y divide-line/60">
          <div v-for="player in players" :key="player.steamId" class="p-4">
            <div class="flex items-start gap-3">
              <button type="button" class="flex min-w-0 flex-1 items-start gap-2.5 text-left" @click="openPlayer(player)">
                <span class="relative flex h-11 w-11 shrink-0 items-center justify-center rounded-md border font-mono text-[13px] font-semibold">
                  <img v-if="player.steamAvatarUrl && !failedAvatars.has(player.steamId)" :src="player.steamAvatarUrl" :alt="player.name" class="h-full w-full rounded object-cover" @error="markAvatarFailed(player.steamId)" />
                  <span v-else :class="avatarTone(player.name)" class="flex h-full w-full items-center justify-center rounded border">
                    {{ initials(player.name) }}
                  </span>
                  <span v-if="player.online" class="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-panel bg-lime" />
                </span>
                <span class="min-w-0 flex-1">
                  <span class="flex items-center gap-1.5">
                    <span class="truncate text-[15px] font-medium text-ink">{{ player.name }}</span>
                    <Crown v-if="player.accessLevel === 'admin'" :size="10" class="text-violet" />
                  </span>
                  <span class="mt-1 block truncate font-mono text-[12px] text-faint">
                    @{{ player.username ?? t('players.noUsername') }} · {{ formatPlaytime(player.playtimeSec) }}
                  </span>
                  <span class="mt-1.5 flex flex-wrap items-center gap-1.5">
                    <Badge :tone="accessTone[player.accessLevel]" dot>{{ accessLabel(player.accessLevel) }}</Badge>
                    <Badge v-if="player.whitelisted" tone="lime">{{ t('players.whitelisted') }}</Badge>
                    <Badge v-if="player.banned" tone="red">{{ t('players.banned') }}</Badge>
                    <span class="font-mono text-[12px] text-faint">{{ formatRelative(player.lastSeen) }}</span>
                  </span>
                </span>
              </button>
              <Dropdown width="14rem">
                <template #trigger="{ toggle, open }">
                  <IconButton :label="t('players.playerActions')" size="sm" class="!h-10 !w-10" :active="open" :disabled="Boolean(pendingAction)" @click.stop="toggle">
                    <MoreHorizontal />
                  </IconButton>
                </template>
                <template #content>
                  <button type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted hover:bg-panel2 hover:text-ink" @click="openPlayer(player)">
                    <UserRound :size="13" /> {{ t('players.viewDossier') }}
                  </button>
                  <button type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted hover:bg-amber/10 hover:text-amber" @click="kick(player)">
                    <X :size="13" /> {{ t('players.kick') }}
                  </button>
                  <button v-if="!player.banned" type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted hover:bg-blood/15 hover:text-blood-hi" @click="openBan(player)">
                    <Ban :size="13" /> {{ t('players.ban') }}
                  </button>
                  <button v-else type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted hover:bg-lime/10 hover:text-lime" @click="unban(player)">
                    <Check :size="13" /> {{ t('players.unban') }}
                  </button>
                  <button type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted hover:bg-panel2 hover:text-ink" @click="toggleWhitelist(player)">
                    <Shield :size="13" /> {{ player.whitelisted ? t('players.unwhitelist') : t('players.whitelist') }}
                  </button>
                  <button type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted hover:bg-violet/10 hover:text-violet" @click="toggleAdmin(player)">
                    <Crown :size="13" /> {{ player.accessLevel === 'admin' ? t('players.removeAdmin') : t('players.makeAdmin') }}
                  </button>
                </template>
              </Dropdown>
            </div>
          </div>
        </div>
      </div>

      <!-- Pagination -->
      <div class="flex flex-wrap items-center justify-between gap-3 border-t border-line/70 bg-elev/40 px-4 py-3.5">
        <p class="font-mono text-[12px] tracking-[0.06em] text-faint">
          {{ t('players.pageSummary', { start: rangeStart, end: rangeEnd, total, page, pages: pageCount }) }}
        </p>
        <div class="flex items-center gap-1">
          <IconButton :label="t('players.previousPage')" size="sm" :disabled="page <= 1 || loading" @click="goPage(page - 1)">
            <ChevronLeft />
          </IconButton>
          <button
            v-for="number in pageNumbers"
            :key="number"
            type="button"
            class="h-9 min-w-9 rounded-md border px-2 font-mono text-[13px] transition-colors"
            :class="number === page ? 'border-blood/55 bg-blood/[0.14] text-ink' : 'border-line bg-panel text-faint hover:text-ink'"
            :aria-current="number === page ? 'page' : undefined"
            @click="goPage(number)"
          >
            {{ number }}
          </button>
          <IconButton :label="t('players.nextPage')" size="sm" :disabled="page >= pageCount || loading" @click="goPage(page + 1)">
            <ChevronRight />
          </IconButton>
        </div>
      </div>
    </div>

    <!-- Player dossier -->
    <Drawer
      :open="drawerOpen"
      :title="selected?.name ?? t('players.survivor')"
      :eyebrow="t('players.dossierEyebrow')"
      :description="selected?.username ? `@${selected.username}` : selected?.steamId"
      width="md"
      @close="closeDrawer"
    >
      <div v-if="selected" class="space-y-5">
        <div class="flex items-center gap-4 rounded-lg border border-line bg-panel p-4">
          <div class="relative flex h-16 w-16 shrink-0 items-center justify-center rounded-md border">
            <img v-if="selected.steamAvatarUrl && !failedAvatars.has(selected.steamId)" :src="selected.steamAvatarUrl" :alt="selected.name" class="h-full w-full rounded-md object-cover" @error="markAvatarFailed(selected.steamId)" />
            <span v-else :class="avatarTone(selected.name)" class="flex h-full w-full items-center justify-center rounded-md border font-mono text-[24px] font-semibold">
              {{ initials(selected.name) }}
            </span>
            <span v-if="selected.online" class="absolute -bottom-1 -right-1 h-3 w-3 rounded-full border-2 border-panel bg-lime" />
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-1.5">
              <StatusPill :status="selected.online ? 'online' : 'offline'" compact />
              <Badge :tone="accessTone[selected.accessLevel]" dot>{{ accessLabel(selected.accessLevel) }}</Badge>
              <Badge v-if="selected.whitelisted" tone="lime">{{ t('players.whitelisted') }}</Badge>
              <Badge v-if="selected.banned" tone="red">{{ t('players.banned') }}</Badge>
            </div>
            <p class="mt-2.5 flex items-center gap-1.5 font-mono text-[13px] text-faint">
              {{ selected.steamId }}
              <CopyButton :value="selected.steamId" :label="t('players.copySteamId')" />
            </p>
            <p class="mt-1.5 font-mono text-[12px] tracking-[0.02em] text-faint">
              {{ selected.profession ?? t('players.unknownProfession') }} · {{ t('players.survived', { playtime: formatPlaytime(selected.playtimeSec) }) }}
            </p>
          </div>
        </div>

        <div v-if="drawerLoading" class="flex items-center gap-2 font-mono text-[12px] tracking-[0.06em] text-faint">
          <span class="h-1 w-1 animate-pulse rounded-full bg-cyan" />
          {{ t('players.refreshingDossier') }}
        </div>

        <div class="grid grid-cols-3 gap-2.5">
          <div class="rounded-md border border-line bg-panel/60 px-3 py-2.5">
            <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.tabPlaytime') }}</p>
            <p class="mt-1.5 font-mono text-[14px] text-ink">{{ formatPlaytime(selected.playtimeSec) }}</p>
          </div>
          <div class="rounded-md border border-line bg-panel/60 px-3 py-2.5">
            <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.tabLastSeen') }}</p>
            <p class="mt-1.5 font-mono text-[13px] text-ink">{{ formatRelative(selected.lastSeen) }}</p>
          </div>
          <div class="rounded-md border border-line bg-panel/60 px-3 py-2.5">
            <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.tabJoined') }}</p>
            <p class="mt-1.5 font-mono text-[13px] text-ink">{{ selected.joinedAt ? formatDate(selected.joinedAt) : '—' }}</p>
          </div>
        </div>

        <section>
          <p class="mb-2.5 text-[13px] font-semibold text-muted">{{ t('players.position') }}</p>
          <div class="relative overflow-hidden rounded border border-line bg-bg p-3">
            <div class="relative flex items-start justify-between gap-3">
              <div>
                <p class="flex items-center gap-2 text-[14px] text-ink">
                  <MapPin :size="14" class="text-blood-hi" />
                  {{ server?.game.mapName ?? t('players.mapUnknown') }}
                </p>
                <p class="mt-1.5 font-mono text-[13px] text-muted">
                  <template v-if="selected.position">
                    X {{ selected.position.x.toFixed(1) }} · Y {{ selected.position.y.toFixed(1) }} · Z {{ selected.position.z }}
                  </template>
                  <template v-else>{{ t('players.notAvailableOffline') }}</template>
                </p>
              </div>
              <CopyButton
                v-if="selected.position"
                :value="`${selected.position.x.toFixed(1)},${selected.position.y.toFixed(1)},${selected.position.z}`"
                :label="t('players.copyPosition')"
              />
            </div>
            <div class="relative mt-3 h-16 overflow-hidden rounded border border-line/70 bg-panel/50">
              <div class="absolute inset-0" style="background-image: linear-gradient(rgba(135,158,88,0.12) 1px, transparent 1px), linear-gradient(90deg, rgba(135,158,88,0.12) 1px, transparent 1px); background-size: 16px 16px" />
              <span class="absolute left-1/2 top-1/2 h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full border border-lime bg-lime/30" />
              <span class="absolute left-2 top-2 font-mono text-[12px] tracking-[0.06em] text-lime/50">{{ t('players.cellGrid') }}</span>
            </div>
          </div>
        </section>

        <section>
          <p class="mb-2.5 text-[13px] font-semibold text-muted">{{ t('players.traits') }}</p>
          <div v-if="selected.traits.length" class="flex flex-wrap gap-1.5">
            <span v-for="trait in selected.traits" :key="trait" class="rounded border border-line bg-panel2 px-2.5 py-1.5 font-mono text-[13px] text-muted">
              {{ trait }}
            </span>
          </div>
          <p v-else class="text-[13px] text-faint">{{ t('players.noTraits') }}</p>
        </section>

        <section class="rounded-lg border border-line bg-panel/50 p-4">
          <p class="mb-3 text-[13px] font-semibold text-muted">{{ t('players.identityNetwork') }}</p>
          <dl class="space-y-2">
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.steamId') }}</dt>
              <dd class="flex items-center gap-1.5 font-mono text-[13px] text-ink">
                {{ selected.steamId }}
                <CopyButton :value="selected.steamId" :label="t('players.steamId')" />
              </dd>
            </div>
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[12px] tracking-[0.06em] text-faint">{{ t('players.username') }}</dt>
              <dd class="font-mono text-[13px] text-ink">{{ selected.username ?? '—' }}</dd>
            </div>
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[12px] tracking-[0.06em] text-faint">{{ t('players.lastIp') }}</dt>
              <dd class="flex items-center gap-1 font-mono text-[12px] text-ink">
                {{ selected.ip ?? '—' }}
                <CopyButton v-if="selected.ip" :value="selected.ip" :label="t('players.copyIp')" />
              </dd>
            </div>
            <div class="flex items-center justify-between gap-3">
              <dt class="font-mono text-[12px] tracking-[0.06em] text-faint">{{ t('players.whitelistLabel') }}</dt>
              <dd class="font-mono text-[13px]" :class="selected.whitelisted ? 'text-lime' : 'text-faint'">
                {{ selected.whitelisted ? t('players.approved') : t('players.notListed') }}
              </dd>
            </div>
          </dl>
        </section>

      </div>

      <template #footer>
        <div v-if="selected" class="flex flex-wrap items-center gap-2">
          <Button variant="secondary" size="sm" @click="toggleWhitelist(selected)">
            <template #icon><Shield :size="12" /></template>
            {{ selected.whitelisted ? t('players.unwhitelist') : t('players.whitelist') }}
          </Button>
          <Button variant="ghost" size="sm" @click="toggleAdmin(selected)">
            <template #icon><Crown :size="12" /></template>
            {{ selected.accessLevel === 'admin' ? t('players.removeAdmin') : t('players.makeAdmin') }}
          </Button>
          <div class="ml-auto flex items-center gap-2">
            <Button variant="danger-outline" size="sm" @click="kick(selected)">
              <template #icon><X :size="12" /></template>
              {{ t('players.kick') }}
            </Button>
            <Button v-if="!selected.banned" variant="danger" size="sm" @click="openBan(selected)">
              <template #icon><Ban :size="12" /></template>
              {{ t('players.ban') }}
            </Button>
            <Button v-else variant="secondary" size="sm" @click="unban(selected)">
              <template #icon><Check :size="12" /></template>
              {{ t('players.unban') }}
            </Button>
          </div>
        </div>
      </template>
    </Drawer>

    <!-- Ban modal -->
    <Modal
      :open="banOpen"
      :title="t('players.banTitle')"
      :description="t('players.banDescription', { name: banTarget?.name ?? t('common.thisServer') })"
      size="sm"
      @close="banOpen = false"
    >
      <div class="space-y-4">
        <div class="incident-band relative py-3 pl-4 pr-3.5">
          <span class="control-rail control-rail-blood" aria-hidden="true" />
          <p class="flex items-start gap-2.5 text-[13px] leading-relaxed text-blood-hi">
            <AlertTriangle :size="15" class="mt-0.5 shrink-0" />
            {{ t('players.banWarning') }}
          </p>
        </div>
        <Input v-model="banReason" :label="t('players.banReason')" :placeholder="t('players.banReasonPlaceholder')" data-autofocus />
        <Textarea
          v-model="banMessage"
          :label="t('players.banMessage')"
          :placeholder="t('players.banMessagePlaceholder')"
          :rows="3"
        />
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="Boolean(pendingAction)" @click="banOpen = false">{{ t('common.cancel') }}</Button>
        <Button
          variant="danger"
          :loading="pendingAction === `${banTarget?.steamId}:ban`"
          @click="submitBan"
        >
          {{ t('players.banPlayer') }}
        </Button>
      </template>
    </Modal>

    <!-- Broadcast composer -->
    <Modal
      :open="broadcastOpen"
      :title="t('players.broadcastTitle')"
      :description="t('players.broadcastDescription')"
      size="md"
      @close="broadcastOpen = false"
    >
      <div class="space-y-4">
        <div class="flex flex-wrap items-center gap-2 rounded-md border border-line bg-inset px-3.5 py-3">
          <Megaphone :size="16" class="text-blood-hi" />
          <span class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.broadcastChannel') }}</span>
          <span class="font-mono text-[12px] text-ink">{{ t('players.broadcastChannelValue') }}</span>
          <span class="ml-auto font-mono text-[12px] text-faint">{{ t('players.broadcastListening', { count: server?.game.playersOnline ?? 0 }) }}</span>
        </div>
        <Textarea
          v-model="broadcastMessage"
          :label="t('players.broadcastMessage')"
          :placeholder="t('players.broadcastPlaceholder')"
          :rows="4"
          :maxlength="240"
          data-autofocus
          :hint="t('players.broadcastHint')"
        />
        <div class="rounded-md border border-line bg-inset px-3.5 py-3">
          <p class="mb-2 font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('players.broadcastPreview') }}</p>
          <p class="break-words font-mono text-[13px] leading-relaxed text-lime">
            <span class="text-faint">{{ t('players.broadcastPreviewTag') }}</span>
            {{ broadcastMessage.trim() || t('players.broadcastPreviewEmpty') }}
          </p>
        </div>
        <div class="flex items-center justify-between font-mono text-[12px] tracking-[0.06em] text-faint">
          <span>{{ t('players.broadcastCounter', { count: broadcastMessage.trim().length }) }}</span>
          <span>{{ t('players.broadcastSource') }}</span>
        </div>
      </div>
      <template #footer>
        <Button variant="ghost" :disabled="broadcasting" @click="broadcastOpen = false">{{ t('common.cancel') }}</Button>
        <Button
          variant="primary"
          :loading="broadcasting"
          :disabled="!broadcastMessage.trim()"
          @click="sendBroadcast"
        >
          <template #icon><Megaphone :size="13" /></template>
          {{ t('players.sendBroadcast') }}
        </Button>
      </template>
    </Modal>
  </div>
</template>