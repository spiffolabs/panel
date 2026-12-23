<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Blocks,
  ExternalLink,
  ImageOff,
  MoreHorizontal,
  Plus,
  RefreshCw,
  RotateCw,
  Search,
  Trash2,
  Wrench,
  X,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Badge from '@/components/ui/Badge.vue';
import StatusPill from '@/components/ui/StatusPill.vue';
import Dropdown from '@/components/ui/Dropdown.vue';
import Modal from '@/components/ui/Modal.vue';
import Tabs from '@/components/ui/Tabs.vue';
import InfoHint from '@/components/ui/InfoHint.vue';
import type { TabItem } from '@/components/ui/types';
import Input from '@/components/ui/Input.vue';
import Textarea from '@/components/ui/Textarea.vue';
import Toggle from '@/components/ui/Toggle.vue';
import Skeleton from '@/components/ui/Skeleton.vue';
import SpiffoMark from '@/components/brand/SpiffoMark.vue';
import { api, humanizeError, isAbortError } from '@/lib/api';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useEventsStore } from '@/stores/events';
import { formatBytes, formatNumber, formatRelative } from '@/lib/format';
import type { Mod, WorkshopItem } from '@/types/api';

const route = useRoute();
const router = useRouter();
const servers = useServersStore();
const ui = useUiStore();
const events = useEventsStore();
const { t } = useI18n();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);

const mods = ref<Mod[]>([]);
const loading = ref(true);
const error = ref('');
const restartRequired = ref(false);
const steamConfigured = ref(true);
const refreshing = ref(false);
const reordering = ref(false);
const pendingEnable = ref<string | null>(null);
const removing = ref<string | null>(null);
const restarting = ref(false);
const failedPreviews = ref<Set<string>>(new Set());
const modWarnings = ref<string[]>([]);

const addOpen = ref(false);
const addTab = ref('ids');
const addIdsText = ref('');
const addError = ref('');
const adding = ref(false);
const searchQuery = ref('');
const searchResults = ref<WorkshopItem[]>([]);
const searching = ref(false);
const searchError = ref('');
const searchTotal = ref(0);
const quickAddText = ref('');
const quickAddError = ref('');

let searchTimer: number | undefined;
let revisionTimer: number | undefined;
let searchController: AbortController | null = null;
let loadGeneration = 0;
let metadataGeneration = 0;

const enabledMods = computed(() => mods.value.filter((mod) => mod.enabled));
const serverRunning = computed(() => server.value?.status === 'running');
const totalSize = computed(() => mods.value.reduce((sum, mod) => sum + (mod.sizeBytes ?? 0), 0));
const installedIds = computed(() => new Set(mods.value.map((mod) => mod.workshopId)));

const addTabs = computed<TabItem[]>(() => [
  { value: 'ids', label: t('mods.tabIds'), icon: Plus },
  { value: 'search', label: t('mods.tabSearch'), icon: Search, count: searchTotal.value || undefined },
]);

async function loadMods(quiet = false): Promise<boolean> {
  const request = ++loadGeneration;
  const id = serverId.value;
  if (quiet) refreshing.value = true;
  else loading.value = true;
  error.value = '';
  try {
    const result = await api.mods(id);
    if (request !== loadGeneration || serverId.value !== id) return false;
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    restartRequired.value = result.restartRequired;
    steamConfigured.value = result.steamConfigured;
    return true;
  } catch (err) {
    if (request !== loadGeneration || serverId.value !== id) return false;
    error.value = humanizeError(err, t('mods.loadError'));
    return false;
  } finally {
    if (request === loadGeneration) {
      loading.value = false;
      refreshing.value = false;
    }
  }
}

function markPreviewFailed(id: string) {
  failedPreviews.value = new Set([...failedPreviews.value, id]);
}

function previewFor(mod: Mod): string | null {
  if (!mod.previewUrl) return null;
  if (failedPreviews.value.has(mod.workshopId)) return null;
  return mod.previewUrl;
}

