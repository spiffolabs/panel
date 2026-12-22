<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Blocks,
  ExternalLink,
  ImageOff,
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

let searchTimer: number | undefined;
let searchController: AbortController | null = null;

const enabledMods = computed(() => mods.value.filter((mod) => mod.enabled));
const serverRunning = computed(() => server.value?.status === 'running');
const totalSize = computed(() => mods.value.reduce((sum, mod) => sum + (mod.sizeBytes ?? 0), 0));
const installedIds = computed(() => new Set(mods.value.map((mod) => mod.workshopId)));

const addTabs: TabItem[] = [
  { value: 'ids', label: 'Workshop IDs', icon: Plus },
  { value: 'search', label: 'Search Steam', icon: Search, count: searchTotal.value || undefined },
];

async function loadMods(quiet = false) {
  if (quiet) refreshing.value = true;
  else loading.value = true;
  error.value = '';
  try {
    const result = await api.mods(serverId.value);
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    restartRequired.value = result.restartRequired;
    steamConfigured.value = result.steamConfigured;
  } catch (err) {
    error.value = humanizeError(err, 'Could not load the mod list.');
  } finally {
    loading.value = false;
    refreshing.value = false;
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
  refreshing.value = true;
  try {
    const result = await api.refreshMods(serverId.value);
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    modWarnings.value = result.warnings ?? [];
    ui.success('Workshop metadata refreshed', `${result.updated} mod${result.updated === 1 ? '' : 's'} updated.`);
  } catch (err) {
    ui.error('Could not refresh metadata', humanizeError(err));
  } finally {
    refreshing.value = false;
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
    ui.success('Load order saved', 'Restart the server to apply the new order.');
  } catch (err) {
    mods.value = previous;
    ui.error('Could not reorder mods', humanizeError(err));
  } finally {
    reordering.value = false;
  }
}

async function toggleEnabled(mod: Mod, enabled: boolean) {
  if (pendingEnable.value) return;
  pendingEnable.value = mod.workshopId;
  try {
    const activeIds = mods.value
      .filter((entry) => (entry.workshopId === mod.workshopId ? enabled : entry.enabled))
      .sort((a, b) => a.order - b.order)
      .map((entry) => entry.modId);
    const result = await api.saveConfig(serverId.value, {
      ini: { Mods: activeIds.join(';') },
    });
    mod.enabled = enabled;
    restartRequired.value = result.restartRequired || true;
    ui.success(
      enabled ? 'Mod enabled' : 'Mod disabled',
      `${mod.name} ${enabled ? 'added to' : 'removed from'} the active load order. Restart required.`,
    );
  } catch (err) {
    ui.error('Could not change mod state', humanizeError(err));
  } finally {
    pendingEnable.value = null;
  }
}

async function removeMod(mod: Mod) {
  const confirmed = await ui.confirm({
    title: `Remove ${mod.name}?`,
    consequence:
      'The workshop subscription and active mod entry are removed from the server configuration. The world may fail to load if the mod added items or buildings. A restart is required.',
    confirmLabel: 'Remove mod',
    tone: 'danger',
  });
  if (!confirmed) return;
  removing.value = mod.workshopId;
  try {
    const result = await api.removeMod(serverId.value, mod.workshopId);
    mods.value = result.items.slice().sort((a, b) => a.order - b.order);
    restartRequired.value = result.restartRequired;
    ui.success('Mod removed', `${mod.name} is no longer subscribed. Restart required.`);
  } catch (err) {
    ui.error('Could not remove mod', humanizeError(err));
  } finally {
    removing.value = null;
  }
}

async function restartServer() {
  if (restarting.value) return;
  const running = serverRunning.value;
  const confirmed = await ui.confirm({
    title: running ? `Restart ${server.value?.name ?? 'server'}?` : `Start ${server.value?.name ?? 'server'}?`,
    consequence: running
      ? 'The world is saved, then the server restarts to apply mod and configuration changes. Everyone online is disconnected and reconnects automatically.'
      : 'The server is stopped. Starting it loads the new mod configuration on boot.',
    confirmLabel: running ? 'Restart server' : 'Start server',
    tone: 'warning',
  });
  if (!confirmed) return;
  restarting.value = true;
  try {
    const result = await servers.act(running ? 'restart' : 'start');
    ui.success(running ? 'Restart requested' : 'Start requested', result.message);
  } catch (err) {
    ui.error('Could not apply the mod changes', humanizeError(err));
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
    addError.value = 'Add at least one workshop ID.';
    return;
  }
  const invalid = list.filter((id) => !/^\d+$/.test(id));
  if (invalid.length) {
    addError.value = `Workshop IDs are numeric. Check: ${invalid.join(', ')}`;
    return;
  }
  adding.value = true;
  try {
    const result = await api.addMods(serverId.value, list);
    if (result.added === 0) {
      addError.value = 'Those workshop IDs are already installed.';
      return;
    }
    await loadMods(true);
    restartRequired.value = result.restartRequired;
    modWarnings.value = result.warnings ?? [];
    ui.success(
      'Mods added',
      `${result.added} workshop entr${result.added === 1 ? 'y' : 'ies'} added. Restart required.`,
    );
    addOpen.value = false;
  } catch (err) {
    addError.value = humanizeError(err, 'Could not add those workshop items.');
  } finally {
    adding.value = false;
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
    searchError.value = humanizeError(err, 'Steam search failed.');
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
      window.setTimeout(() => void loadMods(true), 250);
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
  window.clearTimeout(searchTimer);
  searchController?.abort();
});
</script>

<template>
  <div>
    <PageHeader
      eyebrow="Workshop load order"
      title="Mods"
      :description="`${mods.length} workshop mods installed · ${enabledMods.length} active · ${formatBytes(totalSize)} on disk · changes require a restart.`"
    >
      <template #actions>
        <Button variant="ghost" size="sm" :loading="refreshing" @click="refreshMetadata">
          <template #icon><RefreshCw :size="13" /></template>
          Refresh metadata
        </Button>
        <Button variant="primary" size="sm" @click="openAdd">
          <template #icon><Plus :size="13" /></template>
          Add mods
        </Button>
      </template>
    </PageHeader>

    <!-- Restart required -->
    <div
      v-if="restartRequired"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-amber/30 bg-amber/[0.07] px-4 py-3"
      role="status"
    >
      <div class="flex items-start gap-2.5">
        <RotateCw :size="15" class="mt-0.5 shrink-0 text-amber" />
        <div>
          <p class="text-[12px] font-semibold text-ink">Restart required to apply changes</p>
          <p class="mt-0.5 text-[11px] text-muted">
            The load order was updated on disk. Project Zomboid only reads WorkshopItems and Mods at boot.
          </p>
        </div>
      </div>
      <Button variant="primary" size="sm" :loading="restarting" @click="restartServer">
        <template #icon><RotateCw :size="12" /></template>
        {{ serverRunning ? 'Restart server' : 'Start server' }}
      </Button>
    </div>

    <!-- Steam offline -->
    <div
      v-if="modWarnings.length"
      class="mb-4 rounded-md border border-amber/25 bg-amber/[0.05] px-4 py-3"
      role="status"
    >
      <div class="flex items-start gap-2.5">
        <AlertTriangle :size="14" class="mt-0.5 shrink-0 text-amber" />
        <div class="min-w-0 flex-1">
          <p class="text-[11.5px] font-medium text-ink">Mod metadata warning{{ modWarnings.length === 1 ? '' : 's' }}</p>
          <p class="mt-0.5 text-[10.5px] leading-relaxed text-muted">
            The change succeeded, but some workshop IDs could not be resolved. Fallback entries are still installed.
          </p>
          <ul class="mt-1.5 space-y-0.5">
            <li v-for="warning in modWarnings" :key="warning" class="font-mono text-[9.5px] leading-relaxed text-amber/90">
              {{ warning }}
            </li>
          </ul>
        </div>
        <button
          type="button"
          class="flex h-8 w-8 shrink-0 items-center justify-center rounded text-faint hover:bg-panel2 hover:text-ink"
          aria-label="Dismiss mod warnings"
          @click="modWarnings = []"
        >
          <X :size="12" />
        </button>
      </div>
    </div>

    <div
      v-if="!steamConfigured"
      class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-md border border-line bg-panel px-4 py-3"
    >
      <div class="flex items-start gap-2.5">
        <div class="flex h-7 w-7 shrink-0 items-center justify-center rounded border border-line bg-elev text-faint">
          <Wrench :size="13" />
        </div>
        <div>
          <p class="text-[12px] font-medium text-ink">Steam metadata is offline</p>
          <p class="mt-0.5 max-w-2xl text-[11px] leading-relaxed text-muted">
            Add a Steam Web API key in System to fetch titles, previews and search results. Adding mods
            by workshop ID still works — entries fall back to the ID as their name.
          </p>
        </div>
      </div>
      <Button variant="secondary" size="sm" @click="router.push('/system')">Open System</Button>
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
      <Button variant="ghost" size="sm" @click="loadMods()">Try again</Button>
    </div>

    <!-- Summary strip -->
    <div class="mb-4 grid grid-cols-2 divide-x divide-line overflow-hidden rounded-lg border border-line bg-panel shadow-card lg:grid-cols-4">
      <div class="px-4 py-3">
        <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Installed</p>
        <p class="mt-1 text-[15px] font-semibold text-ink">{{ formatNumber(mods.length) }}</p>
      </div>
      <div class="px-4 py-3">
        <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Active in load order</p>
        <p class="mt-1 flex items-baseline gap-1 text-[15px] font-semibold text-lime">
          {{ enabledMods.length }}
          <span class="font-mono text-[9px] font-normal text-faint">/ {{ mods.length }}</span>
        </p>
      </div>
      <div class="px-4 py-3">
        <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Workshop size</p>
        <p class="mt-1 text-[15px] font-semibold text-ink">{{ formatBytes(totalSize) }}</p>
      </div>
      <div class="px-4 py-3">
        <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">Steam metadata</p>
        <p class="mt-1 flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-wider" :class="steamConfigured ? 'text-lime' : 'text-amber'">
          <span class="h-1.5 w-1.5 rounded-full" :class="steamConfigured ? 'bg-lime' : 'bg-amber'" />
          {{ steamConfigured ? 'connected' : 'key missing' }}
        </p>
      </div>
    </div>

    <div v-if="loading && !mods.length" class="grid gap-4 xl:grid-cols-2">
      <Skeleton v-for="n in 3" :key="n" class="h-[300px]" />
    </div>

    <div v-else class="grid items-start gap-4 xl:grid-cols-2">
      <article
        v-for="(mod, index) in mods"
        :key="mod.workshopId"
        class="group overflow-hidden rounded-lg border bg-panel shadow-card transition-colors"
        :class="mod.enabled ? 'border-line hover:border-linehi' : 'border-line/70 opacity-80 hover:opacity-100'"
      >
        <div class="relative h-[148px] overflow-hidden bg-elev">
          <img
            v-if="previewFor(mod)"
            :src="previewFor(mod) ?? ''"
            :alt="`${mod.name} preview`"
            loading="lazy"
            class="h-full w-full object-cover transition-transform duration-500 group-hover:scale-[1.02]"
            @error="markPreviewFailed(mod.workshopId)"
          />
          <div v-else class="relative flex h-full w-full items-center justify-center overflow-hidden">
            <div class="absolute inset-0" style="background: radial-gradient(ellipse at 30% 20%, rgba(255,107,44,0.12), transparent 60%), radial-gradient(ellipse at 80% 90%, rgba(90,215,232,0.08), transparent 55%)" />
            <div class="absolute inset-0 halftone opacity-30" />
            <div class="relative flex flex-col items-center gap-2 text-faint">
              <SpiffoMark :size="42" class="opacity-60" />
              <span class="flex items-center gap-1 font-mono text-[9px] uppercase tracking-wider">
                <ImageOff :size="10" />
                no steam preview
              </span>
            </div>
          </div>
          <div class="pointer-events-none absolute inset-x-0 top-0 h-16 bg-gradient-to-b from-[#070b09]/85 to-transparent" />
          <div class="pointer-events-none absolute inset-0 bg-gradient-to-t from-[#0b110e] via-transparent to-black/15" />
          <div class="absolute left-3 top-3 flex items-center gap-1.5">
            <span
              class="rounded border px-1.5 py-0.5 font-mono text-[8px] uppercase tracking-[0.12em] backdrop-blur"
              :class="mod.enabled ? 'border-lime/30 bg-[#0b110e]/80 text-lime' : 'border-line bg-[#0b110e]/80 text-faint'"
            >
              {{ mod.enabled ? 'enabled' : 'disabled' }}
            </span>
            <span class="rounded border border-line bg-[#0b110e]/80 px-1.5 py-0.5 font-mono text-[8px] uppercase tracking-wider text-muted backdrop-blur">
              v{{ mod.version }}
            </span>
          </div>
          <div class="absolute right-3 top-3 flex items-center gap-1">
            <IconButton
              label="Move up in load order"
              size="sm"
              variant="outline"
              class="!h-6 !w-6 !border-linehi/70 !bg-[#0b110e]/80"
              :disabled="index === 0 || reordering"
              @click="moveMod(index, -1)"
            >
              <ArrowUp :size="11" />
            </IconButton>
            <IconButton
              label="Move down in load order"
              size="sm"
              variant="outline"
              class="!h-6 !w-6 !border-linehi/70 !bg-[#0b110e]/80"
              :disabled="index === mods.length - 1 || reordering"
              @click="moveMod(index, 1)"
            >
              <ArrowDown :size="11" />
            </IconButton>
          </div>
        </div>

        <div class="flex items-center justify-between gap-2 border-b border-line/60 bg-elev/60 px-4 py-1.5 font-mono text-[9px] uppercase tracking-[0.12em] text-faint">
          <span>#{{ String(index + 1).padStart(2, '0') }} · {{ mod.workshopId }}</span>
          <a
            class="flex items-center gap-1 text-muted transition-colors hover:text-orange"
            :href="`https://steamcommunity.com/sharedfiles/filedetails/?id=${mod.workshopId}`"
            target="_blank"
            rel="noopener noreferrer"
            @click.stop
          >
            Workshop
            <ExternalLink :size="9" />
          </a>
        </div>

        <div class="p-4">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <h2 class="truncate text-[14px] font-semibold tracking-[-0.01em] text-ink">{{ mod.name }}</h2>
              <p class="mt-1 truncate font-mono text-[9px] uppercase tracking-wide text-faint">
                {{ mod.author }} · {{ mod.modId }}
              </p>
            </div>
            <Dropdown width="12rem">
              <template #trigger="{ toggle, open }">
                <IconButton label="Mod actions" size="sm" class="!h-10 !w-10" :active="open" @click.stop="toggle">
                  <span class="flex gap-0.5"><span class="h-0.5 w-0.5 rounded-full bg-current" /><span class="h-0.5 w-0.5 rounded-full bg-current" /><span class="h-0.5 w-0.5 rounded-full bg-current" /></span>
                </IconButton>
              </template>
              <template #content>
                <button type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-muted hover:bg-panel2 hover:text-ink" @click="refreshMetadata">
                  <RefreshCw :size="12" /> Refresh metadata
                </button>
                <button type="button" class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] text-red hover:bg-red/10" @click="removeMod(mod)">
                  <Trash2 :size="12" /> Remove mod
                </button>
              </template>
            </Dropdown>
          </div>
          <p class="mt-2 line-clamp-2 min-h-[2.6em] text-[11px] leading-relaxed text-muted">
            {{ mod.description }}
          </p>
          <div class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line/60 pt-2.5 font-mono text-[9px] uppercase tracking-wider text-faint">
            <span>{{ formatBytes(mod.sizeBytes) }}</span>
            <span class="text-linehi">·</span>
            <span>Updated {{ formatRelative(mod.updatedAt) }}</span>
            <span v-if="removing === mod.workshopId" class="ml-auto flex items-center gap-1 text-amber">
              <span class="h-1 w-1 animate-pulse rounded-full bg-amber" /> removing
            </span>
            <span v-else-if="pendingEnable === mod.workshopId" class="ml-auto flex items-center gap-1 text-amber">
              <span class="h-1 w-1 animate-pulse rounded-full bg-amber" /> saving
            </span>
            <span v-else-if="!mod.enabled" class="ml-auto text-amber/80">not loaded</span>
            <span v-else class="ml-auto text-lime/70">in load order</span>
          </div>
          <div class="mt-3">
            <Toggle
              :model-value="mod.enabled"
              :label="mod.enabled ? 'Enabled in load order' : 'Disabled — kept locally'"
              :disabled="pendingEnable !== null"
              @update:model-value="(value) => toggleEnabled(mod, value)"
            />
          </div>
        </div>
      </article>

      <!-- Add tile -->
      <button
        type="button"
        class="group flex min-h-[300px] flex-col items-center justify-center gap-4 rounded-lg border border-dashed border-linehi/80 bg-elev/50 px-6 py-10 text-center transition-colors hover:border-orange/40 hover:bg-orange/[0.025]"
        @click="openAdd"
      >
        <span class="relative flex h-14 w-14 items-center justify-center rounded-lg border border-line bg-panel text-faint transition-colors group-hover:border-orange/30 group-hover:text-orange">
          <Blocks :size="24" :stroke-width="1.4" />
          <span class="absolute -bottom-1.5 -right-1.5 flex h-5 w-5 items-center justify-center rounded-full border border-orange/40 bg-bg text-orange">
            <Plus :size="10" />
          </span>
        </span>
        <span>
          <span class="block text-[14px] font-semibold text-ink">Add workshop mods</span>
          <span class="mx-auto mt-1.5 block max-w-xs text-[11px] leading-relaxed text-muted">
            Paste one or more Steam Workshop IDs, or search the workshop when a Steam key is configured.
          </span>
        </span>
        <span class="flex flex-wrap items-center justify-center gap-2">
          <Badge tone="orange">workshop id</Badge>
          <Badge v-if="steamConfigured" tone="cyan">steam search</Badge>
          <Badge v-else tone="muted">search offline</Badge>
        </span>
      </button>
    </div>

    <div class="mt-4 flex flex-wrap items-center justify-between gap-2 rounded-md border border-line bg-panel/50 px-4 py-2.5">
      <p class="flex items-center gap-2 font-mono text-[9px] uppercase tracking-wider text-faint">
        <RefreshCw :size="10" />
        Metadata refresh is non-fatal · failures keep the workshop ID as a fallback name
      </p>
      <div class="flex items-center gap-3">
        <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
          {{ enabledMods.length }} active · {{ formatBytes(totalSize) }}
        </span>
        <span class="h-2.5 w-px bg-line" />
        <span class="font-mono text-[9px] uppercase tracking-wider text-faint">v{{ server?.game.version }}</span>
      </div>
    </div>

    <!-- Add mods modal -->
    <Modal
      :open="addOpen"
      title="Add workshop mods"
      description="Subscriptions are written to WorkshopItems and loaded through Mods in the server INI."
      size="lg"
      @close="addOpen = false"
    >
      <Tabs v-model="addTab" :tabs="addTabs" aria-label="Add mod method" class="mb-4" />

      <div v-if="addTab === 'ids'" class="space-y-4">
        <Textarea
          v-model="addIdsText"
          label="Workshop IDs"
          placeholder="2169435993&#10;2616986064&#10;2897447222"
          hint="One per line, or comma separated. Duplicate and invalid entries are rejected."
          :rows="6"
          mono
          data-autofocus
          :error="addError"
        />
        <div class="rounded border border-line bg-elev px-3 py-2.5">
          <p class="flex items-start gap-2 text-[10.5px] leading-relaxed text-muted">
            <Blocks :size="13" class="mt-0.5 shrink-0 text-cyan" />
            <span>
              Steam metadata can fail without breaking the add. The mod will keep the workshop ID
              as its display name until a metadata refresh succeeds.
            </span>
          </p>
        </div>
      </div>

      <div v-else class="space-y-3">
        <div v-if="!steamConfigured" class="rounded border border-amber/25 bg-amber/[0.06] px-4 py-6 text-center">
          <Wrench :size="20" class="mx-auto mb-2 text-amber" />
          <p class="text-[12.5px] font-medium text-ink">Steam search needs a Web API key</p>
          <p class="mx-auto mt-1 max-w-sm text-[11px] leading-relaxed text-muted">
            Add <code class="font-mono text-ink">SPIFFO_STEAM_API_KEY</code> through System, or keep using workshop IDs.
          </p>
          <Button variant="secondary" size="sm" class="mt-3" @click="addOpen = false; router.push('/system')">
            Open System settings
          </Button>
        </div>
        <template v-else>
          <div class="relative">
            <Search :size="14" class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-faint" />
            <input
              v-model="searchQuery"
              type="text"
              placeholder="Search Project Zomboid workshop…"
              aria-label="Search Steam Workshop"
              class="h-9 w-full rounded border border-line bg-elev pl-9 pr-9 text-[12px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-1 focus:ring-orange/30"
            />
            <button
              v-if="searchQuery"
              type="button"
              class="absolute right-2 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
              aria-label="Clear workshop search"
              @click="searchQuery = ''"
            >
              <X :size="12" />
            </button>
          </div>
          <p v-if="searchError" class="text-[11px] text-red">{{ searchError }}</p>
          <div v-if="searching" class="space-y-2">
            <Skeleton v-for="n in 4" :key="n" class="h-16" />
          </div>
          <div v-else-if="!searchResults.length" class="rounded border border-dashed border-line bg-elev/40 px-4 py-8 text-center">
            <Search :size="18" class="mx-auto mb-2 text-faint" />
            <p class="text-[12px] text-muted">{{ searchQuery ? 'No workshop items matched.' : 'Search the workshop for mods.' }}</p>
          </div>
          <div v-else class="max-h-[300px] space-y-1.5 overflow-y-auto pr-1 scroll-thin">
            <div
              v-for="item in searchResults"
              :key="item.id"
              class="flex items-center gap-3 rounded border border-line bg-panel/60 p-2.5"
            >
              <div class="h-11 w-16 shrink-0 overflow-hidden rounded border border-line bg-elev">
                <img v-if="item.previewUrl" :src="item.previewUrl" :alt="item.title" loading="lazy" class="h-full w-full object-cover" />
                <div v-else class="flex h-full w-full items-center justify-center text-faint">
                  <Blocks :size="16" />
                </div>
              </div>
              <div class="min-w-0 flex-1">
                <p class="truncate text-[12px] font-medium text-ink">{{ item.title }}</p>
                <p class="mt-0.5 truncate font-mono text-[9px] text-faint">
                  {{ item.creator }} · {{ formatNumber(item.subscriptions) }} subs · {{ formatBytes(item.fileSize) }}
                </p>
              </div>
              <Badge v-if="installedIds.has(item.id)" tone="muted">installed</Badge>
              <Button
                v-else
                variant="secondary"
                size="sm"
                :disabled="adding"
                @click="submitAdd([item.id])"
              >
                <template #icon><Plus :size="11" /></template>
                Add
              </Button>
            </div>
          </div>
          <p class="flex items-center justify-between font-mono text-[9px] uppercase tracking-wider text-faint">
            <span>{{ searchTotal }} results · page 1</span>
            <span>steam web api</span>
          </p>
        </template>
      </div>

      <template #footer>
        <Button variant="ghost" :disabled="adding" @click="addOpen = false">Cancel</Button>
        <Button
          v-if="addTab === 'ids'"
          variant="primary"
          :loading="adding"
          :disabled="!addIdsText.trim()"
          @click="submitAdd()"
        >
          <template #icon><Plus :size="13" /></template>
          Add to server
        </Button>
      </template>
    </Modal>
  </div>
</template>