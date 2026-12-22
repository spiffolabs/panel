<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch, type Component } from 'vue';
import { onBeforeRouteLeave, useRoute } from 'vue-router';
import {
  AlertTriangle,
  Boxes,
  Car,
  CheckCircle2,
  ChevronRight,
  Clock,
  CloudRain,
  Code2,
  Copy,
  Crosshair,
  FileCode2,
  FlaskConical,
  Layers,
  MessageSquare,
  Package,
  RefreshCw,
  RotateCw,
  Save,
  Search,
  Shield,
  Skull,
  Sprout,
  Terminal,
  Users,
  Wifi,
  X,
  XCircle,
} from 'lucide-vue-next';
import PageHeader from '@/components/ui/PageHeader.vue';
import Tabs from '@/components/ui/Tabs.vue';
import type { TabItem } from '@/components/ui/types';
import Button from '@/components/ui/Button.vue';
import IconButton from '@/components/ui/IconButton.vue';
import Panel from '@/components/ui/Panel.vue';
import Toggle from '@/components/ui/Toggle.vue';
import Skeleton from '@/components/ui/Skeleton.vue';
import Badge from '@/components/ui/Badge.vue';
import CopyButton from '@/components/ui/CopyButton.vue';
import EmptyState from '@/components/ui/EmptyState.vue';
import ConfigFieldRow from '@/components/config/ConfigFieldRow.vue';
import CodeEditor from '@/components/config/CodeEditor.vue';
import { api, humanizeError } from '@/lib/api';
import { useServersStore } from '@/stores/servers';
import { useUiStore } from '@/stores/ui';
import { useEventsStore } from '@/stores/events';
import type { ConfigField, ConfigFile, ConfigResponse, ConfigValue } from '@/types/api';

const route = useRoute();
const servers = useServersStore();
const ui = useUiStore();
const events = useEventsStore();

const serverId = computed(() => String(route.params.id ?? ''));
const server = computed(() => servers.current);

const activeTab = ref('ini');
const showAdvanced = ref(false);
const searchTerm = ref('');
const selectedCategory = ref('all');
const iniFields = ref<ConfigField[]>([]);
const sandboxFields = ref<ConfigField[]>([]);
const initialIni = ref<Record<string, ConfigValue>>({});
const initialSandbox = ref<Record<string, ConfigValue>>({});
const restartRequired = ref(false);
const preset = ref<string | null>(null);
const iniPath = ref('');
const sandboxPath = ref('');
const loading = ref(true);
const reloading = ref(false);
const error = ref('');
const errors = ref<Record<string, string>>({});
const validating = ref(false);
const savingMode = ref<'save' | 'restart' | null>(null);
const restartingNow = ref(false);
const applied = ref(false);
let tabSwitching = false;

const rawFile = ref<'ini' | 'sandbox'>('ini');
const rawDrafts = reactive({
  ini: { content: '', initial: '', loaded: false, loading: false, error: '' },
  sandbox: { content: '', initial: '', loaded: false, loading: false, error: '' },
});
const savingRaw = ref(false);

let validationTimer: number | undefined;
let validationToken = 0;
let applyingConfig = false;

const configTabs = computed<TabItem[]>(() => [
  { value: 'ini', label: 'Server INI', count: iniFields.value.length, icon: FileCode2 },
  { value: 'sandbox', label: 'SandboxVars', count: sandboxFields.value.length, icon: FlaskConical },
  { value: 'raw', label: 'Raw editor', icon: Code2 },
]);

const currentFields = computed(() =>
  activeTab.value === 'sandbox' ? sandboxFields.value : iniFields.value,
);
const currentInitial = computed(() =>
  activeTab.value === 'sandbox' ? initialSandbox.value : initialIni.value,
);
const currentFile = computed(() =>
  activeTab.value === 'sandbox'
    ? { path: sandboxPath.value, label: 'SandboxVars.lua', kind: 'sandbox' as const }
    : { path: iniPath.value, label: 'Server INI', kind: 'ini' as const },
);

function diff(fields: ConfigField[], initial: Record<string, ConfigValue>): Record<string, ConfigValue> {
  const changes: Record<string, ConfigValue> = {};
  for (const field of fields) {
    if (field.value !== initial[field.key]) changes[field.key] = field.value;
  }
  return changes;
}

const iniChanges = computed(() => diff(iniFields.value, initialIni.value));
const sandboxChanges = computed(() => diff(sandboxFields.value, initialSandbox.value));
const changeCount = computed(
  () => Object.keys(iniChanges.value).length + Object.keys(sandboxChanges.value).length,
);
const hasChanges = computed(() => changeCount.value > 0);
const activeDirtyKeys = computed(() => new Set(Object.keys(diff(currentFields.value, currentInitial.value))));
const errorCount = computed(() => Object.keys(errors.value).length);