async function refreshMetadata() {
  const request = ++metadataGeneration;
  const id = serverId.value;
  refreshing.value = true;
  try {
    const result = await api.refreshMods(id);
    if (request !== metadataGeneration || serverId.value !== id) return;
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    modWarnings.value = result.warnings ?? [];
    ui.success(t('mods.metadataRefreshed'), t('mods.metadataRefreshedMessage', { count: result.updated }, result.updated));
  } catch (err) {
    if (request !== metadataGeneration || serverId.value !== id) return;
    ui.error(t('mods.refreshFailed'), humanizeError(err));
  } finally {
    if (request === metadataGeneration) refreshing.value = false;
  }
}

async function moveMod(index: number, delta: number) {
  if (reordering.value) return;
  const target = index + delta;
  if (target < 0 || target >= mods.value.length) return;
  const previous = mods.value.slice();
  const next = mods.value.slice();
  const [moved] = next.splice(index, 1);
  next.splice(target, 0, moved);
  mods.value = next;
  reordering.value = true;
  try {
    const result = await api.reorderMods(
      serverId.value,
      next.map((mod) => mod.workshopId),
    );
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    restartRequired.value = result.restartRequired;
    ui.success(t('mods.orderSaved'), t('mods.orderSavedMessage'));
  } catch (err) {
    mods.value = previous;
    ui.error(t('mods.reorderFailed'), humanizeError(err));
  } finally {
    reordering.value = false;
  }
}

async function toggleEnabled(mod: Mod, enabled: boolean) {
  if (pendingEnable.value) return;
  pendingEnable.value = mod.workshopId;
  try {
    const result = await api.setModEnabled(serverId.value, mod.workshopId, enabled);
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    restartRequired.value = result.restartRequired;
    ui.success(
      enabled ? t('mods.modEnabled') : t('mods.modDisabled'),
      enabled
        ? t('mods.modEnabledMessage', { name: mod.name })
        : t('mods.modDisabledMessage', { name: mod.name }),
    );
  } catch (err) {
    ui.error(t('mods.toggleFailed'), humanizeError(err));
  } finally {
    pendingEnable.value = null;
  }
}

async function removeMod(mod: Mod) {
  const confirmed = await ui.confirm({
    title: t('mods.removeTitle', { name: mod.name }),
    consequence: t('mods.removeConsequence'),
    confirmLabel: t('mods.removeConfirm'),
    tone: 'danger',
  });
  if (!confirmed) return;
  removing.value = mod.workshopId;
  try {
    const result = await api.removeMod(serverId.value, mod.workshopId);
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    restartRequired.value = result.restartRequired;
    ui.success(t('mods.removedTitle'), t('mods.removedMessage', { name: mod.name }));
  } catch (err) {
    ui.error(t('mods.removeFailed'), humanizeError(err));
  } finally {
    removing.value = null;
  }
}

async function restartServer() {
  if (restarting.value) return;
  const running = serverRunning.value;
  const confirmed = await ui.confirm({
    title: running
      ? t('mods.restartTitleConfirm', { name: server.value?.name ?? t('common.server') })
      : t('mods.startTitleConfirm', { name: server.value?.name ?? t('common.server') }),
    consequence: running ? t('mods.restartConsequence') : t('mods.startConsequence'),
    confirmLabel: running ? t('mods.confirmRestart') : t('mods.confirmStart'),
    tone: 'warning',
  });
  if (!confirmed) return;
  restarting.value = true;
  try {
    const result = await servers.act(running ? 'restart' : 'start');
    ui.success(running ? t('mods.restartRequested') : t('mods.startRequested'), result.message);
  } catch (err) {
    ui.error(t('mods.applyFailed'), humanizeError(err));
  } finally {
    restarting.value = false;
  }
}