const categoryMeta: Record<string, { icon: Component; description: string }> = {
  Network: { icon: Wifi, description: 'Ports, public identity and network behaviour.' },
  RCON: { icon: Terminal, description: 'Remote console access used by Spiffo.' },
  Players: { icon: Users, description: 'Capacity and player-state behaviour.' },
  PvP: { icon: Crosshair, description: 'Player-versus-player rules.' },
  Chat: { icon: MessageSquare, description: 'Chat channels and global visibility.' },
  Safety: { icon: Shield, description: 'Safety toggles and combat intent.' },
  Zombies: { icon: Skull, description: 'Population, speed and toughness.' },
  Loot: { icon: Package, description: 'Container and category spawn rates.' },
  Time: { icon: Clock, description: 'Day length and start date.' },
  Weather: { icon: CloudRain, description: 'Temperature, rain and fog.' },
  Farming: { icon: Sprout, description: 'Crop speed and resilience.' },
  Combat: { icon: Crosshair, description: 'Damage multipliers and fire.' },
  Vehicles: { icon: Car, description: 'Vehicle use, fuel and spawns.' },
  Other: { icon: Boxes, description: 'Uncatalogued and advanced keys from the file.' },
};

const categoryOrder = [
  'Network',
  'RCON',
  'Players',
  'PvP',
  'Chat',
  'Safety',
  'Zombies',
  'Loot',
  'Time',
  'Weather',
  'Farming',
  'Combat',
  'Vehicles',
  'Other',
];

function categoryRank(category: string): number {
  const index = categoryOrder.indexOf(category);
  return index === -1 ? 999 : index;
}

const term = computed(() => searchTerm.value.trim().toLowerCase());

const searchMatchedFields = computed(() =>
  currentFields.value.filter((field) => {
    if (!term.value) return true;
    return (
      field.label.toLowerCase().includes(term.value) ||
      field.key.toLowerCase().includes(term.value) ||
      field.description.toLowerCase().includes(term.value) ||
      field.category.toLowerCase().includes(term.value)
    );
  }),
);

const visibleBaseFields = computed(() =>
  searchMatchedFields.value.filter(
    (field) => !field.advanced || showAdvanced.value || Boolean(term.value),
  ),
);

const categories = computed(() => {
  const map = new Map<string, number>();
  for (const field of visibleBaseFields.value) {
    map.set(field.category, (map.get(field.category) ?? 0) + 1);
  }
  return [...map.entries()]
    .map(([name, count]) => ({
      name,
      count,
      icon: categoryMeta[name]?.icon ?? Layers,
      description: categoryMeta[name]?.description ?? 'Discovered configuration keys.',
    }))
    .sort((a, b) => categoryRank(a.name) - categoryRank(b.name) || a.name.localeCompare(b.name));
});

const visibleFields = computed(() =>
  selectedCategory.value === 'all'
    ? visibleBaseFields.value
    : visibleBaseFields.value.filter((field) => field.category === selectedCategory.value),
);

const groupedFields = computed(() => {
  const map = new Map<string, ConfigField[]>();
  for (const field of visibleFields.value) {
    const list = map.get(field.category) ?? [];
    list.push(field);
    map.set(field.category, list);
  }
  return [...map.entries()]
    .map(([name, fields]) => ({
      name,
      fields,
      icon: categoryMeta[name]?.icon ?? Layers,
      description: categoryMeta[name]?.description ?? 'Discovered configuration keys.',
    }))
    .sort((a, b) => categoryRank(a.name) - categoryRank(b.name) || a.name.localeCompare(b.name));
});

const hiddenAdvancedCount = computed(
  () =>
    currentFields.value.filter((field) => field.advanced && !visibleBaseFields.value.includes(field)).length,
);

const selectedCategoryLabel = computed(() =>
  selectedCategory.value === 'all' ? 'All visible fields' : selectedCategory.value,
);

const iniFileName = computed(() => `${server.value?.game.serverName || 'servertest'}.ini`);
const sandboxFileName = computed(() => `${server.value?.game.serverName || 'servertest'}_SandboxVars.lua`);
const rawFileName = computed(() => (rawFile.value === 'ini' ? iniFileName.value : sandboxFileName.value));

const serverRunning = computed(() => server.value?.status === 'running');

const rawDraft = computed(() => rawDrafts[rawFile.value]);
const rawContent = computed({
  get: () => rawDrafts[rawFile.value].content,
  set: (value: string) => {
    rawDrafts[rawFile.value].content = value;
  },
});
const rawDirty = computed(() => rawDraft.value.content !== rawDraft.value.initial);

function ensureFields(file: ConfigFile): ConfigField[] {
  const fields = file.fields.map((field) => ({ ...field }));
  const known = new Set(fields.map((field) => field.key));
  for (const [key, value] of Object.entries(file.values)) {
    if (known.has(key)) continue;
    fields.push({
      key,
      label: key,
      type:
        typeof value === 'boolean'
          ? 'boolean'
          : typeof value === 'number'
            ? 'number'
            : String(value).includes('\n')
              ? 'multiline'
              : 'string',
      value,
      category: 'Other',
      description: 'Discovered in the configuration file. Edit it here or in the raw editor.',
      advanced: true,
    });
  }
  return fields;
}

function applyConfig(config: ConfigResponse) {
  applyingConfig = true;
  iniFields.value = ensureFields(config.ini);
  sandboxFields.value = ensureFields(config.sandbox);
  initialIni.value = Object.fromEntries(iniFields.value.map((field) => [field.key, field.value]));
  initialSandbox.value = Object.fromEntries(sandboxFields.value.map((field) => [field.key, field.value]));
  iniPath.value = config.ini.path;
  sandboxPath.value = config.sandbox.path;
  preset.value = config.preset;
  restartRequired.value = config.restartRequired;
  errors.value = {};
  applied.value = true;
  void nextTick(() => {
    applyingConfig = false;
  });
}

async function loadConfig(quiet = false) {
  if (quiet) reloading.value = true;
  else loading.value = true;
  error.value = '';
  try {
    const config = await api.config(serverId.value);
    applyConfig(config);
  } catch (err) {
    error.value = humanizeError(err, 'Could not load the configuration files.');
  } finally {
    loading.value = false;
    reloading.value = false;
  }
}

function setFieldValue(field: ConfigField, value: ConfigValue) {
  field.value = value;
  if (errors.value[field.key]) {
    const next = { ...errors.value };
    delete next[field.key];
    errors.value = next;
  }
}

function valuesOf(fields: ConfigField[]): Record<string, ConfigValue> {
  return Object.fromEntries(fields.map((field) => [field.key, field.value]));
}

async function validateNow(notify = false): Promise<boolean> {
  const token = ++validationToken;
  validating.value = true;
  try {
    const result = await api.validateConfig(serverId.value, {
      ini: valuesOf(iniFields.value),
      sandbox: valuesOf(sandboxFields.value),
    });
    if (token !== validationToken) return true;
    errors.value = Object.fromEntries(result.errors.map((entry) => [entry.field, entry.message]));
    if (!result.valid && notify) {
      ui.warning('Check the configuration', `${result.errors.length} field${result.errors.length === 1 ? '' : 's'} need attention before saving.`);
    }
    return result.valid;
  } catch (err) {
    if (notify) ui.error('Could not validate config', humanizeError(err));
    return false;
  } finally {
    if (token === validationToken) validating.value = false;
  }
}

function scheduleValidation() {
  window.clearTimeout(validationTimer);
  if (!hasChanges.value) {
    errors.value = {};
    return;
  }
  validationTimer = window.setTimeout(() => {
    void validateNow(false);
  }, 700);
}

watch([iniFields, sandboxFields], () => {
  if (applyingConfig || loading.value) return;
  scheduleValidation();
}, { deep: true });

function resetFriendlyDrafts() {
  applyingConfig = true;
  for (const field of iniFields.value) field.value = initialIni.value[field.key] ?? field.value;
  for (const field of sandboxFields.value) field.value = initialSandbox.value[field.key] ?? field.value;
  errors.value = {};
  void nextTick(() => {
    applyingConfig = false;
  });
}

watch(activeTab, async (tab, previous) => {
  if (tabSwitching) return;
  if (tab === 'raw') {
    if (hasChanges.value) {
      const confirmed = await ui.confirm({
        title: 'Open the raw editor?',
        consequence: `You have ${changeCount.value} unsaved curated field change${changeCount.value === 1 ? '' : 's'}. Raw saves write directly to disk and reload curated fields, so those edits must be discarded first.`,
        confirmLabel: 'Discard & open raw',
        tone: 'warning',
      });
      if (!confirmed) {
        tabSwitching = true;
        activeTab.value = previous;
        await nextTick();
        tabSwitching = false;
        return;
      }
      resetFriendlyDrafts();
    }
    selectedCategory.value = 'all';
    if (!rawDrafts[rawFile.value].loaded) await loadRaw(rawFile.value);
    return;
  }

  if (previous === 'raw' && rawDirty.value) {
    const fileLabel = rawFile.value === 'ini' ? iniFileName.value : sandboxFileName.value;
    const confirmed = await ui.confirm({
      title: 'Leave the raw editor?',
      consequence: `Raw changes in ${fileLabel} are not saved. Keep one source of truth at a time: discarding the raw draft prevents it from silently overwriting a later curated save.`,
      confirmLabel: 'Discard raw draft',
      tone: 'warning',
    });
    if (!confirmed) {
      tabSwitching = true;
      activeTab.value = 'raw';
      await nextTick();
      tabSwitching = false;
      return;
    }
    rawDraft.value.content = rawDraft.value.initial;
  }
  selectedCategory.value = 'all';
});

watch(rawFile, (file) => {
  if (!rawDrafts[file].loaded) void loadRaw(file);
});

watch(selectedCategory, (category) => {
  if (category !== 'all' && !categories.value.some((entry) => entry.name === category)) {
    selectedCategory.value = 'all';
  }
});

watch(searchTerm, (value) => {
  if (value.trim()) selectedCategory.value = 'all';
});