function openAdd() {
  addTab.value = 'ids';
  addIdsText.value = '';
  addError.value = '';
  searchQuery.value = '';
  searchResults.value = [];
  searchTotal.value = 0;
  addOpen.value = true;
  if (!steamConfigured.value) addTab.value = 'ids';
}

function parseIds(): string[] {
  return Array.from(
    new Set(
      addIdsText.value
        .split(/[\s,;]+/)
        .map((value) => value.trim())
        .filter(Boolean),
    ),
  );
}

async function submitAdd(ids?: string[]) {
  const list = ids ?? parseIds();
  addError.value = '';
  if (!list.length) {
    addError.value = t('mods.addAtLeastOne');
    return;
  }
  const invalid = list.filter((id) => !/^\d+$/.test(id));
  if (invalid.length) {
    addError.value = t('mods.invalidIds', { ids: invalid.join(', ') });
    return;
  }
  adding.value = true;
  try {
    const result = await api.addMods(serverId.value, list);
    if (result.added === 0) {
      addError.value = t('mods.alreadyInstalled');
      return;
    }
    if (Array.isArray(result.items)) {
      mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    }
    restartRequired.value = result.restartRequired;
    modWarnings.value = result.warnings ?? [];
    ui.success(
      t('mods.modsAdded'),
      t('mods.modsAddedMessage', { count: result.added }, result.added),
    );
    addOpen.value = false;
    void loadMods(true);
  } catch (err) {
    addError.value = humanizeError(err, t('mods.addFailed'));
  } finally {
    adding.value = false;
  }
}

async function quickAdd() {
  const raw = quickAddText.value.trim();
  if (!raw || adding.value) return;
  quickAddError.value = '';
  addError.value = '';
  addIdsText.value = raw;
  await submitAdd();
  if (addError.value) {
    quickAddError.value = addError.value;
    addError.value = '';
  } else {
    quickAddText.value = '';
  }
}

async function runSearch() {
  if (!steamConfigured.value) return;
  searchController?.abort();
  searchController = new AbortController();
  const currentController = searchController;
  searching.value = true;
  searchError.value = '';
  try {
    const result = await api.searchWorkshop(searchQuery.value.trim(), 1, currentController.signal);
    if (currentController !== searchController) return;
    steamConfigured.value = result.steamConfigured;
    searchResults.value = result.items;
    searchTotal.value = result.total;
  } catch (err) {
    if (isAbortError(err)) return;
    searchError.value = humanizeError(err, t('mods.steamSearchFailed'));
  } finally {
    if (currentController === searchController) searching.value = false;
  }
}

watch(searchQuery, () => {
  if (addTab.value !== 'search') return;
  window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => void runSearch(), 350);
});

watch(addTab, (tab) => {
  if (tab === 'search' && steamConfigured.value && !searchResults.value.length) {
    void runSearch();
  }
});

watch(
  () => events.serverRevision,
  () => {
    if (serverId.value) {
      window.clearTimeout(revisionTimer);
      revisionTimer = window.setTimeout(() => void loadMods(true), 250);
    }
  },
);

function onRouteQuery() {
  if (route.query.add === '1') {
    openAdd();
    const query = { ...route.query };
    delete query.add;
    void router.replace({ query });
  }
}

watch(() => route.query.add, onRouteQuery);

onMounted(() => {
  void loadMods();
  onRouteQuery();
});

onBeforeUnmount(() => {
  loadGeneration += 1;
  metadataGeneration += 1;
  window.clearTimeout(searchTimer);
  window.clearTimeout(revisionTimer);
  searchController?.abort();
});
</script>