async function focusFirstError() {
  const firstKey = Object.keys(errors.value)[0];
  if (!firstKey) return;
  const inSandbox = sandboxFields.value.some((field) => field.key === firstKey);
  const inIni = iniFields.value.some((field) => field.key === firstKey);
  if (inSandbox && !inIni) activeTab.value = 'sandbox';
  else if (inIni && !inSandbox) activeTab.value = 'ini';
  selectedCategory.value = 'all';
  searchTerm.value = '';
  await nextTick();
  window.setTimeout(() => {
    const element = document.querySelector<HTMLElement>(`[data-field-key="${CSS.escape(firstKey)}"]`);
    element?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }, 80);
}

async function saveConfig(restart: boolean) {
  if (savingMode.value || !hasChanges.value) return;
  if (restart && !serverRunning.value) {
    ui.warning('Server must be running', 'Start the server before using save & restart.');
    return;
  }
  const valid = await validateNow(true);
  if (!valid) {
    await focusFirstError();
    return;
  }
  if (restart) {
    const confirmed = await ui.confirm({
      title: `Save and restart ${server.value?.name ?? 'server'}?`,
      consequence:
        'The configuration is written, the world is saved, and the server restarts. Everyone online is disconnected for a short boot cycle.',
      confirmLabel: 'Save & restart',
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  savingMode.value = restart ? 'restart' : 'save';
  try {
    const payload: {
      ini?: Record<string, ConfigValue>;
      sandbox?: Record<string, ConfigValue>;
      restart?: boolean;
    } = {};
    if (Object.keys(iniChanges.value).length) payload.ini = iniChanges.value;
    if (Object.keys(sandboxChanges.value).length) payload.sandbox = sandboxChanges.value;
    payload.restart = restart || undefined;
    const result = await api.saveConfig(serverId.value, payload);
    applyConfig({
      ini: result.ini,
      sandbox: result.sandbox,
      restartRequired: result.restartRequired,
      preset: preset.value,
    });
    const labels: Record<string, string> = {
      ini: 'Server INI',
      sandbox: 'SandboxVars',
    };
    void labels;
    ui.success(
      restart ? 'Saved · restart requested' : 'Configuration saved',
      restart ? 'The server is applying the new configuration.' : 'Changes are on disk. Restart required to apply gameplay values.',
    );
    if (result.warnings?.length) {
      ui.info('Save warnings', result.warnings.join(' '));
    }
  } catch (err) {
    ui.error('Could not save configuration', humanizeError(err));
  } finally {
    savingMode.value = null;
  }
}

async function discardChanges() {
  if (!hasChanges.value) return;
  const confirmed = await ui.confirm({
    title: 'Discard unsaved changes?',
    consequence: 'Fields return to the values last loaded from disk. Raw file edits are kept separately.',
    confirmLabel: 'Discard changes',
    tone: 'warning',
  });
  if (!confirmed) return;
  resetFriendlyDrafts();
  ui.info('Changes discarded');
}

async function reloadConfig() {
  if (hasChanges.value) {
    const confirmed = await ui.confirm({
      title: 'Reload from disk?',
      consequence: 'Unsaved field edits are discarded and the friendly editor is refreshed from the server.',
      confirmLabel: 'Reload config',
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  await loadConfig(true);
  ui.success('Configuration reloaded');
}

async function applyRestartRequired() {
  if (!server.value) return;
  const running = serverRunning.value;
  const confirmed = await ui.confirm({
    title: running ? `Restart ${server.value.name}?` : `Start ${server.value.name}?`,
    consequence: running
      ? 'The world is saved, then the server restarts. Everyone online is disconnected briefly.'
      : 'Pending configuration changes only apply when the server boots. Start it now?',
    confirmLabel: running ? 'Restart server' : 'Start server',
    tone: 'warning',
  });
  if (!confirmed) return;
  restartingNow.value = true;
  try {
    const result = await servers.act(running ? 'restart' : 'start');
    ui.success(running ? 'Restart requested' : 'Start requested', result.message);
    if (running) {
      window.setTimeout(() => void loadConfig(true), 5000);
    }
  } catch (err) {
    ui.error('Could not apply changes', humanizeError(err));
  } finally {
    restartingNow.value = false;
  }
}

async function loadRaw(file: 'ini' | 'sandbox', force = false) {
  const draft = rawDrafts[file];
  if (draft.loading) return;
  if (draft.loaded && !force) return;
  if (force && draft.content !== draft.initial) {
    const confirmed = await ui.confirm({
      title: 'Reload raw file?',
      consequence: 'The unsaved text in this editor is replaced with the file currently on disk.',
      confirmLabel: 'Reload file',
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  draft.loading = true;
  draft.error = '';
  try {
    const result = await api.rawConfig(serverId.value, file);
    draft.content = result.content;
    draft.initial = result.content;
    draft.loaded = true;
  } catch (err) {
    draft.error = humanizeError(err, 'Could not load the raw file.');
  } finally {
    draft.loading = false;
  }
}

async function saveRaw(restart: boolean) {
  if (!rawDirty.value || savingRaw.value) return;
  if (restart && !serverRunning.value) {
    ui.warning('Server must be running', 'Start the server before using save & restart.');
    return;
  }
  if (restart) {
    const confirmed = await ui.confirm({
      title: `Save raw ${rawFile.value} and restart?`,
      consequence:
        'The file is written verbatim, the world is saved, and the server restarts. A syntax error can stop the server from booting.',
      confirmLabel: 'Save & restart',
      tone: 'warning',
    });
    if (!confirmed) return;
  }
  savingRaw.value = true;
  try {
    const result = await api.saveRawConfig(serverId.value, rawFile.value, rawDraft.value.content);
    rawDraft.value.initial = rawDraft.value.content;
    rawDraft.value.loaded = true;
    restartRequired.value = result.restartRequired;
    if (!hasChanges.value) await loadConfig(true);
    ui.success(
      restart ? 'Raw file saved · restarting' : 'Raw file saved',
      restart ? 'The server is applying the raw configuration.' : 'Restart required to apply the change.',
    );
    if (restart) {
      try {
        const response = await servers.act('restart');
        ui.success('Restart requested', response.message);
      } catch (err) {
        ui.error('Saved, but restart failed', humanizeError(err));
      }
    }
  } catch (err) {
    rawDraft.value.error = humanizeError(err, 'Could not save the raw file.');
    ui.error('Raw save failed', rawDraft.value.error);
  } finally {
    savingRaw.value = false;
  }
}

watch(
  () => events.serverRevision,
  () => {
    if (activeTab.value !== 'raw' && !hasChanges.value && applied.value) {
      window.setTimeout(() => void loadConfig(true), 250);
    }
  },
);

watch(
  () => (activeTab.value === 'raw' ? rawDirty.value : hasChanges.value),
  (visible) => ui.setBottomActionBar(visible),
  { immediate: true },
);

function applyRouteTab() {
  const tab = route.query.tab;
  if (tab === 'raw' || tab === 'ini' || tab === 'sandbox') {
    activeTab.value = String(tab);
  }
}

watch(() => route.query.tab, applyRouteTab);

onMounted(() => {
  applyRouteTab();
  void loadConfig();
});

const browserDirty = computed(() => hasChanges.value || rawDirty.value);

function onBeforeUnload(event: BeforeUnloadEvent) {
  event.preventDefault();
  event.returnValue = '';
}

watch(
  browserDirty,
  (dirty) => {
    if (dirty) window.addEventListener('beforeunload', onBeforeUnload);
    else window.removeEventListener('beforeunload', onBeforeUnload);
  },
  { immediate: true },
);

onBeforeRouteLeave(async (to) => {
  if (!browserDirty.value || to.name === 'login') return true;
  const message = hasChanges.value
    ? `${changeCount.value} curated field change${changeCount.value === 1 ? '' : 's'} are not saved.`
    : `Raw edits in ${rawFileName.value} are not saved.`;
  return await ui.confirm({
    title: 'Leave configuration?',
    consequence: `${message} Leaving now discards them.`,
    confirmLabel: 'Discard & leave',
    tone: 'warning',
  });
});

onBeforeUnmount(() => {
  window.clearTimeout(validationTimer);
  window.removeEventListener('beforeunload', onBeforeUnload);
  ui.setBottomActionBar(false);
});
</script>

<template>
  <div :class="hasChanges || rawDirty ? 'pb-24' : ''">
    <PageHeader
      eyebrow="Configuration matrix"
      title="Configuration"
      :description="`Friendly fields for every INI and SandboxVars key. ${preset ? `Preset: ${preset}. ` : ''}Restart-required changes are flagged before you save.`"
    >
      <template #actions>
        <Button variant="ghost" size="sm" :loading="reloading" @click="reloadConfig">
          <template #icon><RefreshCw :size="13" /></template>
          Reload
        </Button>
        <Button variant="secondary" size="sm" @click="activeTab = 'raw'">
          <template #icon><Code2 :size="13" /></template>
          Raw editor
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
            Values are written to disk. The running server keeps its old configuration until it boots again.
          </p>
        </div>
      </div>
      <Button variant="primary" size="sm" :loading="restartingNow" @click="applyRestartRequired">
        <template #icon><RotateCw :size="12" /></template>
        {{ serverRunning ? 'Restart now' : 'Start server' }}
      </Button>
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
      <Button variant="ghost" size="sm" @click="loadConfig()">Try again</Button>
    </div>

    <Tabs v-model="activeTab" :tabs="configTabs" aria-label="Configuration files" />

    <!-- Friendly editor -->
    <div v-if="activeTab !== 'raw'" class="mt-4">
      <div class="mb-3 flex flex-col gap-2.5 xl:flex-row xl:items-center xl:justify-between">
        <div class="flex min-w-0 items-center gap-2 font-mono text-[9px] uppercase tracking-wider text-faint">
          <FileCode2 :size="11" class="text-orange" />
          <span class="truncate normal-case tracking-normal">{{ currentFile.path }}</span>
          <CopyButton :value="currentFile.path" label="config path" />
          <span class="hidden h-3 w-px bg-line sm:block" />
          <span class="hidden sm:inline">{{ visibleFields.length }} / {{ currentFields.length }} fields</span>
          <span v-if="preset" class="hidden rounded border border-violet/20 bg-violet/[0.06] px-1 py-0.5 text-[8px] text-violet sm:inline">
            {{ preset }}
          </span>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <div class="relative min-w-0 flex-1 sm:w-64 sm:flex-none">
            <Search :size="12" class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-faint" />
            <input
              v-model="searchTerm"
              type="text"
              data-search-input
              placeholder="Search keys, labels, help…"
              aria-label="Search configuration fields"
              class="h-8 w-full rounded border border-line bg-panel pl-8 pr-7 text-[11.5px] text-ink outline-none placeholder:text-faint focus:border-linehi focus:ring-1 focus:ring-orange/30"
            />
            <button
              v-if="searchTerm"
              type="button"
              class="absolute right-1.5 top-1/2 flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded text-faint hover:text-ink"
              aria-label="Clear config search"
              @click="searchTerm = ''"
            >
              <X :size="11" />
            </button>
          </div>
          <div class="flex items-center gap-2 rounded border border-line bg-panel px-2.5 py-1">
            <Toggle v-model="showAdvanced" label="Advanced" aria-label="Show advanced fields" />
            <span v-if="!showAdvanced && hiddenAdvancedCount" class="font-mono text-[9px] text-faint">
              +{{ hiddenAdvancedCount }}
            </span>
          </div>
        </div>
      </div>

      <!-- Mobile categories -->
      <div class="mb-3 flex items-center gap-1 overflow-x-auto pb-0.5 scroll-thin lg:hidden">
        <button
          type="button"
          class="flex min-h-10 shrink-0 items-center rounded border px-2.5 py-1 font-mono text-[9px] uppercase tracking-wider sm:min-h-0 sm:px-2"
          :class="selectedCategory === 'all' ? 'border-orange/35 bg-orange/[0.08] text-orange' : 'border-line bg-panel text-faint'"
          @click="selectedCategory = 'all'"
        >
          All · {{ visibleBaseFields.length }}/{{ currentFields.length }}
        </button>
        <button
          v-for="category in categories"
          :key="category.name"
          type="button"
          class="flex min-h-10 shrink-0 items-center gap-1 rounded border px-2.5 py-1 font-mono text-[9px] uppercase tracking-wider sm:min-h-0 sm:px-2"
          :class="selectedCategory === category.name ? 'border-orange/35 bg-orange/[0.08] text-orange' : 'border-line bg-panel text-faint'"
          @click="selectedCategory = category.name"
        >
          <component :is="category.icon" :size="10" />
          {{ category.name }}
          <span>{{ category.count }}</span>
        </button>
      </div>

      <div class="grid gap-4 lg:grid-cols-[190px_minmax(0,1fr)]">
        <!-- Category sidebar -->
        <aside class="hidden lg:block">
          <div class="sticky top-[72px] space-y-3">
            <div class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
              <div class="flex items-center justify-between border-b border-line px-3 py-2.5">
                <p class="font-mono text-[9px] uppercase tracking-[0.15em] text-faint">Visible categories</p>
                <span class="font-mono text-[9px] text-faint">{{ currentFields.length }} keys</span>
              </div>
              <div class="p-1.5">
                <button
                  type="button"
                  class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[11px] transition-colors"
                  :class="selectedCategory === 'all' ? 'bg-orange/[0.08] text-orange' : 'text-muted hover:bg-panel2 hover:text-ink'"
                  @click="selectedCategory = 'all'"
                >
                  <Layers :size="12" class="shrink-0" />
                  <span class="flex-1">All visible</span>
                  <span class="font-mono text-[9px] text-faint">{{ visibleBaseFields.length }} / {{ currentFields.length }}</span>
                </button>
                <button
                  v-for="category in categories"
                  :key="category.name"
                  type="button"
                  class="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[11px] transition-colors"
                  :class="selectedCategory === category.name ? 'bg-orange/[0.08] text-orange' : 'text-muted hover:bg-panel2 hover:text-ink'"
                  @click="selectedCategory = category.name"
                >
                  <component :is="category.icon" :size="12" class="shrink-0" />
                  <span class="flex-1 truncate">{{ category.name }}</span>
                  <span class="font-mono text-[9px] text-faint">{{ category.count }}</span>
                </button>
              </div>
            </div>

            <div class="rounded-lg border border-line bg-panel/70 p-3">
              <p class="font-mono text-[8px] uppercase tracking-[0.15em] text-faint">File on disk</p>
              <p class="mt-1.5 break-all font-mono text-[9px] leading-relaxed text-muted">{{ currentFile.path }}</p>
              <div class="mt-2.5 flex items-center justify-between border-t border-line/60 pt-2">
                <span class="font-mono text-[8px] uppercase tracking-wider text-faint">Key coverage</span>
                <span class="font-mono text-[9px]" :class="errorCount ? 'text-red' : 'text-lime'">
                  {{ errorCount ? `${errorCount} error${errorCount === 1 ? '' : 's'}` : 'all editable' }}
                </span>
              </div>
            </div>

            <div v-if="!showAdvanced && hiddenAdvancedCount" class="rounded border border-line bg-panel/50 p-3">
              <p class="text-[10px] leading-relaxed text-faint">
                {{ hiddenAdvancedCount }} advanced field{{ hiddenAdvancedCount === 1 ? '' : 's' }} hidden.
                They stay editable — flip the Advanced toggle above.
              </p>
            </div>
          </div>
        </aside>

        <!-- Fields -->
        <div class="min-w-0">
          <div v-if="loading" class="space-y-4">
            <Skeleton v-for="n in 3" :key="n" class="h-64" />
          </div>

          <div v-else-if="!visibleFields.length" class="rounded-lg border border-dashed border-line bg-panel/40">
            <EmptyState
              title="No fields match"
              :description="
                term
                  ? 'Try a different key, label or category. Advanced fields are included in search.'
                  : 'No fields are available in this category with the current filters.'
              "
              :icon="Search"
            >
              <Button variant="ghost" size="sm" @click="searchTerm = ''; selectedCategory = 'all'">
                Reset filters
              </Button>
            </EmptyState>
          </div>

          <div v-else class="space-y-4">
            <div class="flex items-center justify-between px-0.5">
              <p class="font-mono text-[9px] uppercase tracking-[0.15em] text-faint">
                {{ selectedCategoryLabel }}
                <span class="text-linehi">/</span>
                {{ visibleFields.length }} of {{ currentFields.length }} fields
                <span v-if="term" class="ml-1 text-orange">· search active</span>
              </p>
              <span class="hidden items-center gap-1 font-mono text-[9px] text-faint sm:flex">
                <span class="h-1.5 w-1.5 rounded-full bg-orange" />
                changes marked orange
              </span>
            </div>

            <Panel
              v-for="group in groupedFields"
              :key="group.name"
              flush
              :title="group.name"
              :description="group.description"
              :icon="group.icon"
            >
              <template #actions>
                <span class="font-mono text-[9px] uppercase tracking-wider text-faint">
                  {{ group.fields.length }} field{{ group.fields.length === 1 ? '' : 's' }}
                </span>
              </template>
              <div class="divide-y divide-line/50">
                <ConfigFieldRow
                  v-for="field in group.fields"
                  :key="field.key"
                  :field="field"
                  :error="errors[field.key]"
                  :dirty="activeDirtyKeys.has(field.key)"
                  :disabled="savingMode !== null"
                  @update="(value) => setFieldValue(field, value)"
                />
              </div>
            </Panel>

            <p class="px-1 font-mono text-[9px] uppercase leading-relaxed tracking-wider text-faint">
              Every key in the file is represented. Unknown keys live under Other and are marked advanced.
            </p>
          </div>
        </div>
      </div>
    </div>

    <!-- Raw editor -->
    <div v-else class="mt-4">
      <div class="overflow-hidden rounded-lg border border-line bg-panel shadow-card">
        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-elev/60 px-3 py-2">
          <div class="flex items-center gap-1">
            <button
              v-for="file in ['ini', 'sandbox'] as const"
              :key="file"
              type="button"
              class="flex items-center gap-1.5 rounded border px-2 py-1 font-mono text-[9px] uppercase tracking-wider transition-colors"
              :class="rawFile === file ? 'border-orange/35 bg-orange/[0.08] text-orange' : 'border-line bg-panel text-faint hover:text-muted'"
              @click="rawFile = file"
            >
              <span v-if="rawDrafts[file].content !== rawDrafts[file].initial" class="h-1 w-1 rounded-full bg-orange" />
              {{ file === 'ini' ? iniFileName : sandboxFileName }}
            </button>
          </div>
          <div class="flex items-center gap-2">
            <span class="font-mono text-[9px] uppercase tracking-wider" :class="rawDirty ? 'text-amber' : 'text-faint'">
              {{ rawDirty ? 'unsaved' : 'saved' }}
            </span>
            <span class="font-mono text-[9px] text-faint">{{ rawDraft.content.split('\n').length }} lines</span>
            <IconButton label="Reload raw file" size="sm" variant="outline" :disabled="rawDraft.loading" @click="loadRaw(rawFile, true)">
              <RefreshCw />
            </IconButton>
            <Button variant="secondary" size="sm" :loading="savingRaw" :disabled="!rawDirty" @click="saveRaw(false)">
              <template #icon><Save :size="12" /></template>
              Save raw
            </Button>
            <Button
              variant="primary"
              size="sm"
              :loading="savingRaw"
              :disabled="!rawDirty || !serverRunning"
              :title="!serverRunning ? 'Start the server to use save & restart' : undefined"
              @click="saveRaw(true)"
            >
              <template #icon><RotateCw :size="12" /></template>
              Save & restart
            </Button>
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-line px-3 py-1.5 font-mono text-[9px] uppercase tracking-wider text-faint">
          <span class="flex min-w-0 items-center gap-1.5">
            <FileCode2 :size="10" />
            <span class="truncate normal-case tracking-normal">{{ rawFile === 'ini' ? iniPath : sandboxPath }}</span>
            <CopyButton :value="rawFile === 'ini' ? iniPath : sandboxPath" label="raw file path" />
          </span>
          <span>verbatim write · comments preserved by the backend</span>
        </div>

        <div v-if="rawDraft.error" class="flex items-center gap-2 border-b border-red/20 bg-red/[0.05] px-3 py-2 text-[11px] text-red">
          <AlertTriangle :size="12" />
          {{ rawDraft.error }}
        </div>

        <div class="h-[clamp(360px,calc(100dvh-25rem),720px)] p-2">
          <div v-if="rawDraft.loading" class="space-y-1 p-3">
            <Skeleton v-for="n in 14" :key="n" class="h-4" :class="n % 4 === 0 ? 'w-2/3' : n % 3 === 0 ? 'w-5/6' : 'w-full'" />
          </div>
          <CodeEditor
            v-else
            v-model="rawContent"
            :aria-label="`Raw ${rawFile === 'ini' ? 'INI' : 'SandboxVars'} file`"
          />
        </div>
      </div>

      <div class="mt-3 flex flex-wrap items-start gap-2 rounded-md border border-amber/15 bg-amber/[0.035] px-3 py-2.5">
        <AlertTriangle :size="12" class="mt-0.5 shrink-0 text-amber/70" />
        <p class="max-w-3xl text-[10.5px] leading-relaxed text-muted">
          Raw saves write exactly what you see. The friendly editor and raw editor are separate
          workflows: after a raw save, reload the configuration to sync curated fields. A malformed
          file can prevent the server from booting.
        </p>
      </div>
    </div>

    <!-- Sticky action bar -->
    <Transition
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="translate-y-2 opacity-0"
      leave-active-class="transition duration-100 ease-in"
      leave-to-class="translate-y-2 opacity-0"
    >
      <div
        v-if="(activeTab === 'raw' ? rawDirty : hasChanges)"
        class="fixed inset-x-3 bottom-3 z-40 lg:left-[248px] lg:right-6"
      >
        <div class="mx-auto flex max-w-[1392px] flex-wrap items-center gap-2 rounded-lg border border-orange/30 bg-[#121a16]/95 p-2.5 shadow-lift backdrop-blur">
          <span class="ml-1 flex h-5 w-5 items-center justify-center rounded-full bg-orange/15">
            <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-orange" />
          </span>
          <div class="min-w-0 flex-1">
            <p class="text-[11.5px] font-medium text-ink">
              <template v-if="activeTab === 'raw'">
                Unsaved raw edits · {{ rawFileName }}
              </template>
              <template v-else>
                {{ changeCount }} unsaved change{{ changeCount === 1 ? '' : 's' }}
              </template>
            </p>
            <p class="mt-0.5 font-mono text-[9px] uppercase tracking-wider" :class="errorCount ? 'text-red' : 'text-faint'">
              <template v-if="activeTab === 'raw'">saving reloads curated fields if no field edits are pending</template>
              <template v-else-if="errorCount">{{ errorCount }} validation error{{ errorCount === 1 ? '' : 's' }} · fix before saving</template>
              <template v-else>restart required to apply gameplay values</template>
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <template v-if="activeTab === 'raw'">
              <Button variant="ghost" size="sm" :disabled="savingRaw" @click="loadRaw(rawFile, true)">Discard</Button>
              <Button variant="secondary" size="sm" :loading="savingRaw" @click="saveRaw(false)">Save raw</Button>
              <Button
                variant="primary"
                size="sm"
                :loading="savingRaw"
                :disabled="!serverRunning"
                @click="saveRaw(true)"
              >
                <template #icon><RotateCw :size="12" /></template>
                Save & restart
              </Button>
            </template>
            <template v-else>
              <Button variant="ghost" size="sm" :disabled="savingMode !== null" @click="discardChanges">Discard</Button>
              <Button variant="secondary" size="sm" :loading="savingMode === 'save'" :disabled="savingMode !== null" @click="saveConfig(false)">
                <template #icon><Save :size="12" /></template>
                Save
              </Button>
              <Button
                variant="primary"
                size="sm"
                :loading="savingMode === 'restart'"
                :disabled="savingMode !== null || !serverRunning"
                :title="!serverRunning ? 'Start the server to use save & restart' : undefined"
                @click="saveConfig(true)"
              >
                <template #icon><RotateCw :size="12" /></template>
                Save & restart
              </Button>
            </template>
          </div>
        </div>
      </div>
    </Transition>
  </div>
</template>