<template>
  <div>
    <PageHeader :title="t('mods.title')">
      <template #actions>
        <Button variant="ghost" size="sm" :loading="refreshing" @click="refreshMetadata">
          <template #icon><RefreshCw :size="15" /></template>
          {{ t('mods.refreshMetadata') }}
        </Button>
        <Button variant="primary" size="sm" @click="openAdd">
          <template #icon><Plus :size="15" /></template>
          {{ t('mods.addMods') }}
        </Button>
      </template>
    </PageHeader>

    <!-- Restart required -->
    <div
      v-if="restartRequired"
      class="relative mb-5 flex animate-incident-in flex-wrap items-center justify-between gap-3 overflow-hidden rounded-md border border-amber/35 bg-amber/[0.07] py-3.5 pl-5 pr-4"
      role="status"
    >
      <span class="control-rail bg-amber" aria-hidden="true" />
      <div class="flex items-start gap-3">
        <RotateCw :size="18" class="mt-0.5 shrink-0 text-amber" />
        <div>
          <p class="text-[14px] font-semibold text-ink">{{ t('mods.restartTitle') }}</p>
          <p class="mt-1 text-[13px] text-muted">
            {{ t('mods.restartDescription') }}
          </p>
        </div>
      </div>
      <Button variant="primary" size="sm" :loading="restarting" @click="restartServer">
        <template #icon><RotateCw :size="14" /></template>
        {{ serverRunning ? t('mods.restartServer') : t('mods.startServer') }}
      </Button>
    </div>

    <!-- Steam offline -->
    <div
      v-if="modWarnings.length"
      class="relative mb-5 overflow-hidden rounded-md border border-amber/35 bg-amber/[0.06] py-3.5 pl-5 pr-4"
      role="status"
    >
      <span class="control-rail bg-amber" aria-hidden="true" />
      <div class="flex items-start gap-3">
        <AlertTriangle :size="17" class="mt-0.5 shrink-0 text-amber" />
        <div class="min-w-0 flex-1">
          <p class="text-[14px] font-medium text-ink">{{ t('mods.warningTitle', { count: modWarnings.length }, modWarnings.length) }}</p>
          <p class="mt-1 text-[13px] leading-relaxed text-muted">
            {{ t('mods.warningDescription') }}
          </p>
          <ul class="mt-2 space-y-1">
            <li v-for="warning in modWarnings" :key="warning" class="font-mono text-[12px] leading-relaxed text-amber">
              {{ warning }}
            </li>
          </ul>
        </div>
        <button
          type="button"
          class="flex h-10 w-10 shrink-0 items-center justify-center rounded-md text-faint hover:bg-panel2 hover:text-ink"
          :aria-label="t('mods.dismissWarnings')"
          @click="modWarnings = []"
        >
          <X :size="16" />
        </button>
      </div>
    </div>

    <div
      v-if="!steamConfigured"
      class="mb-5 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-line bg-panel px-4 py-3.5"
    >
      <div class="flex items-start gap-3">
        <div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-md border border-line bg-elev text-blood-hi">
          <Wrench :size="16" />
        </div>
        <div>
          <p class="text-[14px] font-medium text-ink">{{ t('mods.steamOfflineTitle') }}</p>
          <p class="mt-1 max-w-2xl text-[13px] leading-relaxed text-muted">
            {{ t('mods.steamOfflineDescription') }}
          </p>
        </div>
      </div>
      <Button variant="secondary" size="sm" @click="router.push('/system')">{{ t('mods.openSystem') }}</Button>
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
      <Button variant="ghost" size="sm" @click="loadMods()">{{ t('common.tryAgain') }}</Button>
    </div>

    <!-- Summary strip -->
    <div class="stagger-grid mb-6 grid grid-cols-2 gap-3 lg:grid-cols-4">
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px] bg-blood" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('mods.summaryInstalled') }}</p>
        <p class="mt-2 font-mono text-[24px] font-semibold leading-none text-ink">{{ formatNumber(mods.length) }}</p>
      </div>
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px] bg-olive" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('mods.summaryActive') }}</p>
        <p class="mt-2 flex items-baseline gap-1.5 font-mono text-[24px] font-semibold leading-none text-lime">
          {{ enabledMods.length }}
          <span class="font-mono text-[13px] font-normal text-faint">/ {{ mods.length }}</span>
        </p>
      </div>
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px] bg-cyan" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('mods.summarySize') }}</p>
        <p class="mt-2 font-mono text-[24px] font-semibold leading-none text-ink">{{ formatBytes(totalSize) }}</p>
      </div>
      <div class="relative overflow-hidden rounded-lg border border-line bg-panel p-4 shadow-card">
        <span class="absolute inset-x-0 top-0 h-[3px]" :class="steamConfigured ? 'bg-lime' : 'bg-amber'" aria-hidden="true" />
        <p class="font-mono text-[12px] tracking-[0.02em] text-faint">{{ t('mods.summarySteam') }}</p>
        <p class="mt-2 flex items-center gap-2 font-mono text-[13px] font-medium tracking-[0.01em]" :class="steamConfigured ? 'text-lime' : 'text-amber'">
          <span class="h-2 w-2 rounded-full" :class="steamConfigured ? 'bg-lime' : 'bg-amber'" />
          {{ steamConfigured ? t('mods.connected') : t('mods.keyMissing') }}
        </p>
      </div>
    </div>

    <div class="grid items-start gap-5 xl:grid-cols-[minmax(0,1fr)_340px]">
      <!-- Load order -->
      <section class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
        <header class="flex flex-wrap items-center justify-between gap-3 border-b border-line/80 bg-panel2/25 px-5 py-4">
          <div class="flex min-w-0 items-center gap-3">
            <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-blood/25 bg-blood/[0.08] text-blood-hi">
              <Blocks :size="16" :stroke-width="1.8" />
            </span>
            <div class="min-w-0">
              <h2 class="card-title">{{ t('mods.eyebrow') }}</h2>
              <p class="mt-1 font-mono text-[12px] text-faint">{{ enabledMods.length }} / {{ mods.length }} · {{ formatBytes(totalSize) }}</p>
            </div>
          </div>
          <Badge :tone="restartRequired ? 'amber' : steamConfigured ? 'lime' : 'muted'">
            {{ restartRequired ? t('mods.restartBadge') : steamConfigured ? t('mods.connected') : t('mods.keyMissing') }}
          </Badge>
        </header>

        <div v-if="loading && !mods.length" class="space-y-3 p-5">
          <Skeleton v-for="n in 3" :key="n" class="h-24" />
        </div>

        <div v-else-if="!mods.length" class="p-5">
          <EmptyState
            :title="t('mods.addTileTitle')"
            :description="t('mods.addTileDescription')"
            :icon="Blocks"
          >
            <Button variant="primary" size="sm" @click="openAdd">
              <template #icon><Plus :size="15" /></template>
              {{ t('mods.addMods') }}
            </Button>
          </EmptyState>
        </div>

        <div v-else class="divide-y divide-line/60">
          <article
            v-for="(mod, index) in mods"
            :key="mod.workshopId"
            class="group relative flex flex-col gap-3 px-4 py-4 transition-colors duration-150 hover:bg-panel2/35 sm:px-5 lg:flex-row lg:items-center"
            :class="!mod.enabled ? 'opacity-80' : ''"
          >
            <span
              v-if="!mod.enabled"
              class="absolute inset-y-2 left-0 w-[3px] rounded-full bg-linehi"
              aria-hidden="true"
            />
            <div class="flex min-w-0 flex-1 items-start gap-3.5">
              <span class="w-8 shrink-0 pt-1 font-mono text-[13px] text-faint">#{{ String(index + 1).padStart(2, '0') }}</span>
              <div class="relative hidden h-12 w-20 shrink-0 overflow-hidden rounded-md border border-line bg-elev sm:block">
                <img
                  v-if="previewFor(mod)"
                  :src="previewFor(mod) ?? ''"
                  :alt="mod.name"
                  loading="lazy"
                  class="h-full w-full object-cover"
                  @error="markPreviewFailed(mod.workshopId)"
                />
                <div v-else class="flex h-full w-full items-center justify-center text-faint">
                  <SpiffoMark :size="32" class="opacity-60" />
                </div>
              </div>
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-2">
                  <h2 class="min-w-0 truncate text-[15px] font-semibold tracking-[-0.005em] text-ink">{{ mod.name }}</h2>
                  <span
                    class="rounded border px-1.5 py-0.5 font-mono text-[12px] leading-[18px]"
                    :class="mod.enabled ? 'border-lime/30 bg-lime/10 text-lime' : 'border-line bg-panel2 text-faint'"
                  >
                    {{ mod.enabled ? t('mods.enabled') : t('mods.disabled') }}
                  </span>
                  <span class="rounded border border-line bg-panel2 px-1.5 py-0.5 font-mono text-[12px] leading-[18px] text-muted">
                    v{{ mod.version }}
                  </span>
                </div>
                <p class="mt-1 truncate font-mono text-[12px] tracking-[0.01em] text-faint">
                  {{ mod.workshopId }} · {{ mod.author }} · {{ mod.modId }}
                </p>
                <p class="mt-1.5 line-clamp-2 text-[13px] leading-relaxed text-muted">
                  {{ mod.description }}
                </p>
                <div class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[12px] text-faint">
                  <span>{{ formatBytes(mod.sizeBytes) }}</span>
                  <span class="text-linehi">·</span>
                  <span>{{ t('mods.updated', { time: formatRelative(mod.updatedAt) }) }}</span>
                  <span v-if="removing === mod.workshopId" class="flex items-center gap-1.5 text-amber">
                    <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-amber" /> {{ t('mods.removing') }}
                  </span>
                  <span v-else-if="pendingEnable === mod.workshopId" class="flex items-center gap-1.5 text-amber">
                    <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-amber" /> {{ t('mods.saving') }}
                  </span>
                  <span v-else-if="!mod.enabled" class="text-amber">{{ t('mods.notLoaded') }}</span>
                  <span v-else class="text-lime">{{ t('mods.inLoadOrder') }}</span>
                  <span class="text-linehi">·</span>
                  <a
                    class="flex items-center gap-1 text-muted transition-colors hover:text-blood-hi"
                    :href="`https://steamcommunity.com/sharedfiles/filedetails/?id=${mod.workshopId}`"
                    target="_blank"
                    rel="noopener noreferrer"
                    @click.stop
                  >
                    {{ t('mods.workshop') }}
                    <ExternalLink :size="12" />
                  </a>
                </div>
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-2 self-end pl-[46px] lg:self-center lg:pl-0">
              <Toggle
                :model-value="mod.enabled"
                :aria-label="mod.enabled ? t('mods.toggleEnabledLabel') : t('mods.toggleDisabledLabel')"
                :disabled="pendingEnable !== null"
                @update:model-value="(value) => toggleEnabled(mod, value)"
              />
              <div class="flex items-center gap-0.5 rounded-md border border-line bg-inset/60 p-0.5">
                <IconButton
                  :label="t('mods.moveUp')"
                  size="sm"
                  class="!h-9 !w-9"
                  :disabled="index === 0 || reordering"
                  @click="moveMod(index, -1)"
                >
                  <ArrowUp :size="15" />
                </IconButton>
                <IconButton
                  :label="t('mods.moveDown')"
                  size="sm"
                  class="!h-9 !w-9"
                  :disabled="index === mods.length - 1 || reordering"
                  @click="moveMod(index, 1)"
                >
                  <ArrowDown :size="15" />
                </IconButton>
              </div>
              <Dropdown width="14rem">
                <template #trigger="{ toggle, open }">
                  <IconButton :label="t('mods.modActions')" size="sm" class="!h-10 !w-10" :active="open" @click.stop="toggle">
                    <MoreHorizontal />
                  </IconButton>
                </template>
                <template #content>
                  <button type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-muted hover:bg-panel2 hover:text-ink" @click="refreshMetadata">
                    <RefreshCw :size="15" /> {{ t('mods.refreshMetadata') }}
                  </button>
                  <button type="button" class="flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-left text-[14px] text-blood-hi hover:bg-blood/15" @click="removeMod(mod)">
                    <Trash2 :size="15" /> {{ t('mods.removeMod') }}
                  </button>
                </template>
              </Dropdown>
            </div>
          </article>
        </div>
      </section>

      <!-- Quick add + notes -->
      <aside class="space-y-5 xl:sticky xl:top-[84px]">
        <div class="rounded-lg border border-dashed border-linehi/80 bg-panel/70 p-5">
          <div class="flex items-center gap-3">
            <span class="flex h-10 w-10 items-center justify-center rounded-md border border-blood/30 bg-blood/[0.08] text-blood-hi">
              <Blocks :size="20" :stroke-width="1.6" />
            </span>
            <div>
              <h2 class="text-[16px] font-semibold text-ink">{{ t('mods.addTileTitle') }}</h2>
              <p class="mt-0.5 font-mono text-[12px] text-faint">{{ t('mods.tagWorkshopId') }}</p>
            </div>
          </div>
          <p class="mt-4 text-[13px] leading-relaxed text-muted">
            {{ t('mods.addTileDescription') }}
          </p>
          <Textarea
            v-model="quickAddText"
            class="mt-4"
            :rows="3"
            :aria-label="t('mods.idsLabel')"
            :placeholder="t('mods.idsPlaceholder')"
            :error="quickAddError"
            mono
          />
          <Button
            variant="primary"
            block
            class="mt-3"
            :loading="adding"
            :disabled="!quickAddText.trim()"
            @click="quickAdd"
          >
            <template #icon><Plus :size="15" /></template>
            {{ t('common.add') }}
          </Button>
          <Button variant="ghost" block class="mt-2" @click="openAdd">
            <template #icon><Search :size="15" /></template>
            {{ steamConfigured ? t('mods.tagSteamSearch') : t('mods.tagSearchOffline') }}
          </Button>
          <div class="mt-4 flex flex-wrap gap-2 border-t border-line/70 pt-4">
            <Badge tone="orange">{{ t('mods.tagWorkshopId') }}</Badge>
            <Badge v-if="steamConfigured" tone="cyan">{{ t('mods.tagSteamSearch') }}</Badge>
            <Badge v-else tone="muted">{{ t('mods.tagSearchOffline') }}</Badge>
          </div>
        </div>
        <div class="rounded-lg border border-line bg-panel/60 p-4">
          <p class="font-mono text-[12px] leading-relaxed tracking-[0.01em] text-faint">{{ t('mods.footerNote') }}</p>
        </div>
      </aside>
    </div>

    <!-- Add mods modal -->
    <Modal
      :open="addOpen"
      :title="t('mods.addModalTitle')"
      :description="t('mods.addModalDescription')"
      size="lg"
      @close="addOpen = false"
    >
      <div class="mb-4 flex items-center gap-2">
        <Tabs v-model="addTab" :tabs="addTabs" :aria-label="t('mods.tabsLabel')" class="min-w-0 flex-1" />
        <InfoHint :content="t('mods.steamNote')" :label="t('common.moreInfo', { topic: t('mods.addModalTitle') })" />
      </div>

      <div v-if="addTab === 'ids'" class="space-y-4">
        <Textarea
          v-model="addIdsText"
          :label="t('mods.idsLabel')"
          :placeholder="t('mods.idsPlaceholder')"
          :hint="t('mods.idsHint')"
          :rows="6"
          mono
          data-autofocus
          :error="addError"
        />
      </div>

      <div v-else class="space-y-3">
        <div v-if="!steamConfigured" class="relative overflow-hidden rounded-md border border-amber/35 bg-amber/[0.06] px-4 py-8 text-center">
          <Wrench :size="24" class="mx-auto mb-3 text-amber" />
          <p class="text-[16px] font-semibold text-ink">{{ t('mods.searchNeedsKeyTitle') }}</p>
          <p class="mx-auto mt-2 max-w-sm text-[14px] leading-relaxed text-muted">
            {{ t('mods.searchNeedsKeyDescription') }}
          </p>
          <Button variant="secondary" size="sm" class="mt-3" @click="addOpen = false; router.push('/system')">
            {{ t('mods.openSystemSettings') }}
          </Button>
        </div>
        <template v-else>
          <div class="relative">
            <Search :size="16" class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-faint" />
            <input
              v-model="searchQuery"
              type="text"
              :placeholder="t('mods.searchPlaceholder')"
              :aria-label="t('mods.searchLabel')"
              class="h-11 w-full rounded-md border border-line bg-elev pl-10 pr-10 text-[15px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-2 focus:ring-orange/25"
            />
            <button
              v-if="searchQuery"
              type="button"
              class="absolute right-2 top-1/2 flex h-8 w-8 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
              :aria-label="t('mods.clearSearch')"
              @click="searchQuery = ''"
            >
              <X :size="15" />
            </button>
          </div>
          <p v-if="searchError" class="text-[13px] text-blood-hi">{{ searchError }}</p>
          <div v-if="searching" class="space-y-2">
            <Skeleton v-for="n in 4" :key="n" class="h-16" />
          </div>
          <div v-else-if="!searchResults.length" class="rounded-md border border-dashed border-line bg-elev/40 px-4 py-10 text-center">
            <Search :size="22" class="mx-auto mb-3 text-faint" />
            <p class="text-[14px] text-muted">{{ searchQuery ? t('mods.noWorkshopResults') : t('mods.searchWorkshopPrompt') }}</p>
          </div>
          <div v-else class="max-h-[360px] space-y-2 overflow-y-auto pr-1 scroll-thin">
            <div
              v-for="item in searchResults"
              :key="item.id"
              class="flex items-center gap-3 rounded-md border border-line bg-panel/60 p-3"
            >
              <div class="h-11 w-16 shrink-0 overflow-hidden rounded border border-line bg-elev">
                <img v-if="item.previewUrl" :src="item.previewUrl" :alt="item.title" loading="lazy" class="h-full w-full object-cover" />
                <div v-else class="flex h-full w-full items-center justify-center text-faint">
                  <Blocks :size="16" />
                </div>
              </div>
              <div class="min-w-0 flex-1">
                <p class="truncate text-[14px] font-medium text-ink">{{ item.title }}</p>
                <p class="mt-0.5 truncate font-mono text-[12px] text-faint">
                  {{ item.creator }} · {{ t('mods.subscriptions', { count: formatNumber(item.subscriptions) }) }} · {{ formatBytes(item.fileSize) }}
                </p>
              </div>
              <Badge v-if="installedIds.has(item.id)" tone="muted">{{ t('mods.installed') }}</Badge>
              <Button
                v-else
                variant="secondary"
                size="sm"
                :disabled="adding"
                @click="submitAdd([item.id])"
              >
                <template #icon><Plus :size="14" /></template>
                {{ t('common.add') }}
              </Button>
            </div>
          </div>
          <p class="flex items-center justify-between font-mono text-[12px] tracking-[0.02em] text-faint">
            <span>{{ t('mods.resultsPage', { count: searchTotal }) }}</span>
            <span>{{ t('mods.steamWebApi') }}</span>
          </p>
        </template>
      </div>

      <template #footer>
        <Button variant="ghost" :disabled="adding" @click="addOpen = false">{{ t('common.cancel') }}</Button>
        <Button
          v-if="addTab === 'ids'"
          variant="primary"
          :loading="adding"
          :disabled="!addIdsText.trim()"
          @click="submitAdd()"
        >
          <template #icon><Plus :size="15" /></template>
          {{ t('mods.addToServer') }}
        </Button>
      </template>
    </Modal>
  </div>
</template>